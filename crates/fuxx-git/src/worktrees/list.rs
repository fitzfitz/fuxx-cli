//! `git worktree list` read whole: the main folder, the linked worktrees, their commits and locks.
//!
//! Must not: decide anything about a worktree (`judge`).

use std::path::{Path, PathBuf};

use crate::run::run_git;

/// One working folder of a repository.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub path: PathBuf,
    /// Its commit, whole (all zeros: none yet).
    pub head: String,
    /// None when detached.
    pub branch: Option<String>,
    /// The repository's own folder, not a linked one.
    pub main: bool,
    /// Locked, with the reason git keeps ("": none was given).
    pub lock: Option<String>,
}

impl Listed {
    /// Whether it has a commit at all (a branch just made with `--orphan` has none).
    pub(super) fn has_commit(&self) -> bool {
        self.head.bytes().any(|b| b != b'0')
    }
}

/// `git worktree list --porcelain`'s text. The first is the main folder; a bare repository has none.
/// One whose folder is gone (`prunable`) is left out.
pub fn parse_list(porcelain: &str) -> Vec<Listed> {
    let mut all = Vec::new();
    for (i, block) in porcelain.split("\n\n").enumerate() {
        let mut at = Listed {
            path: PathBuf::new(),
            head: String::new(),
            branch: None,
            main: i == 0,
            lock: None,
        };
        let mut left_out = false;
        for line in block.lines() {
            let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
            match word {
                "worktree" => at.path = PathBuf::from(rest),
                "HEAD" => at.head = rest.to_string(),
                "branch" => {
                    let name = rest.strip_prefix("refs/heads/").unwrap_or(rest);
                    at.branch = Some(name.to_string());
                }
                "locked" => at.lock = Some(rest.to_string()),
                "bare" | "prunable" => left_out = true,
                _ => {}
            }
        }
        if !left_out && !at.path.as_os_str().is_empty() {
            all.push(at);
        }
    }
    all
}

/// The working folders of `dir`'s repository, the main one first; none when git fails.
pub fn list(git: &Path, dir: &Path) -> Option<Vec<Listed>> {
    run_git(git, dir, &["worktree", "list", "--porcelain"]).map(|text| parse_list(&text))
}

#[cfg(test)]
#[path = "list_tests.rs"]
mod tests;
