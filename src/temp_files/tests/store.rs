//! The folders on disk: made private and unique, claimed, stamped, deleted.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, SystemTime};

use crate::temp_files::model::{Keep, Why};
use crate::temp_files::store::{OWNER, claim_under, new_dir, root_for, scan, size_of, tidy};

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

pub(super) fn root(name: &str) -> std::path::PathBuf {
    let root = crate::test_temp::dir(name);
    std::fs::create_dir_all(&root).unwrap();
    root
}

#[test]
fn new_dirs_are_private_and_unique() {
    let root = root("temp-files-new");
    let now = SystemTime::now();
    let a = new_dir(&root, "claude", now).unwrap();
    let b = new_dir(&root, "claude", now).unwrap();
    assert_ne!(a, b);
    for dir in [&a, &b] {
        assert!(dir.starts_with(&root));
        let mode = std::fs::metadata(dir).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700, "{}", dir.display());
    }
}

#[test]
fn claim_writes_only_under_the_root() {
    let root = root("temp-files-claim");
    let dir = new_dir(&root, "terminal", SystemTime::now()).unwrap();
    // As `TMPDIR` holds it: with the trailing slash.
    let tmpdir = format!("{}/", dir.display());
    claim_under(&root, Some(OsStr::new(&tmpdir)), 4242).unwrap();
    assert_eq!(std::fs::read_to_string(dir.join(OWNER)).unwrap(), "4242");

    let elsewhere = crate::test_temp::dir("temp-files-claim-elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    claim_under(&root, Some(elsewhere.as_os_str()), 4242).unwrap();
    assert!(!elsewhere.join(OWNER).exists());
    claim_under(&root, None, 4242).unwrap();
}

#[test]
fn tidy_stamps_then_deletes() {
    let root = root("temp-files-tidy");
    let dir = new_dir(&root, "codex", SystemTime::now()).unwrap();
    claim_under(&root, Some(dir.as_os_str()), 999_999).unwrap();
    std::fs::write(dir.join("scratch.txt"), "12345").unwrap();
    let nobody = HashSet::new();

    // The first sweep sees the owner gone: it stamps the folder, deletes nothing yet.
    let first = tidy(
        &root,
        || Some(nobody.clone()),
        SystemTime::now(),
        Why::Sweep(Keep::Day1),
    );
    assert_eq!(first.removed, 0);
    let stamped = scan(&root);
    assert_eq!(stamped.len(), 1);
    let closed = stamped[0].closed.expect("stamped closed");

    // Two days on, it goes, and its bytes are counted.
    let later = closed + DAY * 2;
    let size = size_of(&dir);
    assert!(size >= 5);
    let second = tidy(
        &root,
        || Some(nobody.clone()),
        later,
        Why::Sweep(Keep::Day1),
    );
    assert_eq!(second.removed, 1);
    assert_eq!(second.freed, size);
    assert!(!dir.exists());
}

#[test]
fn a_link_in_the_root_is_left_alone() {
    let root = root("temp-files-link");
    let outside = crate::test_temp::dir("temp-files-link-outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("keep.txt"), "mine").unwrap();
    let link = root.join("claude-1796400000-1");
    std::os::unix::fs::symlink(&outside, &link).unwrap();
    std::fs::write(root.join("notes.txt"), "yours").unwrap();

    let gone = tidy(
        &root,
        || Some(HashSet::new()),
        SystemTime::now() + DAY * 90,
        Why::Clean,
    );
    assert_eq!(gone.removed, 0);
    assert!(outside.join("keep.txt").exists());
    assert!(link.exists());
    assert!(root.join("notes.txt").exists());
    assert!(scan(&root).is_empty());
}

#[test]
fn each_build_has_its_own_root() {
    let home = std::path::Path::new("/Users/me");
    // Caches: no space in the path (an unquoted `$TMPDIR` works), and short.
    let support = "/Users/me/Library/Caches/fuxx";
    assert_eq!(
        root_for(home, false),
        std::path::PathBuf::from(format!("{support}/tmp"))
    );
    assert_eq!(
        root_for(home, true),
        std::path::PathBuf::from(format!("{support}/tmp-dev"))
    );
}
