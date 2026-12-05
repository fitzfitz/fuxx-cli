//! The agent's compaction reports (the compaction chore, 2026-12-05): Claude's `compaction_update` as fuxx's
//! `AcpEvent::Compaction`.

mod common;

use common::*;
use fuxx_acp::{AcpEvent, CompactionState};
use serde_json::{Value, json};

/// A `session/update` line for session `s-new`.
fn update(u: Value) -> String {
    json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s-new", "update": u}}).to_string()
}

/// Claude's compaction reports (the compaction chore, 2026-12-05): each status its state; others, and the summary's
/// chunks, nothing.
#[test]
fn compaction_updates_become_compaction_events() {
    let mut c = ready();
    let said = |c: &mut fuxx_acp::AcpClient, u: Value| {
        feed(c, &update(u))
            .0
            .into_iter()
            .filter(|e| matches!(e, AcpEvent::Compaction { .. }))
            .collect::<Vec<_>>()
    };
    let compaction = |id: &str, state| AcpEvent::Compaction {
        id: id.into(),
        state,
    };
    let status = |id: &str, s: &str| json!({"sessionUpdate": "compaction_update", "compactionId": id, "status": s});
    assert_eq!(
        said(&mut c, status("c1", "in_progress")),
        vec![compaction("c1", CompactionState::Running)]
    );
    assert_eq!(
        said(&mut c, status("c1", "completed")),
        vec![compaction("c1", CompactionState::Done)]
    );
    let failed = json!({"sessionUpdate": "compaction_update", "compactionId": "c2", "status": "failed",
                        "error": "context too long"});
    assert_eq!(
        said(&mut c, failed),
        vec![compaction(
            "c2",
            CompactionState::Failed("context too long".into())
        )]
    );
    assert_eq!(
        said(&mut c, status("c3", "failed")),
        vec![compaction("c3", CompactionState::Failed(String::new()))]
    );
    assert_eq!(
        said(&mut c, status("c4", "cancelled")),
        vec![compaction("c4", CompactionState::Stopped)]
    );
    assert_eq!(said(&mut c, status("c5", "paused")), vec![]);
    let chunk = json!({"sessionUpdate": "compaction_summary_chunk", "compactionId": "c1",
                       "content": {"type": "text", "text": "So far"}});
    assert!(feed(&mut c, &update(chunk)).0.is_empty());
}

/// A subagent's compaction is its own session's, not the tab's.
#[test]
fn a_subagents_compaction_is_not_the_tabs() {
    let mut c = ready();
    let line = json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "child",
        "update": {"sessionUpdate": "compaction_update", "compactionId": "c1", "status": "in_progress"}}});
    let (events, _) = feed(&mut c, &line.to_string());
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, AcpEvent::Compaction { .. })),
        "{events:?}"
    );
}
