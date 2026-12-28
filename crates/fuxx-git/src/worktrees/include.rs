//! `.worktreeinclude`: the files git ignores (such as `.env`) that a new worktree gets a copy of. Claude Code reads the
//! same file, and this reads it the same way: `.gitignore` lines, for ignored files only, and no reaching into a wholly
//! ignored folder (`node_modules`) that they don't name.
//!
//! Must not: write anywhere but in the new worktree, or over anything there.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::run::{SWITCH_CAP, run_git_checked};
use crate::status::ignored;

/// The list's name, in the project's main folder.
const FILE: &str = ".worktreeinclude";

/// Files of `main` that its `.worktreeinclude` lists and git ignores, relative and sorted. Empty: no such file.
/// None: git gave no answer.
pub fn included(git: &Path, main: &Path) -> Option<Vec<PathBuf>> {
    let list = main.join(FILE);
    if !list.is_file() {
        return Some(Vec::new());
    }
    let listed = listed(git, main, false)?;
    let above = listed.iter().flat_map(|f| folders_above(f));
    let mut asked: Vec<PathBuf> = above.map(Path::to_path_buf).collect();
    asked.sort();
    asked.dedup();
    asked.extend(listed.iter().cloned());
    let ignored = ignored(git, main, &asked)?;
    let mut files: Vec<PathBuf> = listed.into_iter().filter(|f| ignored.contains(f)).collect();
    if files.iter().any(|f| whole(f, &ignored).is_some()) {
        let lines = fs::read(&list).ok()?;
        let lines = String::from_utf8_lossy(&lines);
        // A file missing here is in a folder that a line matches itself.
        let by_name: HashSet<PathBuf> = self::listed(git, main, true)?.into_iter().collect();
        files.retain(|f| {
            whole(f, &ignored).is_none_or(|dir| !by_name.contains(f) || reaches(&lines, dir))
        });
    }
    files.sort();
    Some(files)
}

/// What the list matches of the files git doesn't track, ignored or not; `folders`: a folder a line matches itself
/// stands for what is in it. Another repository or worktree inside is only ever a folder, so left out.
fn listed(git: &Path, main: &Path, folders: bool) -> Option<Vec<PathBuf>> {
    let mut args = vec!["ls-files", "-z", "--others", "--ignored", "-X", FILE];
    if folders {
        args.push("--directory");
    }
    // It walks the whole project, so it isn't held to a glance's cap.
    let out = run_git_checked(git, main, &args, SWITCH_CAP, &[]).ok()?;
    let files = out
        .split('\0')
        .filter(|f| !f.is_empty() && !f.ends_with('/'));
    Some(files.map(PathBuf::from).collect())
}

/// The folders `file` is in, the nearest first, without the project's own.
fn folders_above(file: &Path) -> impl Iterator<Item = &Path> {
    file.ancestors()
        .skip(1)
        .filter(|d| !d.as_os_str().is_empty())
}

/// The topmost folder git ignores whole that `file` is in.
fn whole<'a>(file: &'a Path, ignored: &HashSet<PathBuf>) -> Option<&'a Path> {
    folders_above(file).filter(|d| ignored.contains(*d)).last()
}

/// Whether the list's `lines` reach into `dir`, a wholly ignored folder: a line that isn't a comment or a `!` one has
/// one of `dir`'s names between its slashes.
fn reaches(lines: &str, dir: &Path) -> bool {
    let named = |line: &str| {
        let mut parts = line.trim_end().split('/');
        parts.any(|part| dir.iter().any(|name| name == part))
    };
    let mut lines = lines.lines().filter(|l| !l.starts_with(['#', '!']));
    lines.any(named)
}

/// A file that couldn't be copied, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct NotCopied {
    pub file: PathBuf,
    pub why: String,
}

/// Copies `files` of `main` into `to`, a link as what it points to. One that is there already stays as it is. The ones
/// left out: no plain file (any more), a link in the way, which would lead out of `to`, or not `ignored` there (what git
/// ignores of these in `to`; none: no answer), where it would go into a commit.
pub(super) fn copy_in(
    main: &Path,
    to: &Path,
    files: &[PathBuf],
    ignored: &dyn Fn(&[PathBuf]) -> Option<HashSet<PathBuf>>,
) -> Result<Vec<PathBuf>, NotCopied> {
    let can = |file: &PathBuf| main.join(file).is_file() && clear_way(to, file);
    let (mut new, mut left_out): (Vec<_>, Vec<_>) = files.iter().cloned().partition(can);
    new.retain(|file| fs::symlink_metadata(to.join(file)).is_err());
    let ignored = ignored(&new).unwrap_or_default();
    let (new, bare): (Vec<_>, Vec<_>) = new.into_iter().partition(|f| ignored.contains(f));
    left_out.extend(bare);
    left_out.sort();
    for file in &new {
        let (from, at) = (main.join(file), to.join(file));
        let folder = at.parent().unwrap_or(to);
        fs::create_dir_all(folder)
            .and_then(|()| fs::copy(&from, &at))
            .map_err(|e| NotCopied {
                file: file.clone(),
                why: e.kind().to_string(),
            })?;
    }
    Ok(left_out)
}

/// Whether every folder above `file` in `to` is a real one, or not there yet.
fn clear_way(to: &Path, file: &Path) -> bool {
    folders_above(file).all(|dir| fs::symlink_metadata(to.join(dir)).map_or(true, |m| m.is_dir()))
}

#[cfg(test)]
#[path = "include_tests.rs"]
mod tests;
