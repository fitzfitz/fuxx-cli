//! A repository's linked worktrees (M11be): the ones an agent made beside or inside a project,
//! and whether one has changes. fuxx makes none itself.

use std::path::{Path, PathBuf};

/// A linked worktree: its folder and its branch (none when detached).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Worktree {
    pub path: PathBuf,
    pub branch: Option<String>,
}

/// The linked worktrees in `git worktree list --porcelain`'s text: the first (the main one) left
/// out, and any whose folder is gone (`prunable`).
pub fn parse_worktrees(porcelain: &str) -> Vec<Worktree> {
    let mut all = Vec::new();
    for block in porcelain.split("\n\n") {
        let mut path = None;
        let mut branch = None;
        let mut gone = false;
        for line in block.lines() {
            if let Some(p) = line.strip_prefix("worktree ") {
                path = Some(PathBuf::from(p));
            } else if let Some(b) = line.strip_prefix("branch ") {
                branch = Some(b.strip_prefix("refs/heads/").unwrap_or(b).to_string());
            } else if line.starts_with("prunable") {
                gone = true;
            }
        }
        if let Some(path) = path {
            all.push((Worktree { path, branch }, gone));
        }
    }
    all.into_iter()
        .skip(1)
        .filter(|(_, gone)| !gone)
        .map(|(w, _)| w)
        .collect()
}

/// The main worktree of `dir`'s repository (from inside a linked worktree too: an agent's
/// worktree belongs to its project); none outside a repository or when git fails.
pub fn main_worktree(git: &Path, dir: &Path) -> Option<PathBuf> {
    let listed = crate::run::run_git(git, dir, &["worktree", "list", "--porcelain"])?;
    let first = listed.lines().next()?.strip_prefix("worktree ")?;
    Some(PathBuf::from(first))
}

/// `dir`'s repository's linked worktrees; none when git fails.
pub fn worktrees(git: &Path, dir: &Path) -> Option<Vec<Worktree>> {
    crate::run::run_git(git, dir, &["worktree", "list", "--porcelain"]).map(|t| parse_worktrees(&t))
}

/// Whether the worktree at `dir` has changes (`git status --porcelain` says anything); none when
/// git fails.
pub fn has_changes(git: &Path, dir: &Path) -> Option<bool> {
    crate::run::run_git(git, dir, &["status", "--porcelain"]).map(|t| !t.trim().is_empty())
}

#[cfg(test)]
#[path = "worktrees_tests.rs"]
mod tests;
