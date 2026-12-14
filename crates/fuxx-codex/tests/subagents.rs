//! Codex's subagents (M11bj Task 3, Codex 0.174.0): a `subAgentActivity` item starts and ends a lane named by the
//! child's thread, and the child thread's own notifications (its turn, its items) come on the same stream: its
//! steps go under its lane, and its `turn/completed` never ends the main turn.

mod common;

use common::*;
use fuxx_acp::{AcpEvent, SessionId, StopReason};

const SUBAGENT: &str = include_str!("fixtures/codex-subagent.jsonl");
const CHILD: &str = "01a2722c-c76e-77d1-bb01-430bab6bbc2a";

fn run() -> Vec<AcpEvent> {
    // The probe answered initialize 1, thread/start 3, turn/start 4; the client asks them as 1, 4, 5.
    let fixture = renumber(SUBAGENT, &[(1, 1), (3, 4), (4, 5)]);
    turn("Spawn one sub-agent to read a.txt", &fixture).1
}

#[test]
fn codex_subagent_gets_a_lane() {
    let events = run();
    let lane = SessionId(CHILD.into());
    let started = events.iter().position(|e| {
        matches!(e, AcpEvent::SubagentStarted { lane: l, title, .. } if *l == lane && title == "read_a_txt")
    });
    let ended = events.iter().position(|e| {
        matches!(e, AcpEvent::SubagentEnded { lane: l, stop: StopReason::EndTurn } if *l == lane)
    });
    assert!(started.is_some() && ended > started, "{events:?}");
}

#[test]
fn the_childs_steps_are_its_lanes() {
    let events = run();
    let lane = SessionId(CHILD.into());
    let child_call = events.iter().find_map(|e| match e {
        AcpEvent::ToolStarted(call) if call.title.contains("cat a.txt") => Some(call.clone()),
        _ => None,
    });
    assert_eq!(child_call.and_then(|c| c.parent), Some(lane), "{events:?}");
}

#[test]
fn the_childs_turn_end_is_not_the_main_turns() {
    let events = run();
    let ends: Vec<usize> = events
        .iter()
        .enumerate()
        .filter(|(_, e)| matches!(e, AcpEvent::TurnDone { .. }))
        .map(|(i, _)| i)
        .collect();
    assert_eq!(ends.len(), 1, "{events:?}");
    // The main turn ends last, after the lane did.
    let ended = events
        .iter()
        .position(|e| matches!(e, AcpEvent::SubagentEnded { .. }))
        .expect("the lane ends");
    assert!(ends[0] > ended);
}
