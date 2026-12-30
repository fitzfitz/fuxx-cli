//! A new branch, and on it at once.
//!
//! Must not: let it track anything, or leave it behind when git refuses the switch.

use std::path::Path;

use super::NotDone;
use crate::branch_name::bad_branch;
use crate::branches::names;
use crate::run::{SWITCH_CAP, run_git, run_git_checked};

/// Makes branch `name` at `from` (a whole ref, or HEAD) and switches `root` to it. git makes it only once the files are
/// switched, so a refusal leaves none.
pub fn create(git: &Path, root: &Path, name: &str, from: &str) -> Result<(), NotDone> {
    let there = names(git, root).ok_or_else(NotDone::silent)?;
    if let Some(bad) = bad_branch(git, root, name, &there) {
        return Err(NotDone::Name(bad));
    }
    // Its commit, so that a tag called the same is never meant.
    let start = format!("{from}^{{commit}}");
    let commit = run_git(git, root, &["rev-parse", "-q", "--verify", &start]);
    let commit = commit.ok_or_else(|| NotDone::Git(format!("{from} is there no more")))?;
    let args = ["switch", "--no-track", "-c", name, commit.trim()];
    let Err(words) = run_git_checked(git, root, &args, SWITCH_CAP, &[]) else {
        return Ok(());
    };
    // A `post-checkout` hook that fails is git's failure too, with the branch made and switched to.
    let on = run_git(git, root, &["symbolic-ref", "-q", "HEAD"]);
    match on.is_some_and(|on| on.trim() == format!("refs/heads/{name}")) {
        true => Ok(()),
        false => Err(NotDone::Git(words)),
    }
}

#[cfg(test)]
#[path = "create_tests.rs"]
mod tests;
