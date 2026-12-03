//! Claude's own extras over ACP (M11av Task 5), read by its profile: a subagent's tool calls filed under its lane
//! (`_meta.claudeCode.parentToolUseId`) and Claude's live rate limits (`usage_update._meta["_claude/rateLimit"]`).

mod common;

use common::*;
use fuxx_acp::profiles::claude;
use fuxx_acp::{AcpEvent, LimitStatus, RateWindow, SessionId};

const MAIN: &str = "8fc368df-9f5b-4c68-a7e4-234f63e85576";

/// The subagent part of the rich fixture: the lane's lines and its child's tool calls.
fn subagent_lines() -> String {
    include_str!("fixtures/acp-claude-rich.jsonl")
        .lines()
        .filter(|l| {
            l.contains("subagent_update")
                || l.contains("session_message")
                || l.contains("parentToolUseId")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn child_parents(events: &[AcpEvent]) -> Vec<Option<SessionId>> {
    events
        .iter()
        .filter_map(|e| {
            if let AcpEvent::ToolStarted(call) = e {
                Some(call.parent.clone())
            } else {
                None
            }
        })
        .collect()
}

#[test]
fn a_subagents_tool_calls_file_under_its_lane() {
    let mut c = ready_as(&claude::PROFILE, MAIN);
    let (events, _) = feed(&mut c, &subagent_lines());
    let parents = child_parents(&events);
    assert!(!parents.is_empty(), "{events:?}");
    assert!(
        parents
            .iter()
            .all(|p| p.as_ref() == Some(&SessionId("aeae3593293aede09".into()))),
        "{parents:?}"
    );
}

/// The plain fixture's session: its usage line is that session's.
const PLAIN: &str = "7f2140dc-6b97-47d4-898e-11b5af6944b2";

fn plain_usage() -> &'static str {
    include_str!("fixtures/acp-claude-plain.jsonl")
        .lines()
        .find(|l| l.contains("_claude/rateLimit"))
        .unwrap()
}

#[test]
fn a_generic_profile_reads_no_rate_limits() {
    let mut c = ready_as(&AGENT, PLAIN);
    let (events, _) = feed(&mut c, plain_usage());
    assert!(!events.iter().any(|e| matches!(e, AcpEvent::RateLimit(_))));
}

#[test]
fn claudes_rate_limits_come_from_usage() {
    let mut c = ready_as(&claude::PROFILE, PLAIN);
    let (events, _) = feed(&mut c, plain_usage());
    let windows: Vec<&RateWindow> = events
        .iter()
        .filter_map(|e| {
            if let AcpEvent::RateLimit(w) = e {
                Some(w)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(
        windows
            .iter()
            .map(|w| (w.limit.as_str(), w.used_pct))
            .collect::<Vec<_>>(),
        [
            ("Current session", Some(9)),
            ("Current week (all models)", Some(36))
        ]
    );
    assert!(
        windows
            .iter()
            .all(|w| w.state == LimitStatus::Fine && w.resets_at.is_some())
    );
}
