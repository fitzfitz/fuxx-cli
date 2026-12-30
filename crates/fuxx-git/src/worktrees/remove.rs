//! The only code that deletes a worktree. It reads everything again first, then lets git do it: git
//! itself refuses changed, untracked and locked ones; ignored files go with the folder. `take_back` is `make`'s way out of
//! an attempt that failed.
//!
//! Must not: force git, delete a folder itself, or delete a branch that isn't where it was judged.

use std::path::Path;
use std::time::Duration;

use super::spot::{placed, vacant};
use super::{Block, Branch, Facts, Listed, Lock, Verdict, base, inside, judge, list, read};
use crate::branch_list::LocalRef;
use crate::branches::refs;
use crate::run::{SWITCH_CAP, run_git, run_git_checked, run_git_checked_all};
use crate::sync::refusal;
use crate::track::delete_ref;

/// How long git may take to delete a folder (many gigabytes of build output): only for a git that has
/// truly hung, never for a big one, which would be left half deleted.
const REMOVE_CAP: Duration = Duration::from_secs(15 * 60);

/// git checks once more itself before it removes one: for new files too, whatever its settings say.
const ALL: &str = "status.showUntrackedFiles=all";

/// Why nothing was deleted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    Blocked(Block),
    /// It isn't what was asked about any more (another commit or branch, or gone): ask again.
    Changed,
    /// git's own words.
    Git(String),
    /// git gave up half way, in its own words: it is a worktree no more, and what is left of its folder stays.
    Partly(String),
}

/// Deletes the worktree `asked` of the repository at `home` (`Listing::home`), if it may go as it is now, and its branch if
/// the default branch has all of it. `live`: whether a tab works there and whose its lock is, asked
/// again just before. `said`: what the question said of the branch; one said to stay never goes. What became of the
/// branch; one that moved meanwhile is `Kept`.
pub fn remove(
    git: &Path,
    home: &Path,
    asked: &Listed,
    said: Branch,
    live: &dyn Fn(&Listed) -> (bool, Lock),
) -> Result<Branch, Refused> {
    let listing = list(git, home).ok_or(Refused::Blocked(Block::Unread))?;
    let listed = &listing.worktrees;
    let at = listed
        .iter()
        .find(|l| l.path == asked.path)
        .ok_or(Refused::Changed)?;
    let base = base(git, home);
    let holds = read(git, at, base.as_ref());
    let (used, lock) = live(at);
    let left_behind = lock == Lock::Gone;
    let shared = listed
        .iter()
        .any(|l| l.path != at.path && l.branch.is_some() && l.branch == at.branch);
    // As the disk has them: a link in one path must not hide that it lies in the other.
    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let mut on_disk = listed.clone();
    on_disk.iter_mut().for_each(|l| l.path = real(&l.path));
    let within = inside(&real(&at.path), &real(home), &on_disk);
    let verdict = judge(&Facts {
        at,
        holds: holds.as_ref(),
        base: base.as_ref(),
        used,
        lock,
        shared,
        inside: within,
    });
    let branch = match verdict {
        Verdict::Blocked(block) => return Err(Refused::Blocked(block)),
        Verdict::Goes { branch, .. } => branch,
    };
    let moved = (&at.head, &at.branch) != (&asked.head, &asked.branch);
    if moved || (branch == Branch::Goes && said != Branch::Goes) {
        return Err(Refused::Changed);
    }
    match hidden(git, &at.path) {
        Some(0) => {}
        Some(n) => return Err(Refused::Blocked(Block::Hidden(n))),
        None => return Err(Refused::Blocked(Block::Unread)),
    }
    let path = at.path.to_string_lossy();
    let run = |args: &[&str], cap| {
        run_git_checked_all(git, home, args, cap, &[]).map_err(|e| refusal(&e))
    };
    if left_behind && at.lock.is_some() {
        run(&["worktree", "unlock", &path], SWITCH_CAP).map_err(Refused::Git)?;
    }
    if let Err(words) = run(&["-c", ALL, "worktree", "remove", &path], REMOVE_CAP) {
        let left = list(git, home);
        if left.is_none_or(|l| l.worktrees.iter().any(|l| l.path == at.path)) {
            return Err(Refused::Git(words));
        }
        if at.path.exists() {
            return Err(Refused::Partly(words));
        }
    }
    Ok(match (branch, &at.branch) {
        (Branch::Goes, Some(name)) if !drop_branch(git, home, name, &at.head) => Branch::Kept,
        _ => branch,
    })
}

/// How many files in `dir` git was told to overlook (`--skip-worktree`, `--assume-unchanged`): `git status` says nothing
/// of them. One that isn't there (a sparse checkout's) hides nothing. None: git didn't answer.
fn hidden(git: &Path, dir: &Path) -> Option<usize> {
    let files = run_git(git, dir, &["ls-files", "-v", "-z"])?;
    let overlooked = files.split('\0').filter_map(|line| {
        let (tag, path) = line.split_once(' ')?;
        let told = tag == "S" || tag.starts_with(|c: char| c.is_ascii_lowercase());
        told.then_some(path)
    });
    let there = |path: &&str| std::fs::symlink_metadata(dir.join(path)).is_ok();
    Some(overlooked.filter(there).count())
}

/// What `take_back` couldn't.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Rest {
    Nothing,
    /// The branch alone.
    Branch,
    /// Something is in the folder.
    Folder,
}

/// Takes back what `make_on` just made: the worktree at `path`, if it came to one on branch `on` (else it is someone
/// else's), and that branch, while it is still at `made`: the commit this attempt made it at. None: the branch was there
/// before, or goes another way, and stays. git keeps a folder with work in it (a hook's), and then the branch too.
pub(super) fn take_back(
    git: &Path,
    home: &Path,
    path: &Path,
    on: &str,
    made: Option<&str>,
) -> Rest {
    let run = |args: &[&str], cap| run_git_checked(git, home, args, cap, &[]).is_ok();
    let Some(listing) = list(git, home) else {
        return Rest::Folder;
    };
    let ours = |l: &&Listed| l.branch.as_deref() == Some(on);
    if let Some(at) = placed(&listing, path).filter(ours) {
        let shown = at.path.to_string_lossy();
        // git's own lock while it fills one; the git that did has ended.
        if at.lock.as_deref() == Some("initializing") {
            run(&["worktree", "unlock", &shown], SWITCH_CAP);
        }
        run(&["-c", ALL, "worktree", "remove", &shown], REMOVE_CAP);
        if list(git, home).is_none_or(|l| placed(&l, path).is_some()) {
            return Rest::Folder;
        }
    }
    let gone = made.is_none_or(|commit| delete_ref(git, home, on, commit));
    match (vacant(path), gone) {
        (false, _) => Rest::Folder,
        (true, false) => Rest::Branch,
        (true, true) => Rest::Nothing,
    }
}

/// Deletes branch `name` with its settings, if it still points at `head` and is no other's name, nor has one
/// (`LocalRef::linked`). Whether it went.
pub(crate) fn drop_branch(git: &Path, home: &Path, name: &str, head: &str) -> bool {
    let local = refs(git, home).map(|(local, _)| local);
    let alone = |b: &LocalRef| b.name == name && !b.linked;
    if !local.is_some_and(|all| all.iter().any(alone)) || !delete_ref(git, home, name, head) {
        return false;
    }
    // No settings of its own is git's error too: nothing to do.
    let section = format!("branch.{name}");
    let args = ["config", "--remove-section", &section];
    let _ = run_git_checked(git, home, &args, SWITCH_CAP, &[]);
    true
}

#[cfg(test)]
#[path = "remove_tests.rs"]
mod tests;
