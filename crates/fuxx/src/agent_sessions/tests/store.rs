//! The record on disk, and deleting a session's files.

use std::path::{Path, PathBuf};

use crate::agent_sessions::model::Entry;
use crate::agent_sessions::store::{Record, record_path, remove_files};

fn dir(name: &str) -> PathBuf {
    let dir = fuxx_base::test_temp::dir(name);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn entry(home: &Path, id: &str, from_setup: bool) -> Entry {
    Entry {
        agent: "claude".into(),
        home: home.to_path_buf(),
        env: vec![("CLAUDE_CONFIG_DIR".into(), home.display().to_string())],
        id: id.into(),
        project: PathBuf::from("/w/my-app"),
        title: Some("Fix the sidebar".into()),
        started: 1_800_000_000,
        seen: 1_800_000_100,
        from_setup,
    }
}

#[test]
fn record_round_trips() {
    let dir = dir("sessions-round-trip");
    let path = dir.join("agent-sessions.json");
    let mut record = Record::default();
    record.started(entry(&dir, "a", false));
    record.started(entry(&dir, "b", true));
    record.save(&path).unwrap();
    let back = Record::load(&path);
    assert_eq!(back.entries(), record.entries());
}

#[test]
fn a_known_id_keeps_from_setup() {
    let dir = dir("sessions-known");
    let mut record = Record::default();
    record.started(entry(&dir, "a", true));
    let mut again = entry(&dir, "a", false);
    again.seen = 1_800_000_500;
    again.title = Some("Renamed".into());
    record.started(again);
    assert_eq!(record.entries().len(), 1);
    let e = &record.entries()[0];
    assert!(e.from_setup);
    assert_eq!(e.seen, 1_800_000_500);
    assert_eq!(e.title.as_deref(), Some("Renamed"));
    assert_eq!(e.started, 1_800_000_000);
}

#[test]
fn seen_retitle_and_remove() {
    let dir = dir("sessions-edit");
    let mut record = Record::default();
    record.started(entry(&dir, "a", false));
    record.started(entry(&dir, "b", false));
    record.seen("a", 1_900_000_000);
    record.retitle("b", "Temp files review");
    assert_eq!(record.entries()[0].seen, 1_900_000_000);
    assert_eq!(
        record.entries()[1].title.as_deref(),
        Some("Temp files review")
    );
    record.remove(&["a".to_string()]);
    let ids: Vec<&str> = record.entries().iter().map(|e| e.id.as_str()).collect();
    assert_eq!(ids, ["b"]);
}

#[test]
fn an_unreadable_record_is_moved_aside() {
    let dir = dir("sessions-bad");
    let path = dir.join("agent-sessions.json");
    std::fs::write(&path, "{ not json").unwrap();
    let record = Record::load(&path);
    assert!(record.entries().is_empty());
    assert!(dir.join("agent-sessions.json.bad").exists());
    assert!(!path.exists());
    // A missing file is just empty, nothing moved.
    let none = Record::load(&dir.join("missing.json"));
    assert!(none.entries().is_empty());
}

#[test]
fn remove_files_stays_in_home() {
    let root = dir("sessions-remove");
    let home = root.join("home");
    let outside = root.join("outside");
    std::fs::create_dir_all(home.join("projects/p/s1")).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(home.join("projects/p/s1.jsonl"), "12345").unwrap();
    std::fs::write(home.join("projects/p/s1/sub.jsonl"), "123").unwrap();
    std::fs::write(outside.join("s1.jsonl"), "1234567").unwrap();
    // A link inside the home to a folder outside it: the link may go, never what it points at.
    std::os::unix::fs::symlink(&outside, home.join("session-env")).unwrap();
    let files = vec![
        home.join("projects/p/s1.jsonl"),
        home.join("projects/p/s1"),
        outside.join("s1.jsonl"),
        home.join("session-env/s1.jsonl"),
        home.join("session-env"),
        home.join("projects/p/../../../outside/s1.jsonl"),
    ];
    // What it may not touch stays, and says so: the session isn't wholly gone.
    let left = remove_files(&home, &files).expect_err("a link and paths outside the home stay");
    assert!(left.contains("session-env"), "{left}");
    assert!(!home.join("projects/p/s1.jsonl").exists());
    assert!(!home.join("projects/p/s1").exists());
    assert!(outside.join("s1.jsonl").exists());
    assert!(std::fs::symlink_metadata(home.join("session-env")).is_ok());
}

#[test]
fn gone_files_drop_the_entry() {
    let root = dir("sessions-gone");
    let kept = root.join("kept");
    std::fs::create_dir_all(&kept).unwrap();
    let mut record = Record::default();
    record.started(entry(&kept, "a", false));
    record.started(entry(&root.join("removed-account"), "b", false));
    crate::agent_sessions::prune(&mut record);
    let ids: Vec<&str> = record.entries().iter().map(|e| e.id.as_str()).collect();
    assert_eq!(ids, ["a"]);
}

#[test]
fn each_build_has_its_own_record() {
    let home = Path::new("/Users/me");
    assert_eq!(
        record_path(home, false),
        Path::new("/Users/me/Library/Application Support/fuxx/agent-sessions.json")
    );
    assert_eq!(
        record_path(home, true),
        Path::new("/Users/me/Library/Application Support/fuxx/agent-sessions-dev.json")
    );
}

#[test]
fn a_file_that_stays_is_an_error() {
    use std::os::unix::fs::PermissionsExt;
    let home = dir("sessions-stays").join("home");
    let folder = home.join("projects/p");
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("s1.jsonl");
    std::fs::write(&file, "12345").unwrap();
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o555)).unwrap();
    let removed = remove_files(&home, std::slice::from_ref(&file));
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(
        removed.is_err(),
        "a file that couldn't go isn't counted as deleted"
    );
    assert!(file.exists());
    let on_disk = fuxx_base::disk::disk_usage(&file);
    assert_eq!(
        remove_files(&home, std::slice::from_ref(&file)),
        Ok(on_disk)
    );
}

#[test]
fn an_account_removed_while_running_drops_out() {
    use crate::agent_sessions::tidy::{measure, plan};
    let root = dir("sessions-removed-now");
    let mut opencode = entry(&root.join("opencode-gone"), "ses_abc", false);
    opencode.agent = "opencode".into();
    let entries = vec![opencode];
    let (_, gone) = measure(&entries, &Default::default());
    assert_eq!(
        gone,
        ["ses_abc"],
        "its account's folder is gone: out of the list"
    );
    for why in [
        crate::agent_sessions::Why::Clean,
        crate::agent_sessions::Why::Ticked,
    ] {
        let ids = ["ses_abc".to_string()];
        let (taken, _) = plan(&entries, why, None, Some(&ids), &Default::default());
        assert!(
            taken.is_empty(),
            "{why:?}: nothing runs against a gone folder"
        );
    }
}
