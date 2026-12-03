//! agy's own extra over ACP (M11av Task 6), read by its profile: a subagent's tool calls carry ids
//! `<child>:<call>` (agy sends no subagent updates), so they make a lane named by the child, ended with the turn.

mod common;

use common::*;
use fuxx_acp::profiles::agy;
use fuxx_acp::{AcpEvent, SessionId, StopReason};
use serde_json::json;

const MAIN: &str = "6be5c91f-d18f-4b57-bbe8-3434103e81f8";
const CHILD: &str = "d7dc0b92-6342-44ac-8c54-c0f67b4a6a55";

fn child_lines() -> String {
    include_str!("fixtures/acp-agy-rich.jsonl")
        .lines()
        .filter(|l| l.contains(&format!("\"{CHILD}:")))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn a_subagents_calls_make_a_lane() {
    let mut c = ready_as(&agy::PROFILE, MAIN);
    let (events, _) = feed(&mut c, &child_lines());
    let lane = SessionId(CHILD.into());
    assert_eq!(
        events[0],
        AcpEvent::SubagentStarted {
            lane: lane.clone(),
            title: "Subagent".into(),
            kind: String::new(),
            cancel: false
        }
    );
    let parents: Vec<_> = events
        .iter()
        .filter_map(|e| {
            if let AcpEvent::ToolStarted(call) = e {
                Some(call.parent.clone())
            } else {
                None
            }
        })
        .collect();
    assert!(
        !parents.is_empty() && parents.iter().all(|p| p.as_ref() == Some(&lane)),
        "{parents:?}"
    );
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, AcpEvent::SubagentStarted { .. }))
            .count(),
        1,
        "one lane"
    );
}

#[test]
fn a_lane_named_by_its_calls_ends_with_the_turn() {
    let mut c = ready_as(&agy::PROFILE, MAIN);
    c.act(send("go"));
    let call = json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": MAIN, "update":
        {"sessionUpdate": "tool_call", "toolCallId": "11111111-2222-3333-4444-555555555555:call_1", "title": "ls", "kind": "execute"}}});
    feed(&mut c, &call.to_string());
    let (events, _) = feed(
        &mut c,
        r#"{"jsonrpc":"2.0","id":3,"result":{"stopReason":"end_turn"}}"#,
    );
    assert!(
        events.contains(&AcpEvent::SubagentEnded {
            lane: SessionId("11111111-2222-3333-4444-555555555555".into()),
            stop: StopReason::EndTurn
        }),
        "{events:?}"
    );
}

#[test]
fn a_generic_profile_reads_no_lane_from_ids() {
    let mut c = ready_as(&AGENT, MAIN);
    let (events, _) = feed(&mut c, &child_lines());
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, AcpEvent::SubagentStarted { .. }))
    );
}

#[test]
fn an_id_with_a_colon_but_no_child_session_is_no_lane() {
    let mut c = ready_as(&agy::PROFILE, MAIN);
    let call = json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": MAIN, "update":
        {"sessionUpdate": "tool_call", "toolCallId": "mcp:read_file", "title": "read", "kind": "read"}}});
    let (events, _) = feed(&mut c, &call.to_string());
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, AcpEvent::SubagentStarted { .. })),
        "{events:?}"
    );
}
