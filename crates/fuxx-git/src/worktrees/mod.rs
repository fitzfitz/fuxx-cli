//! A repository's worktrees: listed with their locks (`list`), what each holds that nothing else does
//! (`read`), whether one may go (`judge`) and the only code that deletes one (`remove`), M11bm; the only code that makes one
//! (`make`), with the files `.worktreeinclude` lists (`include`), M11bn, and where it may stand (`spot`); the project a folder's
//! worktree belongs to (`home`); and the shorter list Storage shows (M11be). Blocking where git runs; `parse_list` and `judge` are pure.
//!
//! Must not: force git (it never loses work that way), delete a folder itself, or know who works in a
//! worktree (the caller says: `Facts::used`, `Lock`).

mod home;
mod include;
mod judge;
mod list;
mod make;
mod read;
mod remove;
mod spot;

use std::path::{Path, PathBuf};

pub use crate::branch_name::BadName;
pub use home::{Home, home_of};
pub use include::included;
pub use judge::{Block, Branch, Facts, Lock, Verdict, inside, judge};
pub use list::{Listed, Listing, list, parse_list};
pub use make::{FOLDER, Made, NotMade, Offer, On, Start, make, make_on, offer};
pub use read::{Base, Holds, Line, base, read};
pub(crate) use remove::drop_branch;
pub use remove::{Refused, remove};
pub use spot::spot;

/// A linked worktree: its folder and its branch (none when detached).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Worktree {
    pub path: PathBuf,
    pub branch: Option<String>,
}

/// The linked worktrees in `git worktree list --porcelain`'s text: the first (the main one) left
/// out, and any whose folder is gone (`prunable`).
pub fn parse_worktrees(porcelain: &str) -> Vec<Worktree> {
    parse_list(porcelain)
        .worktrees
        .into_iter()
        .filter(|l| !l.main)
        .map(|l| Worktree {
            path: l.path,
            branch: l.branch,
        })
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
pub(crate) mod repo_tests;

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
