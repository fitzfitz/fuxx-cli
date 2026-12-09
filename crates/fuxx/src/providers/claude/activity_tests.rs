use super::*;
use crate::agent_activity::{Activity, Check, CheckWhat, How, Outcome, ToolKind, Touch};
use crate::providers::claude::{CLAUDE, transcript_events};
use crate::providers::{Action, Event, Past, Provider};
use serde_json::json;

const ACTIVITY: &str = include_str!("../fixtures/claude-activity.jsonl");

fn decode_all(p: &dyn Provider, text: &str) -> Vec<Event> {
    let mut t = p.translator();
    text.lines().flat_map(|l| t.decode(l)).collect()
}

fn activity_of(ev: &[Event], id: &str) -> Activity {
    ev.iter()
        .rev()
        .find_map(|e| match e {
            Event::Activity { id: i, activity } if i == id => Some(activity.clone()),
            _ => None,
        })
        .expect(id)
}

#[test]
fn the_activity_fixture_says_it_is_synthetic() {
    assert!(
        ACTIVITY
            .lines()
            .next()
            .unwrap()
            .contains("\"synthetic\": true")
    );
}

#[test]
fn every_tool_gets_an_activity_after_its_start_and_after_its_finish() {
    let ev = decode_all(&CLAUDE, ACTIVITY);
    for id in (1..=8).map(|n| format!("toolu_act_{n}")) {
        let at = |pred: &dyn Fn(&Event) -> bool| ev.iter().position(pred).expect(&id);
        let started = at(&|e| matches!(e, Event::ToolStarted { id: i, .. } if *i == id));
        let finished = at(&|e| matches!(e, Event::ToolFinished { id: i, .. } if *i == id));
        assert!(matches!(&ev[started + 1], Event::Activity { id: i, .. } if *i == id));
        assert!(matches!(&ev[finished + 1], Event::Activity { id: i, .. } if *i == id));
    }
}

#[test]
fn bash_reads_its_description_command_and_exit() {
    let a = activity_of(&decode_all(&CLAUDE, ACTIVITY), "toolu_act_5");
    assert_eq!(a.said.as_deref(), Some("Run the CLI tests"));
    assert!(matches!(
        a.check,
        Some(Check {
            what: CheckWhat::Tests,
            outcome: Outcome::Failed {
                failed: Some(1),
                of: Some(3),
                ..
            },
            ..
        })
    ));
    assert_eq!(
        exit_code("Exit code 2\nls: nope: No such file or directory"),
        Some(2)
    );
    assert_eq!(exit_code("total 8"), None);
    let ls = activity_of(&decode_all(&CLAUDE, ACTIVITY), "toolu_act_7");
    assert_eq!(
        (ls.exit, ls.failed.as_deref()),
        (Some(2), Some("ls: nope: No such file or directory"))
    );
}

#[test]
fn read_edit_write_grep_and_glob_fill_touches() {
    let ev = decode_all(&CLAUDE, ACTIVITY);
    assert_eq!(
        activity_of(&ev, "toolu_act_1").touches[0].how,
        How::Read {
            lines: Some((80, 400))
        }
    );
    assert_eq!(
        activity_of(&ev, "toolu_act_2").touches[0].how,
        How::ScriptTouched
    );
    assert_eq!(
        activity_of(&ev, "toolu_act_3").touches[0].how,
        How::Changed {
            plus: Some(2),
            minus: Some(1),
            at: None
        }
    );
    assert_eq!(
        activity_of(&ev, "toolu_act_4").touches,
        vec![Touch {
            path: "src/help_commands.rs".into(),
            how: How::Searched { matches: Some(3) }
        }]
    );
    let write = activity_at_start(
        "Write",
        &json!({"file_path": "/tmp/fx/code/my-app/src/link_route.rs", "content": "a\n".repeat(41)}),
    );
    assert_eq!(
        write.touches[0].how,
        How::Changed {
            plus: Some(41),
            minus: None,
            at: None
        }
    );
    let glob = activity_at_start("Glob", &json!({"pattern": "**/*.rs"}));
    assert_eq!(
        (glob.kind, glob.touches.len(), glob.derived.as_str()),
        (ToolKind::Search, 0, "Listed **/*.rs")
    );
    let files = grep_touches(
        &json!({"pattern": "METHODS", "output_mode": "files_with_matches"}),
        "Found 2 files\nsrc/a.rs\nsrc/b.rs",
    );
    assert_eq!(files.len(), 2);
}

#[test]
fn a_failed_edit_touches_nothing_changed() {
    let a = activity_of(&decode_all(&CLAUDE, ACTIVITY), "toolu_act_6");
    assert_eq!(
        a.failed.as_deref(),
        Some("String to replace not found in file.")
    );
    assert_eq!(a.changed().count(), 0);
    assert!(a.real_failure());
}

#[test]
fn a_denied_call_is_not_run() {
    // The deny fixture: decode up to its can_use_tool line, encode Action::Deny for it,
    // then decode the rest.
    let text = include_str!("../fixtures/claude-permission-deny.jsonl");
    let mut t = CLAUDE.translator();
    let mut events = Vec::new();
    let mut write_call_id = String::new();
    for line in text.lines() {
        let v: serde_json::Value = serde_json::from_str(line).unwrap();
        events.extend(t.decode(line));
        if v["request"]["subtype"] == "can_use_tool" {
            write_call_id = v["request"]["tool_use_id"].as_str().unwrap().to_string();
            let id = v["request_id"].as_str().unwrap().to_string();
            assert!(
                !t.encode(&Action::Deny {
                    id,
                    reason: Some("Not now".into())
                })
                .is_empty()
            );
        }
    }
    let a = activity_of(&events, &write_call_id);
    assert!(a.not_run && !a.real_failure());
    assert_eq!(a.changed().count(), 0);
}

#[test]
fn history_rebuilds_the_same_activities() {
    let transcript: String = ACTIVITY
        .lines()
        .filter(|l| l.contains("\"type\": \"assistant\"") || l.contains("\"type\": \"user\""))
        .collect::<Vec<_>>()
        .join("\n");
    let live = decode_all(&CLAUDE, ACTIVITY);
    let past: Vec<Event> = transcript_events(&transcript)
        .into_iter()
        .filter_map(|p| match p {
            Past::Event(e) => Some(e),
            _ => None,
        })
        .collect();
    for n in 1..=8 {
        let id = format!("toolu_act_{n}");
        assert_eq!(activity_of(&live, &id), activity_of(&past, &id), "{id}");
    }
    // A denied call: live it was denied in fuxx; in the history only its result says so.
    let deny = include_str!("../fixtures/claude-permission-deny.jsonl").replace(
        "\"content\": \"Not now\"",
        &format!("\"content\": {:?}", deny_message(Some("Not now"))),
    );
    let mut t = CLAUDE.translator();
    let mut live = Vec::new();
    let mut call = String::new();
    for line in deny.lines() {
        let v: serde_json::Value = serde_json::from_str(line).unwrap();
        live.extend(t.decode(line));
        if v["request"]["subtype"] == "can_use_tool" {
            call = v["request"]["tool_use_id"].as_str().unwrap().to_string();
            let id = v["request_id"].as_str().unwrap().to_string();
            t.encode(&Action::Deny {
                id,
                reason: Some("Not now".into()),
            });
        }
    }
    let transcript: String = deny
        .lines()
        .filter(|l| l.contains("\"type\": \"assistant\"") || l.contains("\"type\": \"user\""))
        .collect::<Vec<_>>()
        .join("\n");
    let past: Vec<Event> = transcript_events(&transcript)
        .into_iter()
        .filter_map(|p| match p {
            Past::Event(e) => Some(e),
            _ => None,
        })
        .collect();
    let (live, past) = (activity_of(&live, &call), activity_of(&past, &call));
    assert!(past.not_run, "the history knows the call was denied");
    assert_eq!(live, past);
}

#[test]
fn claudes_exit_code_line_is_never_a_first_error() {
    let (_, call) = call_started("Bash", &json!({"command": "cargo fmt --check"}));
    let a = call_finished(
        call,
        false,
        "Exit code 1\nDiff in /tmp/fx/code/my-app/src/api.rs at line 3:\n",
        false,
    );
    assert_eq!(
        a.check.unwrap().outcome,
        Outcome::Failed {
            failed: None,
            of: None,
            first_error: Some("Diff in /tmp/fx/code/my-app/src/api.rs at line 3:".into()),
        }
    );
    let (_, call) = call_started("Bash", &json!({"command": "ls nope"}));
    let a = call_finished(
        call,
        false,
        "Exit code 2\nls: nope: No such file or directory",
        false,
    );
    assert_eq!(
        a.failed.as_deref(),
        Some("ls: nope: No such file or directory")
    );
    // grep's exit 1 with no match: Claude's result is the Exit code line alone.
    let (_, call) = call_started("Bash", &json!({"command": "rg -n NOPE src/api.rs"}));
    let a = call_finished(call, false, "Exit code 1", false);
    assert_eq!(a.failed, None);
}
