//! `/new`, `/clear` and `/compact` for Claude's terminal agentic tabs (M11ay): its own `/clear` and `/compact`, and
//! the compaction line from the markers its stream gives (recorded in Task 0, Claude Code 2.1.337).

use super::*;
use crate::providers::{Action, Compaction, Event, Fresh, Provider};

fn sent_text(line: &str) -> String {
    let v: Value = serde_json::from_str(line).unwrap();
    assert_eq!(v["type"], "user");
    let content = &v["message"]["content"];
    content
        .as_str()
        .map(String::from)
        .or_else(|| content[0]["text"].as_str().map(String::from))
        .unwrap_or_default()
}

#[test]
fn new_conversation_sends_clear() {
    let out = CLAUDE.translator().encode(&Action::NewConversation);
    assert_eq!(out.len(), 1);
    assert_eq!(sent_text(&out[0]), "/clear");
    assert_eq!(CLAUDE.fresh(), Fresh::InPlace);
}

#[test]
fn compact_sends_compact() {
    let out = CLAUDE.translator().encode(&Action::Compact);
    assert_eq!(out.len(), 1);
    assert_eq!(sent_text(&out[0]), "/compact");
    assert!(CLAUDE.compacts());
}

#[test]
fn compact_marker_is_the_compaction_line() {
    let mut t = CLAUDE.translator();
    let events: Vec<Vec<Event>> = include_str!("../fixtures/claude-compact.jsonl")
        .lines()
        .map(|l| t.decode(l))
        .collect();
    let running = Event::Compaction {
        id: "compact-1".into(),
        state: Compaction::Running,
    };
    let done = Event::Compaction {
        id: "compact-1".into(),
        state: Compaction::Done,
    };
    assert_eq!(events, vec![vec![running], vec![done], vec![]]);
}

#[test]
fn a_failed_compaction_says_its_result() {
    let mut t = CLAUDE.translator();
    t.decode(r#"{"type":"system","subtype":"status","status":"compacting"}"#);
    let events =
        t.decode(r#"{"type":"system","subtype":"status","status":null,"compact_result":"failed"}"#);
    assert_eq!(
        events,
        vec![Event::Compaction {
            id: "compact-1".into(),
            state: Compaction::Failed("failed".into())
        }]
    );
}

/// The echo `--replay-user-messages` gives of a line fuxx wrote (`uuid` as sent, if any).
fn echo(text: &str, uuid: Option<&str>) -> String {
    let mut v = serde_json::json!({"type":"user","isReplay":true,
        "message":{"role":"user","content":text},"session_id":"s"});
    if let Some(uuid) = uuid {
        v["uuid"] = serde_json::json!(uuid);
    }
    v.to_string()
}

#[test]
fn the_echo_of_fuxxs_own_command_is_no_message_of_yours() {
    for (action, text) in [
        (Action::Compact, "/compact"),
        (Action::NewConversation, "/clear"),
    ] {
        let mut t = CLAUDE.translator();
        let out = t.encode(&action);
        let v: Value = serde_json::from_str(&out[0]).unwrap();
        let uuid = v["uuid"].as_str().map(String::from);
        assert!(uuid.is_some(), "{text}: written with an id of its own");
        // No message of yours was counted for it: its echo takes none.
        assert_eq!(t.decode(&echo(text, uuid.as_deref())), [], "{text}");
        // Echoed without the id: still known by its words, once.
        t.encode(&action);
        assert_eq!(t.decode(&echo(text, None)), [], "{text}");
        assert_eq!(
            t.decode(&echo(text, None)),
            [Event::Taken { id: None }],
            "{text}"
        );
    }
}
