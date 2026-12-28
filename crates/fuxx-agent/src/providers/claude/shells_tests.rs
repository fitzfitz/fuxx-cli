use crate::providers::claude::CLAUDE;
use crate::providers::{Action, Event, Provider, ShellEnd};
use serde_json::{Value, json};
use std::path::PathBuf;

const SHELLS: &str = include_str!("../fixtures/claude-background-shells.jsonl");
const MOVED: &str = include_str!("../fixtures/claude-background-moved.jsonl");
const MONITOR: &str = include_str!("../fixtures/claude-monitor.jsonl");
const QUEUE: &str = include_str!("../fixtures/claude-queue.jsonl");

fn decode_all(text: &str) -> Vec<Event> {
    let mut t = CLAUDE.translator();
    text.lines().flat_map(|l| t.decode(l)).collect()
}

fn shell_events(ev: &[Event]) -> Vec<&Event> {
    ev.iter()
        .filter(|e| matches!(e, Event::ShellStarted { .. } | Event::ShellEnded { .. }))
        .collect()
}

/// Each list of what runs (M11bl), by id.
fn lists(ev: &[Event]) -> Vec<Vec<&str>> {
    ev.iter()
        .filter_map(|e| match e {
            Event::ShellsLive(tasks) => Some(tasks.iter().map(|t| t.id.as_str()).collect()),
            _ => None,
        })
        .collect()
}

#[test]
fn background_shells_fixture() {
    let ev = decode_all(SHELLS);
    let shells = shell_events(&ev);
    let dir = "/private/tmp/claude-502/-tmp-fx/1bcf2865-482a-4bd6-9e13-f6e08c448d88/tasks";
    assert_eq!(
        shells,
        [
            &Event::ShellStarted {
                id: "bgx0c802g".into(),
                call: "toolu_01TemeDhovkWgPbSZF6sQprD".into(),
                description: "Sleep for two minutes in Python".into(),
                command: "python3 -c 'import time; time.sleep(120)'".into(),
                output: Some(PathBuf::from(format!("{dir}/bgx0c802g.output"))),
                stop: true,
                pid: None,
                since: None,
            },
            &Event::ShellStarted {
                id: "bscwsxv03".into(),
                call: "toolu_011VXxGjWBqzMsjqBd4Q8ebD".into(),
                description: "Print three steps with pauses".into(),
                command: "for i in 1 2 3; do echo step $i; sleep 3; done".into(),
                output: Some(PathBuf::from(format!("{dir}/bscwsxv03.output"))),
                stop: true,
                pid: None,
                since: None,
            },
            &Event::ShellEnded {
                id: "bscwsxv03".into(),
                end: ShellEnd::Done,
                output: Some(PathBuf::from(format!("{dir}/bscwsxv03.output"))),
            },
            &Event::ShellEnded {
                id: "bgx0c802g".into(),
                end: ShellEnd::Stopped,
                output: Some(PathBuf::from(format!("{dir}/bgx0c802g.output"))),
            },
        ]
    );
    assert_eq!(
        lists(&ev),
        [
            vec!["bgx0c802g"],
            vec!["bgx0c802g", "bscwsxv03"],
            vec!["bgx0c802g"],
            vec![],
        ],
        "and Claude's own list of what runs, on every change"
    );
    // Neither is a subagent's lane.
    assert!(
        !ev.iter()
            .any(|e| matches!(e, Event::SubagentStarted { .. }))
    );
}

#[test]
fn a_foreground_bash_task_is_no_shell() {
    assert!(shell_events(&decode_all(QUEUE)).is_empty());
}

/// A foreground command that outlives its timeout goes on in the background (M11bl): a shell from then, with its
/// command and its time from its start; its result, right after, names the file.
#[test]
fn a_command_moved_to_the_background_is_a_shell() {
    let ev = decode_all(MOVED);
    let told: Vec<_> = shell_events(&ev)
        .into_iter()
        .map(|e| match e {
            Event::ShellStarted {
                id,
                command,
                output,
                since,
                ..
            } => {
                assert!(command.contains("sleep 1"), "{command}");
                assert!(since.is_some(), "its time is from its start");
                (id.as_str(), output.is_some(), None)
            }
            Event::ShellEnded { id, end, .. } => (id.as_str(), true, Some(*end)),
            _ => unreachable!(),
        })
        .collect();
    let id = "b93gw3i1u";
    assert_eq!(
        told,
        [
            (id, false, None),
            (id, true, None),
            (id, true, Some(ShellEnd::Done)),
        ]
    );
    assert_eq!(lists(&ev), [vec![id], vec![]]);
}

/// Claude's Monitor runs a command and tells its lines as events: listed as a shell is.
#[test]
fn a_monitor_is_a_shell() {
    let ev = decode_all(MONITOR);
    let shells = shell_events(&ev);
    assert!(
        matches!(
            shells.as_slice(),
            [
                Event::ShellStarted { id, description, command, output: None, since: None, .. },
                Event::ShellEnded { end: ShellEnd::Done, output: Some(_), .. },
            ] if id == "b1pgpcigy" && description == "Watch the ticks" && !command.is_empty()
        ),
        "{shells:?}"
    );
}

/// Claude's word for a task that is "not activity": neither its start nor the list shows it. A subagent in the list
/// is a lane, not a shell.
#[test]
fn an_ambient_task_is_left_out() {
    let mut t = CLAUDE.translator();
    let start = json!({"type":"system","subtype":"task_started","task_id":"b7","tool_use_id":"toolu_z",
        "description":"Keep warm","is_backgrounded":true,"task_type":"local_bash","ambient":true});
    let list = json!({"type":"system","subtype":"background_tasks_changed","tasks":[
        {"task_id":"b7","task_type":"local_bash","description":"Keep warm","ambient":true},
        {"task_id":"a1","task_type":"local_agent","description":"Explore"},
        {"task_id":"b8","task_type":"local_bash","description":"Serve"}]});
    let result = json!({"type":"user","message":{"role":"user","content":[{"type":"tool_result",
        "tool_use_id":"toolu_z","content":"ok"}]}});
    let ev: Vec<Event> = [start, list, result]
        .iter()
        .flat_map(|l| t.decode(&l.to_string()))
        .collect();
    assert!(shell_events(&ev).is_empty());
    assert_eq!(lists(&ev), [["b8"]]);
}

/// The lines of one background shell: its call, its start and (without the tool_result) its
/// notification saying `status` and `summary`.
fn one_shell(t: &mut Box<dyn crate::providers::Translator>, result: bool) -> Vec<Event> {
    let lines = [
        json!({"type":"assistant","message":{"id":"m1","content":[{"type":"tool_use",
                "id":"toolu_a","name":"Bash","input":{"command":"cargo test",
                "description":"Run the tests","run_in_background":true}}]}}),
        json!({"type":"system","subtype":"task_started","task_id":"b1",
                "tool_use_id":"toolu_a","description":"Run the tests","is_backgrounded":true,
                "task_type":"local_bash"}),
    ];
    let mut ev: Vec<Event> = lines
        .iter()
        .flat_map(|l| t.decode(&l.to_string()))
        .collect();
    if result {
        ev.extend(
            t.decode(
                &json!({"type":"user","message":{"role":"user","content":[{"type":"tool_result",
                "tool_use_id":"toolu_a","content":"Command running in background with ID: b1. \
                Output is being written to: /tmp/fx/tasks/b1.output. You will be notified when \
                it completes.","is_error":false}]}})
                .to_string(),
            ),
        );
    }
    ev
}

fn notify(status: &str, summary: &str, output: &str) -> String {
    json!({"type":"system","subtype":"task_notification","task_id":"b1",
            "tool_use_id":"toolu_a","status":status,"output_file":output,"summary":summary})
    .to_string()
}

#[test]
fn a_nonzero_exit_is_a_failed_shell() {
    let mut t = CLAUDE.translator();
    one_shell(&mut t, true);
    let ev = t.decode(&notify(
        "completed",
        "Background command \"Run the tests\" completed (exit code 101)",
        "/tmp/fx/tasks/b1.output",
    ));
    assert!(matches!(
        ev.as_slice(),
        [Event::ShellEnded {
            end: ShellEnd::Failed,
            ..
        }]
    ));
    let mut t = CLAUDE.translator();
    one_shell(&mut t, true);
    let ev = t.decode(&notify("failed", "Run the tests", ""));
    assert!(matches!(
        ev.as_slice(),
        [Event::ShellEnded {
            end: ShellEnd::Failed,
            // No file said: the state keeps the one its start named.
            output: None,
            ..
        }]
    ));
}

#[test]
fn a_notification_before_the_result_still_starts_and_ends_it() {
    let mut t = CLAUDE.translator();
    let started = one_shell(&mut t, false);
    assert!(shell_events(&started).is_empty(), "held for its result");
    let ev = t.decode(&notify("completed", "done", "/tmp/fx/tasks/b1.output"));
    let out = Some(PathBuf::from("/tmp/fx/tasks/b1.output"));
    assert_eq!(
        ev,
        [
            Event::ShellStarted {
                id: "b1".into(),
                call: "toolu_a".into(),
                description: "Run the tests".into(),
                command: "cargo test".into(),
                output: out.clone(),
                stop: true,
                pid: None,
                since: None,
            },
            Event::ShellEnded {
                id: "b1".into(),
                end: ShellEnd::Done,
                output: out,
            },
        ]
    );
    // A notification for a task that was no shell says nothing.
    assert!(t.decode(&notify("completed", "done", "")).is_empty());
}

/// A background `cargo test` only started: its call's result is no pass (the status line
/// said "checks pass" while it ran).
#[test]
fn a_background_check_has_no_outcome_yet() {
    use crate::agent_activity::Outcome;
    let mut t = CLAUDE.translator();
    let ev = one_shell(&mut t, true);
    let check = ev.iter().rev().find_map(|e| match e {
        Event::Activity { id, activity } if id == "toolu_a" => activity.check.clone(),
        _ => None,
    });
    assert_eq!(check.map(|c| c.outcome), Some(Outcome::Unknown));
}

#[test]
fn stop_shell_writes_stop_task() {
    let mut t = CLAUDE.translator();
    let out = t.encode(&Action::StopShell { id: "b1".into() });
    assert_eq!(out.len(), 1);
    let v: Value = serde_json::from_str(&out[0]).unwrap();
    assert_eq!(v["type"], "control_request");
    assert_eq!(v["request"]["subtype"], "stop_task");
    assert_eq!(v["request"]["task_id"], "b1");
    // A refused one is said as the shell's.
    let ev = t.decode(
        &json!({"type":"control_response","response":{"subtype":"error",
            "request_id": v["request_id"], "error":"No such task"}})
        .to_string(),
    );
    assert_eq!(
        ev,
        [Event::Notice(
            "Couldn't stop the shell: No such task".into()
        )]
    );
}
