//! Turns the agent starts by itself (chore after Arch 2a, 2026-12-10): Claude Code runs a turn of its own when a
//! background task or a subagent's hand-back comes in. No `session/prompt` asked for it, so no prompt response ends
//! it; `claude-agent-acp` closes it with the `usage_update` it sends at the turn's `result`. Before, the tab stayed
//! "Cultivating…" with Stop showing until your next message.

mod common;

use common::*;
use fuxx_acp::{AcpEvent, StopReason};
use serde_json::{Value, json};

fn update(u: Value) -> String {
    json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s-new", "update": u}}).to_string()
}

fn said(text: &str) -> String {
    update(
        json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": text}}),
    )
}

fn usage() -> String {
    update(
        json!({"sessionUpdate": "usage_update", "used": 1200, "size": 200000,
                  "cost": {"amount": 0.01, "currency": "USD"},
                  "_meta": {"_claude/origin": {"kind": "task-notification"}}}),
    )
}

fn turn_ends(events: &[AcpEvent]) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, AcpEvent::TurnDone { .. }))
        .count()
}

#[test]
fn a_turn_the_agent_starts_itself_ends_at_its_usage() {
    let mut c = ready();
    let (events, _) = feed(&mut c, &format!("{}\n{}", said("seen."), usage()));
    assert!(
        matches!(
            events.last(),
            Some(AcpEvent::TurnDone {
                stop: StopReason::EndTurn
            })
        ),
        "{events:?}"
    );
    assert_eq!(turn_ends(&events), 1);
    // A second usage tick with nothing said in between ends nothing more.
    let (events, _) = feed(&mut c, &usage());
    assert_eq!(turn_ends(&events), 0, "{events:?}");
}

#[test]
fn a_usage_update_with_nothing_said_ends_nothing() {
    let mut c = ready();
    let (events, _) = feed(&mut c, &usage());
    assert_eq!(turn_ends(&events), 0, "{events:?}");
}

#[test]
fn a_prompt_s_usage_does_not_end_its_turn_early() {
    let mut c = ready();
    let sent = c.act(send("hi")).lines;
    let id = sent
        .iter()
        .map(|l| parse(l))
        .find(|v| v["method"] == "session/prompt")
        .map(|v| v["id"].clone())
        .expect("a session/prompt request");
    let (events, _) = feed(&mut c, &format!("{}\n{}", said("hello"), usage()));
    assert_eq!(
        turn_ends(&events),
        0,
        "the prompt is still open: {events:?}"
    );
    let answer =
        json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}).to_string();
    let (events, _) = feed(&mut c, &answer);
    assert_eq!(turn_ends(&events), 1, "{events:?}");
    // The prompt's turn is over; a late usage tick for it ends nothing.
    let (events, _) = feed(&mut c, &usage());
    assert_eq!(turn_ends(&events), 0, "{events:?}");
}
