//! Deleting a branch the default branch has all of.
//!
//! Must not: force, or delete one whose work may be nowhere else.

use std::path::Path;

use super::{NotDone, held};
use crate::branch_list::LocalRef;
use crate::branches::refs;
use crate::run::run_git;
use crate::worktrees::{Base, base, drop_branch};

/// What is known of a branch that may be deleted.
#[derive(Clone, Copy, Debug)]
pub struct DeleteFacts<'a> {
    pub branch: &'a LocalRef,
    /// None: no default branch is known.
    pub base: Option<&'a Base>,
    /// Being rebased or bisected; none: nobody can tell.
    pub held: Option<bool>,
    /// Its commits the default branch lacks, here and on origin; none: git gave no answer.
    pub ahead: Option<u32>,
}

/// Why a branch stays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoDelete {
    Default,
    /// Checked out in a worktree, whether its folder is there or not.
    Worktree,
    Held,
    /// `LocalRef::linked`: git would take the other one's commits along, or leave the name to nothing.
    Linked,
    Ahead(u32),
    Unknown,
}

/// Whether it may go.
pub fn may_delete(f: &DeleteFacts) -> Result<(), NoDelete> {
    if f.base.is_some_and(|base| base.name == f.branch.name) {
        return Err(NoDelete::Default);
    }
    if f.branch.worktree.is_some() {
        return Err(NoDelete::Worktree);
    }
    if f.branch.linked {
        return Err(NoDelete::Linked);
    }
    match (f.held, f.base, f.ahead) {
        (Some(true), ..) => Err(NoDelete::Held),
        (Some(false), Some(_), Some(0)) => Ok(()),
        (Some(false), Some(_), Some(n)) => Err(NoDelete::Ahead(n)),
        _ => Err(NoDelete::Unknown),
    }
}

/// How many commits up to `commit` no ref of `base` has.
pub fn ahead(git: &Path, root: &Path, commit: &str, base: &Base) -> Option<u32> {
    let refs = base.refs.iter().map(String::as_str);
    let args: Vec<&str> = ["rev-list", "--count", commit, "--not"]
        .into_iter()
        .chain(refs)
        .collect();
    run_git(git, root, &args)?.trim().parse().ok()
}

/// Deletes branch `name` with its settings, if it may go and is still at `commit`.
pub fn delete(git: &Path, root: &Path, name: &str, commit: &str) -> Result<(), NotDone> {
    let (local, _) = refs(git, root).ok_or_else(NotDone::silent)?;
    let branch = local.iter().find(|b| b.name == name);
    let branch = branch
        .filter(|b| b.commit == commit)
        .ok_or(NotDone::Moved)?;
    let base = base(git, root);
    let facts = DeleteFacts {
        branch,
        base: base.as_ref(),
        ahead: base.as_ref().and_then(|b| ahead(git, root, commit, b)),
        held: held(git, root).map(|held| held.contains(name)),
    };
    may_delete(&facts).map_err(NotDone::Delete)?;
    // git looks at the commit once more in the same step.
    match drop_branch(git, root, name, commit) {
        true => Ok(()),
        false => Err(NotDone::Moved),
    }
}

#[cfg(test)]
#[path = "delete_tests.rs"]
mod tests;
