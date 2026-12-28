use crate::providers::claude::CLAUDE;
use crate::providers::protocol::{Protocol, tab_provider};
use crate::providers::{Provider, WorktreeLock, by_name};

fn lock(pid: u32, moved: bool) -> Option<WorktreeLock> {
    Some(WorktreeLock { pid, moved })
}

/// Claude Code 2.1.358's own words (2026-12-28).
#[test]
fn a_session_and_a_subagent_name_their_process() {
    let session = "claude session worktrees-tab-design (pid 13576 start Mon Dec 28 09:37:21 2026)";
    assert_eq!(CLAUDE.worktree_lock(session), lock(13576, true));
    // A subagent's: the conversation itself stays where it is.
    assert_eq!(
        CLAUDE.worktree_lock("claude agent a1 (pid 7)"),
        lock(7, false)
    );
}

#[test]
fn anything_else_is_not_claude_s() {
    for reason in [
        "",
        "on a USB disk",
        "(pid 7)",
        "claude session x",
        "claude session x (pid )",
        "claude session x (pid 0)",
        "claude session x (pid 7",
        "my claude session x (pid 7)",
    ] {
        assert_eq!(CLAUDE.worktree_lock(reason), None, "{reason:?}");
    }
}

#[test]
fn the_native_path_asks_its_twin() {
    let native = |agent| by_name(&tab_provider(agent, Protocol::Acp)).unwrap();
    let reason = "claude session x (pid 7)";
    assert_eq!(native("claude").worktree_lock(reason), lock(7, true));
    assert_eq!(native("gemini").worktree_lock(reason), None);
}
