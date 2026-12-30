//! Where a new worktree may stand: whether a folder is free, and the free one nearest to a branch's name.
//!
//! Must not: make a folder, or run git but to list the worktrees.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::make::FOLDER;
use super::{Listed, Listing, list};
use crate::branch_name::BadName;
use crate::run::run_git;

/// `.fuxx/worktrees/<branch>` in the main folder of the repository at `home`, or the next free one: the number goes on
/// the first part that is in the way (`feat-2/x` beside a worktree at `feat`). None: git didn't answer, or there is no
/// main folder.
pub fn spot(git: &Path, home: &Path, branch: &str) -> Option<PathBuf> {
    let main = main_of(&list(git, home)?)?.path.clone();
    // Those whose folder is gone too: git keeps their place.
    let all = run_git(git, &main, &["worktree", "list", "--porcelain"])?;
    let paths = all.lines().filter_map(|l| l.strip_prefix("worktree "));
    let taken: Vec<PathBuf> = paths.map(|p| real(Path::new(p))).collect();
    let mut at = main.join(FOLDER);
    let mut parts = branch.split('/').peekable();
    while let Some(part) = parts.next() {
        let last = parts.peek().is_none();
        let free = |path: &PathBuf| {
            let room = vacant(path) || (!last && path.is_dir());
            room && !taken.contains(&real(path))
        };
        let numbered = (2..).map(|n| at.join(format!("{part}-{n}")));
        at = std::iter::once(at.join(part)).chain(numbered).find(free)?;
    }
    Some(at)
}

pub(super) fn main_of(listing: &Listing) -> Option<&Listed> {
    listing.worktrees.iter().find(|l| l.main)
}

/// The worktree listed at `path`.
pub(super) fn placed<'a>(listing: &'a Listing, path: &Path) -> Option<&'a Listed> {
    let path = real(path);
    listing.worktrees.iter().find(|l| real(&l.path) == path)
}

/// `path` as the disk has it, its last parts as they are where they don't exist yet.
fn real(path: &Path) -> PathBuf {
    match (fs::canonicalize(path), path.parent(), path.file_name()) {
        (Ok(real), ..) => real,
        (Err(_), Some(above), Some(name)) => real(above).join(name),
        _ => path.to_path_buf(),
    }
}

/// Nothing there, or an empty folder: git takes both.
pub(super) fn vacant(path: &Path) -> bool {
    match fs::symlink_metadata(path) {
        Ok(m) => m.is_dir() && fs::read_dir(path).is_ok_and(|mut d| d.next().is_none()),
        Err(e) => e.kind() == io::ErrorKind::NotFound,
    }
}

/// Why no worktree can stand at `path`, beside these; none: it can.
pub(super) fn bad_place(main: &Path, path: &Path, listed: &[Listed]) -> Option<BadName> {
    let path = real(path);
    let mut linked = listed.iter().filter(|l| !l.main);
    let around = linked.find(|l| {
        let at = real(&l.path);
        path != at && path.starts_with(at)
    });
    if let Some(l) = around {
        let shown = l.path.strip_prefix(main.join(FOLDER)).unwrap_or(&l.path);
        return Some(BadName::Inside(shown.display().to_string()));
    }
    (!vacant(&path)).then_some(BadName::Folder)
}

#[cfg(test)]
#[path = "spot_tests.rs"]
mod tests;
