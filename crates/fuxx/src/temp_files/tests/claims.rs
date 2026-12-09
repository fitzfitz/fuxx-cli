//! A tab's folder over its life: kept across its agent's restarts, opened again by a new owner, and never taken
//! for gone by a sweep racing a tab's start (the whole-branch review's fixes).

use std::collections::HashSet;
use std::time::SystemTime;

use crate::temp_files::model::{Keep, Why};
use crate::temp_files::store::{CLOSED, claim_under, mark_closed, new_dir, reuse_or_new, tidy};

#[test]
fn a_tab_keeps_its_folder_across_restarts() {
    let root = root("temp-files-reuse");
    let now = SystemTime::now();
    let first = reuse_or_new(&root, None, "claude", now).unwrap();
    std::fs::write(first.join("notes.md"), "mine").unwrap();
    assert_eq!(
        reuse_or_new(&root, Some(&first), "claude", now).unwrap(),
        first
    );

    // Gone (cleaned while the agent was stopped), or not ours: a new one.
    std::fs::remove_dir_all(&first).unwrap();
    let second = reuse_or_new(&root, Some(&first), "claude", now).unwrap();
    assert_ne!(second, first);
    let elsewhere = fuxx_base::test_temp::dir("temp-files-reuse-elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let third = reuse_or_new(&root, Some(&elsewhere), "claude", now).unwrap();
    assert!(third.starts_with(&root));
}

#[test]
fn a_new_owner_clears_the_closed_stamp() {
    let root = root("temp-files-reclaim");
    let dir = new_dir(&root, "claude", SystemTime::now()).unwrap();
    claim_under(&root, Some(dir.as_os_str()), 999_999).unwrap();
    mark_closed(&dir).unwrap();
    claim_under(&root, Some(dir.as_os_str()), 4242).unwrap();
    assert!(!dir.join(CLOSED).exists());
}

#[test]
fn a_running_folder_loses_a_stale_stamp() {
    let root = root("temp-files-stale");
    let dir = new_dir(&root, "codex", SystemTime::now()).unwrap();
    claim_under(&root, Some(dir.as_os_str()), 4242).unwrap();
    mark_closed(&dir).unwrap();
    let running = HashSet::from([4242]);
    tidy(
        &root,
        || Some(running),
        SystemTime::now(),
        Why::Sweep(Keep::Day1),
    );
    assert!(!dir.join(CLOSED).exists());
}

#[test]
fn processes_are_read_after_the_folders() {
    let root = root("temp-files-order");
    // A tab starting between the process list and the scan: its folder and owner are new to `ps`'s list.
    let mut started = None;
    let gone = tidy(
        &root,
        || {
            let dir = new_dir(&root, "terminal", SystemTime::now()).unwrap();
            claim_under(&root, Some(dir.as_os_str()), 999_998).unwrap();
            started = Some(dir);
            Some(HashSet::new())
        },
        SystemTime::now(),
        Why::Clean,
    );
    assert_eq!(gone.removed, 0);
    assert!(started.unwrap().exists());
}

/// A fresh scratch root for one test (as the store tests' helper, which moved to fuxx-base).
fn root(name: &str) -> std::path::PathBuf {
    let root = fuxx_base::test_temp::dir(name);
    std::fs::create_dir_all(&root).unwrap();
    root
}
