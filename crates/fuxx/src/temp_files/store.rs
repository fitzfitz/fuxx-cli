//! The folders on disk: made (private, never reused), claimed by the process they were made for, stamped when a
//! sweep first sees that process gone, and deleted. Only folders named as `model::dir_name` makes them, directly in
//! the root, are read or deleted; a link is never followed. Blocking: call it off the UI thread.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs::DirBuilder;
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use super::model::{Folder, Why, dir_name, in_use, is_ours, newly_closed, to_delete};

/// A folder's owner: the process id, in decimal.
pub(crate) const OWNER: &str = ".fuxx-owner";

/// Present once a sweep saw the owner gone; its modified time is when.
pub(crate) const CLOSED: &str = ".fuxx-closed";

/// The next number for a folder name (this process's; a name taken already moves on).
static NEXT: AtomicU64 = AtomicU64::new(0);

/// What a Clean or a sweep did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Tidied {
    pub removed: usize,
    pub freed: u64,
}

/// The root under `home`: `-dev` for a debug build (as `prompt_history::history_path_for`). In Caches, not
/// Application Support: no space for an unquoted `$TMPDIR` to split on, and short enough for sockets under it.
#[cfg_attr(feature = "ui-shots", allow(dead_code))] // the scenes use a folder of their own
pub(crate) fn root_for(home: &Path, dev: bool) -> PathBuf {
    let name = if dev { "tmp-dev" } else { "tmp" };
    home.join("Library/Caches/fuxx").join(name)
}

fn private() -> DirBuilder {
    let mut builder = DirBuilder::new();
    builder.mode(0o700);
    builder
}

/// A new folder for a tab of `kind` under `root` (made, `0700`, if missing), never one that exists already.
pub(crate) fn new_dir(root: &Path, kind: &str, now: SystemTime) -> io::Result<PathBuf> {
    private().recursive(true).create(root)?;
    loop {
        let dir = root.join(dir_name(kind, now, NEXT.fetch_add(1, Ordering::Relaxed)));
        match private().create(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
}

/// `dir` (as `TMPDIR` holds it, maybe with a trailing `/`) when it is a folder of ours directly in `root`.
fn ours_in(root: &Path, dir: &Path) -> Option<PathBuf> {
    let dir = dir.components().collect::<PathBuf>();
    let ours = dir.parent() == Some(root)
        && dir.file_name().and_then(OsStr::to_str).is_some_and(is_ours)
        && std::fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir());
    ours.then_some(dir)
}

/// `prev` while it is still a folder of ours in `root` (a tab's agent restarting keeps its files), else a new one.
pub(crate) fn reuse_or_new(
    root: &Path,
    prev: Option<&Path>,
    kind: &str,
    now: SystemTime,
) -> io::Result<PathBuf> {
    match prev.and_then(|prev| ours_in(root, prev)) {
        Some(dir) => Ok(dir),
        None => new_dir(root, kind, now),
    }
}

/// Records `pid` as the owner of `tmpdir` (as `TMPDIR` holds it) when that is a folder of ours directly in `root`,
/// open again (no closed stamp); otherwise nothing.
pub(crate) fn claim_under(root: &Path, tmpdir: Option<&OsStr>, pid: u32) -> io::Result<()> {
    let Some(dir) = tmpdir.and_then(|t| ours_in(root, Path::new(t))) else {
        return Ok(());
    };
    std::fs::write(dir.join(OWNER), pid.to_string())?;
    reopen(&dir)
}

/// Clears `dir`'s closed stamp, if any.
fn reopen(dir: &Path) -> io::Result<()> {
    match std::fs::remove_file(dir.join(CLOSED)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// The folders of ours in `root` (not links, not other names).
pub(crate) fn scan(root: &Path) -> Vec<Folder> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut folders: Vec<Folder> = entries
        .flatten()
        .filter(|e| e.file_name().to_str().is_some_and(is_ours))
        .filter_map(|e| {
            let meta = std::fs::symlink_metadata(e.path()).ok()?;
            if !meta.is_dir() {
                return None;
            }
            let path = e.path();
            let owner = std::fs::read_to_string(path.join(OWNER))
                .ok()
                .and_then(|s| s.trim().parse().ok());
            let made = meta.created().or_else(|_| meta.modified()).ok()?;
            let closed = std::fs::symlink_metadata(path.join(CLOSED))
                .and_then(|m| m.modified())
                .ok();
            Some(Folder {
                path,
                owner,
                made,
                closed,
            })
        })
        .collect();
    folders.sort_by(|a, b| a.path.cmp(&b.path));
    folders
}

/// Stamps `dir` closed now.
pub(crate) fn mark_closed(dir: &Path) -> io::Result<()> {
    std::fs::File::create(dir.join(CLOSED)).map(drop)
}

/// The bytes of the files under `path`, no link followed.
pub(crate) fn size_of(path: &Path) -> u64 {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return 0;
    };
    if !meta.is_dir() {
        return meta.len();
    }
    std::fs::read_dir(path)
        .map(|entries| entries.flatten().map(|e| size_of(&e.path())).sum())
        .unwrap_or(0)
}

/// Stamps the newly closed folders in `root` (and clears a running one's stale stamp), then deletes those `why`
/// takes (`model::to_delete`). `alive` is read after the folders, so a tab started meanwhile is never taken for gone.
pub(crate) fn tidy(
    root: &Path,
    alive: impl FnOnce() -> Option<HashSet<u32>>,
    now: SystemTime,
    why: Why,
) -> Tidied {
    let mut folders = scan(root);
    let alive = alive();
    let alive = alive.as_ref();
    if let Some(running) = alive {
        for folder in folders.iter_mut() {
            if folder.closed.is_some() && in_use(folder, running, now) {
                if let Err(e) = reopen(&folder.path) {
                    eprintln!("[fuxx] temp files: {}: {e}", folder.path.display());
                }
                folder.closed = None;
            }
        }
    }
    let closing: Vec<PathBuf> = newly_closed(&folders, alive, now)
        .into_iter()
        .map(Path::to_path_buf)
        .collect();
    for folder in folders.iter_mut().filter(|f| closing.contains(&f.path)) {
        if let Err(e) = mark_closed(&folder.path) {
            eprintln!("[fuxx] temp files: {}: {e}", folder.path.display());
        }
        folder.closed = Some(now);
    }
    let mut tidied = Tidied::default();
    for dir in to_delete(&folders, alive, now, why) {
        let size = size_of(dir);
        match std::fs::remove_dir_all(dir) {
            Ok(()) => {
                tidied.removed += 1;
                tidied.freed += size;
            }
            Err(e) => eprintln!("[fuxx] temp files: {}: {e}", dir.display()),
        }
    }
    tidied
}
