//! A command's words over ACP (your report, 2026-12-11: the status line read a subagent's raw shell line): the call's
//! own description when its input has one, else the short readable form fuxx gives any command — the words the rows,
//! the status line and the column tips already take from the activity (`Activity::title`, `running_title`).

use super::{INIT_NEW, decode, start, translator, update};
use crate::agent_activity::{Activity, fallback};
use crate::providers::{Event, ToolDetail};
use serde_json::json;

const SUBAGENT: &str =
    include_str!("../../../../../fuxx-acp/tests/fixtures/acp-claude-subagent.jsonl");

/// The initialize answer (the recording opens the session itself).
const INIT1: &str =
    "{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"protocolVersion\":1,\"agentCapabilities\":{}}}";

/// The first activity the tab is given for call `id`.
fn first_activity(events: &[Event], id: &str) -> Activity {
    events
        .iter()
        .find_map(|e| match e {
            Event::Activity { id: of, activity } if of == id => Some(activity.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no activity for {id}: {events:?}"))
}

#[test]
fn a_command_reads_as_its_description() {
    let mut t = translator("claude+acp", &start(None));
    decode(&mut t, INIT1);
    let (events, _) = decode(&mut t, SUBAGENT);
    let a = first_activity(&events, "toolu_01ACHoXpeWopa8A5DKAZ2GGC");
    assert_eq!(a.said.as_deref(), Some("Print hi"));
    assert_eq!(a.running_title(), "Print hi");
    assert_eq!(a.title(), "Print hi");
}

#[test]
fn a_command_without_one_reads_as_fuxxs_short_form() {
    let mut t = translator("claude+acp", &start(None));
    decode(&mut t, INIT_NEW);
    let command = "G=~/.gemini/antigravity; f=$G/conversations/x.pb; ls -la \"$f\" | head -5";
    let (events, _) = decode(
        &mut t,
        &update(
            json!({"sessionUpdate": "tool_call", "toolCallId": "c1", "title": command,
            "kind": "execute", "status": "pending", "rawInput": {"command": command}}),
        ),
    );
    let a = first_activity(&events, "c1");
    let words = fallback(
        "execute",
        command,
        Some(&ToolDetail::Command(command.into())),
        None,
        None,
    );
    assert_eq!(a.said, None);
    assert_eq!(a.running_title(), words.running_title());
    assert_ne!(a.running_title(), command, "not the raw line");
}

#[test]
fn a_command_still_being_written_says_so() {
    let mut t = translator("claude+acp", &start(None));
    decode(&mut t, INIT_NEW);
    let (events, _) = decode(
        &mut t,
        &update(
            json!({"sessionUpdate": "tool_call", "toolCallId": "c2", "title": "Terminal",
            "kind": "execute", "status": "pending", "rawInput": {}}),
        ),
    );
    assert_eq!(
        first_activity(&events, "c2").title(),
        "Writing the command…"
    );
}

/// M11bj Task 4: one command reading for every agent — an ACP `execute` call (and Codex's commands, which arrive the
/// same way) reads what its command reads, changes and checks exactly as Claude's Bash does.
#[test]
fn an_execute_call_reads_like_claudes_bash() {
    use crate::agent_activity::command_activity;
    let mut t = translator("claude+acp", &start(None));
    decode(&mut t, INIT_NEW);
    let command = "cargo test -p fuxx-agent && cat src/main.rs";
    let (events, _) = decode(
        &mut t,
        &update(
            json!({"sessionUpdate": "tool_call", "toolCallId": "c3", "title": command,
            "kind": "execute", "status": "pending",
            "rawInput": {"command": command, "description": "Test the crate"}}),
        ),
    );
    let a = first_activity(&events, "c3");
    let (want, _) = command_activity(command, Some("Test the crate".into()));
    assert_eq!(
        (&a.kind, &a.said, &a.derived, &a.touches, &a.check),
        (
            &want.kind,
            &want.said,
            &want.derived,
            &want.touches,
            &want.check
        )
    );
    assert!(a.check.is_some(), "the check it runs is known: {a:?}");
    assert!(!a.touches.is_empty(), "and the file it reads");
}

/// opencode says a command's folder beside it: where it worked, though the command names none (the Worktrees tab).
#[test]
fn a_command_s_folder_is_kept() {
    let mut t = translator("claude+acp", &start(None));
    decode(&mut t, INIT_NEW);
    let (events, _) = decode(
        &mut t,
        &update(
            json!({"sessionUpdate": "tool_call", "toolCallId": "c1", "title": "bash", "kind": "execute",
            "status": "in_progress", "rawInput": {"command": "cargo test", "cwd": "/r/b"}}),
        ),
    );
    assert_eq!(
        first_activity(&events, "c1").ran_in.as_deref(),
        Some("/r/b")
    );
}
