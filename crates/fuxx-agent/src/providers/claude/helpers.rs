//! The processes Claude Code runs for itself in a shell (M11bl): told from a turn's own commands, so they don't keep a
//! quiet tab awake. Must not: read the process list, or know of tabs.

/// How every line of the git monitor's group ends: git's own, and the shells' that run it.
const GIT_MONITOR: &str = " fsmonitor--daemon run";

/// The name of the helper `group` is (a shell and all under it, their command lines), when it is nothing else: the git
/// monitor Claude Code starts in a repo (2.1.358: a shell in a group of its own, git, and a shell that ends both when
/// Claude goes away).
pub(super) fn own_helper(group: &[&str]) -> Option<&'static str> {
    let git = |line: &&str| {
        let program = line.split_whitespace().next().unwrap_or_default();
        program.rsplit('/').next() == Some("git")
    };
    (group.iter().all(|line| line.ends_with(GIT_MONITOR)) && group.iter().any(git))
        .then_some("Git file monitor")
}

#[cfg(test)]
#[path = "helpers_tests.rs"]
mod tests;
