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
