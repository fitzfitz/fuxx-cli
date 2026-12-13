use super::*;
use crate::agent_activity::{Activity, How};
use crate::providers::agy::{AGY, AgyTranslator, command_output};
use crate::providers::{Event, Provider, Translator};
use serde_json::json;

const TOOLS: &str = include_str!("../fixtures/agy-tools.jsonl");
const ASK_TRANSCRIPT: &str = include_str!("../fixtures/agy-ask-transcript.jsonl");

fn activities(ev: &[Event]) -> Vec<(String, Activity)> {
    ev.iter()
        .filter_map(|e| match e {
            Event::Activity { id, activity } => Some((id.clone(), activity.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn agy_command_exit_is_the_header_s_code() {
    assert_eq!(
        command_output(
            "Created At: x\nCompleted At: x\nCommand exited with code 1.\n\nCommand output:\nboom\n"
        ),
        ("boom\n".into(), Some(1))
    );
    assert_eq!(command_output("plain"), ("plain".into(), None));
}

#[test]
fn agy_steps_fill_activities_without_counts() {
    let mut t = AGY.translator();
    let ev: Vec<Event> = TOOLS.lines().flat_map(|l| t.decode(l)).collect();
    let started = |name: &str| {
        ev.iter()
            .find_map(|e| match e {
                Event::ToolStarted { id, name: n, .. } if n == name => Some(id.clone()),
                _ => None,
            })
            .expect(name)
    };
    let last = |id: &str| {
        activities(&ev)
            .into_iter()
            .rev()
            .find(|(i, _)| i == id)
            .map(|(_, a)| a)
            .expect(id)
    };
    assert_eq!(
        last(&started("read_file")).touches[0].how,
        How::Read { lines: None }
    );
    let changed = How::Changed {
        plus: None,
        minus: None,
        at: None,
    };
    assert_eq!(last(&started("edit_file")).touches[0].how, changed);
    assert_eq!(last(&started("write_file")).touches[0].how, changed);
    let ls = last(&started("run_command"));
    assert_eq!(ls, {
        let r = crate::agent_activity_command::read_command("ls");
        Activity {
            kind: r.kind,
            derived: r.derived,
            touches: r.touches,
            exit: Some(0),
            ..Default::default()
        }
    });
    assert!(activities(&ev).iter().all(|(_, a)| a.said.is_none()));
}

#[test]
fn an_agy_lane_s_tool_summary_is_its_words() {
    let mut t = AgyTranslator::default();
    let line = ASK_TRANSCRIPT
        .lines()
        .find(|l| l.contains("toolSummary"))
        .unwrap();
    let ev = t.decode_followed("lane-1", line);
    let (_, activity) = activities(&ev).pop().expect("an activity");
    assert_eq!(
        activity.said.as_deref(),
        Some("List workspace directory contents")
    );
}

#[test]
fn an_agy_lane_s_failing_command_is_not_ok() {
    let mut t = AgyTranslator::default();
    let call = json!({"step_index": 3, "type": "PLANNER_RESPONSE", "tool_calls": [
            {"name": "run_command", "args": {"CommandLine": "\"cargo build\""}}]});
    let result = json!({"step_index": 4, "type": "GENERIC",
            "content": "Created At: x\nCompleted At: x\nCommand exited with code 1.\n\nCommand output:\nerror: could not compile `my-app`\n"});
    t.decode_followed("lane-1", &call.to_string());
    let ev = t.decode_followed("lane-1", &result.to_string());
    assert!(
        ev.iter()
            .any(|e| matches!(e, Event::ToolFinished { ok: false, .. }))
    );
    let (_, activity) = activities(&ev).pop().expect("an activity");
    assert_eq!(activity.exit, Some(1));
}

#[test]
fn an_agy_result_s_exit_is_only_its_command_s() {
    let mut t = AgyTranslator::default();
    let call = json!({"step_index": 3, "type": "PLANNER_RESPONSE", "tool_calls": [
            {"name": "read_file", "args": {"Path": "\"src/api.rs\""}},
            {"name": "run_command", "args": {"CommandLine": "\"cargo build\""}}]});
    let result = json!({"step_index": 4, "type": "GENERIC",
            "content": "Created At: x\nCompleted At: x\nCommand exited with code 1.\n\nCommand output:\nerror: could not compile `my-app`\n"});
    t.decode_followed("lane-1", &call.to_string());
    let ev = t.decode_followed("lane-1", &result.to_string());
    let oks: Vec<(String, bool)> = ev
        .iter()
        .filter_map(|e| match e {
            Event::ToolFinished { id, ok, .. } => Some((id.clone(), *ok)),
            _ => None,
        })
        .collect();
    assert_eq!(
        oks,
        vec![("lane-1-3-0".into(), true), ("lane-1-3-1".into(), false)]
    );
    let found = activities(&ev);
    assert_eq!(found[0].1.exit, None, "the read has no exit");
    assert_eq!(found[0].1.failed, None);
    assert_eq!(found[1].1.exit, Some(1));
}

#[test]
fn agy_activities_at_start() {
    let read = activity_at_start(
        "read_file",
        &json!({"Path": "/tmp/fx/code/my-app/src/api.rs"}),
        None,
    );
    assert_eq!(read.derived, "Read api.rs");
    let other = activity_at_start("browser", &json!({}), Some("Open the docs".into()));
    assert_eq!(other.title(), "Open the docs");
}
