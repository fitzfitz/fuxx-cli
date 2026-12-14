//! Codex's background terminals (M11bj Task 5, Codex 0.174.0): a command still running at its turn's end is a shell
//! Codex can stop (`thread/backgroundTerminals/terminate`), named by its `processId`; its pushed output's last line
//! and its late `item/completed` end it.

mod common;

use common::*;
use fuxx_acp::{AcpAction, AcpEvent, AgentClient, ShellEnd};

const BACKGROUND: &str = include_str!("fixtures/codex-background.jsonl");
const STOP: &str = include_str!("fixtures/codex-background-stop.jsonl");

/// The probe answered initialize 1, thread/start 2, turn/start 3; the client asks them as 1, 4, 5.
const IDS: [(i64, i64); 3] = [(1, 1), (2, 4), (3, 5)];

#[test]
fn a_running_command_at_turn_end_is_a_stoppable_shell() {
    let (_, events, _) = turn("Run it in the background", &renumber(BACKGROUND, &IDS));
    let started = events.iter().position(|e| {
        matches!(e, AcpEvent::ShellStarted { id, stop: true, pid: None, command, .. }
            if id == "8988" && command.contains("sleep"))
    });
    let turn_done = events
        .iter()
        .position(|e| matches!(e, AcpEvent::TurnDone { .. }));
    assert!(started.is_some() && started < turn_done, "{events:?}");
    assert!(
        events.iter().any(
            |e| matches!(e, AcpEvent::ShellLine { id, line } if id == "8988" && line == "done")
        ),
        "{events:?}"
    );
    assert!(matches!(
        events.last(),
        Some(AcpEvent::ShellEnded { id, end: ShellEnd::Done }) if id == "8988"
    ));
}

#[test]
fn stop_terminates_it() {
    // Up to the turn's end (the probe's own list and terminate answers come after it).
    let lines: Vec<&str> = STOP.lines().collect();
    let until_done = lines
        .iter()
        .position(|l| l.contains("turn/completed"))
        .unwrap();
    let head = lines[..=until_done].join("\n");
    let (mut c, events, _) = turn("Run it in the background", &renumber(&head, &IDS));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, AcpEvent::ShellStarted { id, .. } if id == "79228"))
    );
    let out = c.act(AcpAction::StopShell { id: "79228".into() }).lines;
    let asked = sent(&out, "thread/backgroundTerminals/terminate");
    assert_eq!(asked.len(), 1, "{out:?}");
    assert_eq!(asked[0]["params"]["processId"], "79228");
    assert_eq!(
        asked[0]["params"]["threadId"],
        "01a265b5-33ca-7682-976a-7dd0208c1380"
    );
    let id = asked[0]["id"].as_i64().unwrap();
    let tail = lines[until_done + 1..].join("\n");
    let (events, _) = feed(&mut c, &renumber(&tail, &[(5, id)]));
    assert!(
        events.iter().any(
            |e| matches!(e, AcpEvent::ShellEnded { id, end: ShellEnd::Stopped } if id == "79228")
        ),
        "{events:?}"
    );
}

/// Review fix (hand-written error): a terminate Codex refused leaves the shell running; its own later end reads as
/// it ended, not "Stopped".
#[test]
fn a_refused_terminate_is_no_stop() {
    let lines: Vec<&str> = STOP.lines().collect();
    let until_done = lines
        .iter()
        .position(|l| l.contains("turn/completed"))
        .unwrap();
    let head = lines[..=until_done].join("\n");
    let (mut c, _, _) = turn("Run it in the background", &renumber(&head, &IDS));
    let out = c.act(AcpAction::StopShell { id: "79228".into() }).lines;
    let id = sent(&out, "thread/backgroundTerminals/terminate")[0]["id"].clone();
    let refused =
        serde_json::json!({"id": id, "error": {"code": -32600, "message": "no such terminal"}});
    feed(&mut c, &refused.to_string());
    let ended = serde_json::json!({"method": "item/completed", "params": {
        "threadId": "01a265b5-33ca-7682-976a-7dd0208c1380", "turnId": "u",
        "item": {"type": "commandExecution", "id": "exec-2517cc6b-687d-4c33-93b7-ac77027171a1", "status": "completed",
                 "exitCode": 0, "processId": "79228", "command": "sleep 60"}}});
    let (events, _) = feed(&mut c, &ended.to_string());
    assert!(
        events.iter().any(
            |e| matches!(e, AcpEvent::ShellEnded { id, end: ShellEnd::Done } if id == "79228")
        ),
        "{events:?}"
    );
}
