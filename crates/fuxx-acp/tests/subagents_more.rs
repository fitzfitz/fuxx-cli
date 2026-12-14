//! Subagents that come as one tool call of the main agent's (M11bj Task 3): opencode's `task` and Gemini's
//! "Delegating to agent '…'" calls each get a lane named by the call, started with its task and ended by the call's
//! own end (neither sends its subagent's own steps).

mod common;

use common::*;
use fuxx_acp::{AcpEvent, AcpProfile, SessionId, StopReason};
use serde_json::Value;

const OPENCODE: &str = include_str!("fixtures/acp-opencode-subagent.jsonl");
const GEMINI: &str = include_str!("fixtures/acp-gemini-subagent.jsonl");

fn lane_events(profile: &'static dyn AcpProfile, fixture: &str) -> Vec<AcpEvent> {
    let main = fixture
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .find_map(|v| v["params"]["sessionId"].as_str().map(String::from))
        .expect("a session/update");
    let mut c = ready_as(profile, &main);
    let updates: Vec<&str> = fixture
        .lines()
        .filter(|l| l.contains("\"session/update\""))
        .collect();
    feed(&mut c, &updates.join("\n"))
        .0
        .into_iter()
        .filter(|e| {
            matches!(
                e,
                AcpEvent::SubagentStarted { .. }
                    | AcpEvent::SubagentTask { .. }
                    | AcpEvent::SubagentEnded { .. }
            )
        })
        .collect()
}

#[test]
fn opencode_subagent_gets_a_lane() {
    let events = lane_events(&fuxx_acp::profiles::opencode::PROFILE, OPENCODE);
    let lane = SessionId("call_c4ec8e16398a402c8f4a561b".into());
    assert!(
        matches!(&events[0], AcpEvent::SubagentStarted { lane: l, title, .. }
            if *l == lane && title == "Read a.txt and report"),
        "{events:?}"
    );
    assert!(
        matches!(&events[1], AcpEvent::SubagentTask { lane: l, text } if *l == lane && text.starts_with("Read the file named a.txt")),
        "{events:?}"
    );
    assert_eq!(
        events[2],
        AcpEvent::SubagentEnded {
            lane,
            stop: StopReason::EndTurn
        }
    );
    assert_eq!(events.len(), 3);
}

#[test]
fn gemini_subagent_gets_a_lane() {
    let events = lane_events(&fuxx_acp::profiles::gemini::PROFILE, GEMINI);
    let lane = SessionId("invoke_agent__call_16325394055811683194".into());
    assert!(
        matches!(&events[0], AcpEvent::SubagentStarted { lane: l, title, .. }
            if *l == lane && title == "codebase_investigator"),
        "{events:?}"
    );
    assert!(
        matches!(events.last(), Some(AcpEvent::SubagentEnded { lane: l, stop: StopReason::EndTurn }) if *l == lane)
    );
    // The call denied by policy (an update with no start) is no lane.
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, AcpEvent::SubagentStarted { .. }))
            .count(),
        1
    );
}
