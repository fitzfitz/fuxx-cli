//! Scratch folders for tests and ui-shots scenes. Each lives in this run's own folder,
//! `/tmp/fuxx-t-<uid>/<pid>`, which is removed when the run exits; a run that dies (killed,
//! aborted) leaves its folder for the next run to sweep. The base is short and fixed, not under
//! `$TMPDIR`: a Unix socket path is capped at 104 bytes on macOS and some tests bind one in here
//! (fuxx gives each tab a long `$TMPDIR`), and a scene draws its scratch path, so the picture must
//! not depend on the shell that ran it. The base is yours alone (mode 0700, checked).
//!
//! A ui-shots scene's scratch is its own instead (`begin_scene`): a scene draws its scratch
//! path (a project's folder in the status bar, a file's header), so a pid in it would change
//! the picture, and the scene's reference fingerprint, every run. The scene's folder,
//! `/tmp/fuxx-t-<uid>/shots/<hash of its name>`, is the same every run and in whichever process
//! runs the scene.

use std::fs::File;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// The base's name in `/tmp`, before the user's id.
const PARENT: &str = "fuxx-t";

/// The folder the scenes' folders (and their lock files) sit in, beside the runs' folders
/// (not a pid, so never swept).
const SHOTS: &str = "shots";

/// The scene folder this process holds (`begin_scene`): the folder, the process that claimed
/// it, and its held lock.
type Claim = (PathBuf, u32, File);
static SCENE: Mutex<Option<Claim>> = Mutex::new(None);

/// The run's folder that set its removal at exit, and the process it belongs to: a forked
/// child that exits before its `exec` must not remove its parent's folder.
static RUN: OnceLock<(PathBuf, u32)> = OnceLock::new();

unsafe extern "C" {
    fn atexit(f: extern "C" fn()) -> std::os::raw::c_int;
    fn kill(pid: i32, sig: i32) -> std::os::raw::c_int;
    fn getuid() -> u32;
}

/// The folder every run's and scene's folder sits in: `/tmp/fuxx-t-<uid>`, made yours alone on
/// first use. Panics if it is someone else's or open to others (another user made it first).
fn base() -> PathBuf {
    // SAFETY: getuid has no preconditions and can't fail.
    let uid = unsafe { getuid() };
    let base = PathBuf::from(format!("/tmp/{PARENT}-{uid}"));
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&base)
        .expect("make the tests' scratch base");
    let meta = std::fs::metadata(&base).expect("read the tests' scratch base");
    assert!(
        meta.uid() == uid && meta.permissions().mode() & 0o077 == 0,
        "{} must be yours alone (mode 0700)",
        base.display()
    );
    base
}

/// A path named `name` inside this run's folder (the folder exists; `name` doesn't, yet);
/// during a ui-shots scene, inside the scene's folder (`begin_scene`).
pub fn dir(name: &str) -> PathBuf {
    let scene = SCENE.lock().unwrap_or_else(|e| e.into_inner());
    match scene.as_ref() {
        Some((folder, _, _)) => folder.join(name),
        None => run().join(name),
    }
}

/// A ui-shots scene starts (the runner, before each): the last scene's folder is removed, and
/// `dir` gives paths in `/tmp/fuxx-t-<uid>/shots/<hash of key>` (the same every run) while this
/// process holds that folder's lock. Another live process may hold it (a concurrent run, from
/// another checkout too): then `dir` gives the run's own folder, as for a test.
pub fn begin_scene(key: &str) {
    let mut scene = SCENE.lock().unwrap_or_else(|e| e.into_inner());
    release(scene.take());
    *scene = claim(&base().join(SHOTS), key);
}

/// The folder for `key` in `shots`, made empty, and its lock (`<folder>.lock`, never removed,
/// so two processes never lock two different files of one name); None when another process
/// holds the lock or a killed run's leftover won't go.
fn claim(shots: &Path, key: &str) -> Option<Claim> {
    let name = format!("{:08x}", fnv1a(key));
    std::fs::create_dir_all(shots).ok()?;
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(shots.join(format!("{name}.lock")))
        .ok()?;
    lock.try_lock().ok()?;
    let folder = shots.join(name);
    // A killed run's folder (its exit never removed it).
    if folder.exists() && std::fs::remove_dir_all(&folder).is_err() {
        return None;
    }
    std::fs::create_dir_all(&folder).ok()?;
    // The exit hook (`remove_run`) is set with the run's folder.
    run();
    Some((folder, std::process::id(), lock))
}

/// Removes a claimed folder (by the process that claimed it), then lets its lock go.
fn release(claim: Option<Claim>) {
    if let Some((folder, owner, lock)) = claim {
        remove_if_owner(&folder, owner, std::process::id());
        drop(lock);
    }
}

/// A short, stable hash of a scene's name (FNV-1a, 32 bits): its folder's name.
fn fnv1a(key: &str) -> u32 {
    key.bytes().fold(0x811c_9dc5, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    })
}

/// This run's folder: made on first use, with the dead runs' folders swept and its own
/// removal set for exit.
fn run() -> &'static Path {
    let (root, _) = RUN.get_or_init(|| {
        let parent = base();
        sweep(&parent);
        let root = parent.join(std::process::id().to_string());
        std::fs::create_dir_all(&root).expect("make the run's test folder");
        // SAFETY: `remove_run` is a plain `extern "C" fn` with no captured state.
        unsafe { atexit(remove_run) };
        (root, std::process::id())
    });
    root
}

extern "C" fn remove_run() {
    if let Some((root, owner)) = RUN.get() {
        remove_if_owner(root, *owner, std::process::id());
    }
    release(SCENE.lock().unwrap_or_else(|e| e.into_inner()).take());
}

/// Removes `root` when the exiting process is the one that made it.
fn remove_if_owner(root: &Path, owner: u32, me: u32) {
    if owner == me {
        let _ = std::fs::remove_dir_all(root);
    }
}

/// Removes the folders of runs whose process is gone. Anything not named by a pid is left.
fn sweep(parent: &Path) {
    let Ok(entries) = std::fs::read_dir(parent) else {
        return;
    };
    for entry in entries.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|n| n.parse::<i32>().ok())
        else {
            continue;
        };
        if pid > 0 && !alive(pid) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// Whether process `pid` exists (one owned by someone else counts).
fn alive(pid: i32) -> bool {
    // SAFETY: signal 0 only checks that `pid` exists; nothing is sent.
    let r = unsafe { kill(pid, 0) };
    r == 0 || std::io::Error::last_os_error().raw_os_error() != Some(ESRCH)
}

/// "No such process", the same on macOS and Linux.
const ESRCH: i32 = 3;

#[cfg(test)]
#[path = "test_temp_tests.rs"]
mod tests;
