//! The agent's task list over ACP (M11bj Tasks 2–3): the older `plan`, and the plan operations `plan_update` /
//! `plan_removed` (`claude-agent-acp` 0.114.0 sends these because fuxx declares the `plan` capability). Only the
//! session's checklist is the list: a subagent's own TodoWrite plan and the approval card's plan are not.

mod common;

use common::*;
use fuxx_acp::{AcpEvent, AcpProfile, PlanEntry, PlanState};
use serde_json::{Value, json};

const CLAUDE_TASKS: &str = include_str!("fixtures/acp-claude-tasks.jsonl");

/// The recording's session id (its first `session/update`'s).
fn session_of(fixture: &str) -> String {
    fixture
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .find_map(|v| v["params"]["sessionId"].as_str().map(String::from))
        .expect("a session/update")
}

/// The recording's updates through a client with `profile`, its session open as the recording's.
fn plans(profile: &'static dyn AcpProfile, fixture: &str) -> Vec<Vec<PlanEntry>> {
    let mut c = ready_as(profile, &session_of(fixture));
    let updates: Vec<&str> = fixture
        .lines()
        .filter(|l| l.contains("\"session/update\""))
        .collect();
    let (events, _) = feed(&mut c, &updates.join("\n"));
    events
        .into_iter()
        .filter_map(|e| match e {
            AcpEvent::Plan(list) => Some(list),
            _ => None,
        })
        .collect()
}

fn entry(text: &str, state: PlanState) -> PlanEntry {
    PlanEntry {
        text: text.into(),
        state,
    }
}

fn update(u: Value) -> String {
    json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s-new", "update": u}})
        .to_string()
}

fn claude_events(lines: &[String]) -> Vec<AcpEvent> {
    let mut c = ready_as(&fuxx_acp::profiles::claude::PROFILE, "s-new");
    feed(&mut c, &lines.join("\n")).0
}

#[test]
fn plan_update_items_is_the_list() {
    let lists = plans(&fuxx_acp::profiles::claude::PROFILE, CLAUDE_TASKS);
    let done = |t| entry(t, PlanState::Done);
    assert_eq!(
        lists.last(),
        Some(&vec![
            done("write a.txt"),
            done("write b.txt"),
            done("write c.txt")
        ])
    );
    let midway = vec![
        done("write a.txt"),
        entry("write b.txt", PlanState::Active),
        entry("write c.txt", PlanState::Pending),
    ];
    assert!(lists.contains(&midway), "{lists:?}");
}

#[test]
fn plan_removed_clears_it() {
    let events = claude_events(&[
        update(
            json!({"sessionUpdate": "plan_update", "plan": {"type": "items", "planId": "plan",
            "entries": [{"content": "write a.txt", "status": "pending", "priority": "medium"}]}}),
        ),
        update(json!({"sessionUpdate": "plan_removed", "planId": "plan"})),
    ]);
    let lists: Vec<_> = events
        .into_iter()
        .filter_map(|e| match e {
            AcpEvent::Plan(l) => Some(l),
            _ => None,
        })
        .collect();
    assert_eq!(
        lists,
        vec![vec![entry("write a.txt", PlanState::Pending)], vec![]]
    );
}

#[test]
fn the_older_plan_still_reads() {
    let events = claude_events(&[update(json!({"sessionUpdate": "plan",
        "entries": [{"content": "write a.txt", "status": "in_progress", "priority": "medium"}]}))]);
    assert!(events.contains(&AcpEvent::Plan(vec![entry(
        "write a.txt",
        PlanState::Active
    )])));
}

/// Hand-written: one recording can't show a subagent's TodoWrite plan and an approved plan-mode plan together.
#[test]
fn a_subagents_and_the_approval_plan_are_not_the_list() {
    let items = |id: &str| {
        update(
            json!({"sessionUpdate": "plan_update", "plan": {"type": "items", "planId": id,
            "entries": [{"content": "scratch", "status": "pending", "priority": "medium"}]}}),
        )
    };
    let events = claude_events(&[
        items("plan:toolu_lane"),
        items("plan-mode"),
        update(json!({"sessionUpdate": "plan_removed", "planId": "plan:toolu_lane"})),
    ]);
    assert!(
        !events.iter().any(|e| matches!(e, AcpEvent::Plan(_))),
        "{events:?}"
    );
}

/// Any other agent's plan operations: whatever its plan id, the list.
#[test]
fn another_agents_plan_update_is_the_list() {
    let mut c = ready();
    let line = update(
        json!({"sessionUpdate": "plan_update", "plan": {"type": "items", "planId": "steps",
        "entries": [{"content": "write a.txt", "status": "completed"}]}}),
    );
    let (events, _) = feed(&mut c, &line);
    assert!(events.contains(&AcpEvent::Plan(vec![entry("write a.txt", PlanState::Done)])));
}

// ---- Task 3: the lists that come as a tool call's input, read when the call completes ----

const OPENCODE_TASKS: &str = include_str!("fixtures/acp-opencode-tasks.jsonl");
const AGY_TASKS: &str = include_str!("fixtures/acp-agy-tasks.jsonl");
const GEMINI_TASKS: &str = include_str!("fixtures/acp-gemini-tasks.jsonl");

fn all_done() -> Vec<PlanEntry> {
    ["write a.txt", "write b.txt", "write c.txt"]
        .into_iter()
        .map(|t| entry(t, PlanState::Done))
        .collect()
}

#[test]
fn opencode_todowrite_is_the_list() {
    let lists = plans(&fuxx_acp::profiles::opencode::PROFILE, OPENCODE_TASKS);
    assert_eq!(lists.last(), Some(&all_done()), "{lists:?}");
    let first = vec![
        entry("write a.txt", PlanState::Active),
        entry("write b.txt", PlanState::Pending),
        entry("write c.txt", PlanState::Pending),
    ];
    assert_eq!(lists.first(), Some(&first));
}

#[test]
fn agy_update_steps_is_the_list() {
    let lists = plans(&fuxx_acp::profiles::agy::PROFILE, AGY_TASKS);
    assert_eq!(lists.last(), Some(&all_done()), "{lists:?}");
    // agy's `done` reads as done, and each update_steps call gives one list.
    assert_eq!(lists.len(), 4);
}

/// Gemini 0.72.0 kept no list in the recording (no `write_todos`, even asked for by name): a later Gemini that
/// starts sending one is noticed here.
#[test]
fn gemini_sends_no_list() {
    assert!(plans(&fuxx_acp::profiles::gemini::PROFILE, GEMINI_TASKS).is_empty());
}

/// A list tool's call that fails took no effect: its list isn't shown.
#[test]
fn a_failed_list_call_is_no_list() {
    let mut c = ready_as(&fuxx_acp::profiles::opencode::PROFILE, "s-new");
    let lines = [
        update(
            json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "title": "todowrite", "kind": "other",
            "status": "in_progress", "rawInput": {"todos": [{"content": "write a.txt", "status": "pending"}]}}),
        ),
        update(
            json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "failed"}),
        ),
    ];
    let (events, _) = feed(&mut c, &lines.join("\n"));
    assert!(
        !events.iter().any(|e| matches!(e, AcpEvent::Plan(_))),
        "{events:?}"
    );
}

/// Review fix: a subagent's own list call (agy's `<child>:<call>`) is its own, not the tab's list.
#[test]
fn a_subagents_list_call_is_its_own() {
    let mut c = ready_as(&fuxx_acp::profiles::agy::PROFILE, "s-new");
    let child = "0d2f1c3a-1111-2222-3333-444455556666";
    let lines = [
        update(
            json!({"sessionUpdate": "tool_call", "toolCallId": format!("{child}:c1"), "kind": "other",
            "title": "Run update_steps", "status": "in_progress",
            "rawInput": {"steps": [{"title": "scratch", "status": "pending"}]}}),
        ),
        update(
            json!({"sessionUpdate": "tool_call_update", "toolCallId": format!("{child}:c1"),
            "status": "completed"}),
        ),
    ];
    let (events, _) = feed(&mut c, &lines.join("\n"));
    assert!(
        !events.iter().any(|e| matches!(e, AcpEvent::Plan(_))),
        "{events:?}"
    );
}
