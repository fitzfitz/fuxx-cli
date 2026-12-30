//! Renaming a branch that isn't on origin.
//!
//! Must not: rename one that is there under its old name, or force a name that is taken.

use std::collections::HashSet;
use std::path::Path;

use super::{NotDone, held};
use crate::branch_list::{LocalRef, RemoteRef, Track};
use crate::branch_name::{BadName, bad_branch, same};
use crate::branches::refs;
use crate::run::{SWITCH_CAP, run_git_checked};
use crate::worktrees::{Base, base};

/// Why a branch keeps its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoRename {
    Default,
    /// With another name here git refuses the next push, and the old one stays there.
    OnOrigin,
    /// Being rebased or bisected, or nobody can tell.
    Held,
    /// `LocalRef::linked`: the other name would lead nowhere.
    Linked,
}

/// Whether branch `b` may be renamed. `held`: `held()`'s answer.
pub fn may_rename(
    b: &LocalRef,
    base: Option<&Base>,
    origin: &[RemoteRef],
    held: Option<&HashSet<String>>,
) -> Result<(), NoRename> {
    if base.is_some_and(|base| base.name == b.name) {
        return Err(NoRename::Default);
    }
    if b.linked {
        return Err(NoRename::Linked);
    }
    // An upstream that is a branch of this repository is named in full; one of another name is where it was cut from.
    let own = format!("/{}", b.name);
    let tracks =
        |up: &String| !up.starts_with("refs/") && up.ends_with(&own) && b.track != Track::Gone;
    if b.upstream.as_ref().is_some_and(tracks) || origin.iter().any(|o| o.name == b.name) {
        return Err(NoRename::OnOrigin);
    }
    if held.is_none_or(|held| held.contains(&b.name)) {
        return Err(NoRename::Held);
    }
    Ok(())
}

/// Renames branch `old` of the repository at `root`; a worktree on it follows, its folder keeping its name.
pub fn rename(git: &Path, root: &Path, old: &str, new: &str) -> Result<(), NotDone> {
    let (local, origin) = refs(git, root).ok_or_else(NotDone::silent)?;
    let b = local.iter().find(|b| b.name == old).ok_or(NotDone::Moved)?;
    // Its own name is in nobody's way (`feat` may become `feat/x`), but `Feat` is still the same file.
    if same(old, new) {
        return Err(NotDone::Name(BadName::Branch));
    }
    let others: Vec<String> = local
        .iter()
        .filter(|l| l.name != old)
        .map(|l| l.name.clone())
        .collect();
    if let Some(bad) = bad_branch(git, root, new, &others) {
        return Err(NotDone::Name(bad));
    }
    let held = held(git, root);
    may_rename(b, base(git, root).as_ref(), &origin, held.as_ref()).map_err(NotDone::Rename)?;
    let run = |args: &[&str]| run_git_checked(git, root, args, SWITCH_CAP, &[]);
    run(&["branch", "-m", old, new]).map_err(NotDone::Git)?;
    // Its upstream is gone from origin and has the old name: git would refuse to push the new one there.
    if b.track == Track::Gone {
        let _ = run(&["branch", "--unset-upstream", new]);
    }
    Ok(())
}

#[cfg(test)]
#[path = "rename_tests.rs"]
mod tests;
