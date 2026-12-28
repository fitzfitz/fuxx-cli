//! The only code that deletes a worktree. It reads everything again first, then lets git do it: git
//! itself refuses changed, untracked and locked ones; ignored files go with the folder.
//!
//! Must not: force git, delete a folder itself, or delete a branch that isn't where it was judged.

use std::path::Path;
use std::time::Duration;

use super::{Block, Branch, Facts, Listed, Lock, Verdict, base, inside, judge, list, read};
use crate::run::{SWITCH_CAP, run_git, run_git_checked, run_git_checked_all};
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
    // git checks once more itself: for new files too, whatever its settings say.
    let all = "status.showUntrackedFiles=all";
    if let Err(words) = run(&["-c", all, "worktree", "remove", &path], REMOVE_CAP) {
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

/// Deletes branch `name` with its settings, if it still points at `head`. Whether it went.
fn drop_branch(git: &Path, home: &Path, name: &str, head: &str) -> bool {
    let full = format!("refs/heads/{name}");
    let run = |args: &[&str]| run_git_checked(git, home, args, SWITCH_CAP, &[]);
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
