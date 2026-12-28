//! The only code that deletes a worktree. It reads everything again first, then lets git do it: git
//! itself refuses changed, untracked and locked ones; ignored files go with the folder.
//!
//! Must not: force git, delete a folder itself, or delete a branch that isn't where it was judged.

use std::path::Path;
use std::time::Duration;

use super::{Block, Branch, Facts, Listed, Lock, Verdict, base, judge, list, read};
use crate::run::{SWITCH_CAP, run_git_checked, run_git_checked_all};
use crate::sync::refusal;

/// How long git may take to delete a folder (many gigabytes of build output): only for a git that has
/// truly hung, never for a big one, which would be left half deleted.
const REMOVE_CAP: Duration = Duration::from_secs(15 * 60);

/// Why nothing was deleted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    Blocked(Block),
    /// It isn't what was asked about any more (another commit or branch, or gone): ask again.
    Changed,
    /// git's own words.
    Git(String),
}

/// Deletes the worktree `asked` of `project`'s repository, if it may go as it is now, and its branch if
/// the default branch has all of it. `live`: whether a tab works there and whose its lock is, asked
/// again just before. What became of the branch; one that moved meanwhile is `Kept`.
pub fn remove(
    git: &Path,
    project: &Path,
    asked: &Listed,
    live: &dyn Fn(&Listed) -> (bool, Lock),
) -> Result<Branch, Refused> {
    let listed = list(git, project).ok_or(Refused::Blocked(Block::Unread))?;
    let at = listed
        .iter()
        .find(|l| l.path == asked.path)
        .ok_or(Refused::Changed)?;
    let base = base(git, project);
    let holds = read(git, at, base.as_ref());
    let (used, lock) = live(at);
    let left_behind = lock == Lock::Gone;
    let shared = listed
        .iter()
        .any(|l| l.path != at.path && l.branch.is_some() && l.branch == at.branch);
    let verdict = judge(&Facts {
        at,
        holds: holds.as_ref(),
        base: base.as_ref(),
        used,
        lock,
        shared,
    });
    let branch = match verdict {
        Verdict::Blocked(block) => return Err(Refused::Blocked(block)),
        Verdict::Goes { branch, .. } => branch,
    };
    if (&at.head, &at.branch) != (&asked.head, &asked.branch) {
        return Err(Refused::Changed);
    }
    let path = at.path.to_string_lossy();
    let run = |args: &[&str], cap| {
        run_git_checked_all(git, project, args, cap, &[]).map_err(|e| Refused::Git(refusal(&e)))
    };
    if left_behind && at.lock.is_some() {
        run(&["worktree", "unlock", &path], SWITCH_CAP)?;
    }
    run(&["worktree", "remove", &path], REMOVE_CAP)?;
    Ok(match (branch, &at.branch) {
        (Branch::Goes, Some(name)) if !drop_branch(git, project, name, &at.head) => Branch::Kept,
        _ => branch,
    })
}

/// Deletes branch `name` with its settings, if it still points at `head`. Whether it went.
fn drop_branch(git: &Path, project: &Path, name: &str, head: &str) -> bool {
    let full = format!("refs/heads/{name}");
    let run = |args: &[&str]| run_git_checked(git, project, args, SWITCH_CAP, &[]);
    if run(&["update-ref", "-d", &full, head]).is_err() {
        return false;
    }
    // No settings of its own is git's error too: nothing to do.
    let _ = run(&["config", "--remove-section", &format!("branch.{name}")]);
    true
}

#[cfg(test)]
#[path = "remove_tests.rs"]
mod tests;
