//! The reason Claude Code gives when it locks a git worktree it works in (M11bm): `claude session <name> (pid 13576
//! start Mon Dec 28 09:37:21 2026)`, and `claude agent <id> (pid …)` for one a subagent works in (2.1.358). Must not: look
//! the process up, or know of tabs.

use crate::providers::WorktreeLock;

pub(super) fn read(reason: &str) -> Option<WorktreeLock> {
    let (rest, moved) = match reason.strip_prefix("claude session ") {
        Some(rest) => (rest, true),
        None => (reason.strip_prefix("claude agent ")?, false),
    };
    let (_, held) = rest.rsplit_once("(pid ")?;
    let pid = held.strip_suffix(')')?.split(' ').next()?;
    let pid = pid.parse().ok().filter(|&pid| pid > 0)?;
    Some(WorktreeLock { pid, moved })
}

#[cfg(test)]
#[path = "worktree_lock_tests.rs"]
mod tests;
