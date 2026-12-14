use std::cell::Cell;
use std::path::{Path, PathBuf};

use fuxx_ping::{MachineId, PingError, PingState, UtcDay};

use super::host::{load_or_create, state_path, update};
use super::schedule::{Sent, tick_record, tick_send};

fn day(s: &str) -> UtcDay {
    s.parse().expect("a day")
}

/// An empty state folder of its own.
fn folder(name: &str) -> PathBuf {
    let dir = fuxx_base::test_temp::dir(name);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    dir
}

/// A saved state with `days` waiting.
fn seed(dir: &Path, days: &[&str], notice_shown: bool) -> PingState {
    update(dir, |state| {
        *state = PingState::new(MachineId::from_bytes([1; 16]));
        state.days = days.iter().map(|d| day(d)).collect();
        state.notice_shown = notice_shown;
    })
    .expect("saved")
}

fn on_disk(dir: &Path) -> PingState {
    let text = std::fs::read_to_string(state_path(dir)).expect("the state file");
    PingState::from_json(&text).expect("a state")
}

#[test]
fn loading_twice_keeps_one_id() {
    let dir = folder("ping-twice");
    let first = load_or_create(&dir).expect("created");
    assert!(state_path(&dir).is_file());
    let second = load_or_create(&dir).expect("loaded");
    assert_eq!(first.id, second.id);
    assert!(!first.notice_shown && first.days.is_empty());
}

#[test]
fn a_corrupt_file_is_replaced_once() {
    let dir = folder("ping-corrupt");
    std::fs::write(state_path(&dir), "{").expect("written");
    let fresh = load_or_create(&dir).expect("replaced");
    assert_eq!(on_disk(&dir), fresh);
    assert_eq!(load_or_create(&dir).expect("loaded").id, fresh.id);
}

#[test]
fn an_unwritable_state_sends_nothing() {
    let file = folder("ping-unwritable").join("a-file");
    std::fs::write(&file, "not a folder").expect("written");
    assert!(load_or_create(&file).is_err());
    let called = Cell::new(false);
    let sent = tick_send(&file, true, day("2026-12-10"), |_| {
        called.set(true);
        Ok(vec![])
    });
    assert_eq!(sent, Sent::Nothing);
    assert!(!called.get());
}

#[test]
fn off_at_send_time_sends_nothing() {
    let dir = folder("ping-off");
    seed(&dir, &["2026-12-09", "2026-12-10"], true);
    let called = Cell::new(false);
    let sent = tick_send(&dir, false, day("2026-12-10"), |_| {
        called.set(true);
        Ok(vec![])
    });
    assert_eq!(sent, Sent::Forgot);
    assert!(!called.get());
    assert!(on_disk(&dir).days.is_empty());
}

#[test]
fn a_saved_reply_clears_those_days() {
    let dir = folder("ping-saved");
    seed(&dir, &["2026-12-09", "2026-12-10"], true);
    let body = Cell::new(String::new());
    let sent = tick_send(&dir, true, day("2026-12-10"), |json| {
        body.set(json.to_string());
        Ok(vec![day("2026-12-09")])
    });
    assert_eq!(sent, Sent::Saved(1));
    assert_eq!(on_disk(&dir).days, vec![day("2026-12-10")]);
    let body = body.take();
    assert!(
        body.contains(r#""days":["2026-12-09","2026-12-10"]"#),
        "{body}"
    );
}

#[test]
fn a_failed_send_keeps_the_days() {
    let dir = folder("ping-failed");
    let before = seed(&dir, &["2026-12-09", "2026-12-10"], true);
    let sent = tick_send(&dir, true, day("2026-12-10"), |_| Err(PingError::Offline));
    assert_eq!(sent, Sent::Failed);
    assert_eq!(on_disk(&dir), before);
}

#[test]
fn no_ping_before_the_notice() {
    let dir = folder("ping-no-notice");
    let before = seed(&dir, &["2026-12-10"], false);
    let called = Cell::new(false);
    let sent = tick_send(&dir, true, day("2026-12-10"), |_| {
        called.set(true);
        Ok(vec![])
    });
    assert_eq!(sent, Sent::Nothing);
    assert!(!called.get());
    assert_eq!(on_disk(&dir), before);
}

#[test]
fn recording_a_day_saves_it() {
    let dir = folder("ping-record");
    tick_record(&dir, true, day("2026-12-10"));
    tick_record(&dir, true, day("2026-12-10"));
    assert_eq!(on_disk(&dir).days, vec![day("2026-12-10")]);
}

#[test]
fn the_notice_names_every_field() {
    use super::notice::{NOTICE_TEXT, NOTICE_TITLE};
    assert_eq!(NOTICE_TITLE, "fuxx sends an anonymous daily ping");
    for field in ["random ID", "fuxx version", "macOS version", "days"] {
        assert!(NOTICE_TEXT.contains(field), "{field}");
    }
    assert!(NOTICE_TEXT.contains("Settings › General › Usage ping"));
}

#[test]
fn show_reads_the_same_body_as_send() {
    let dir = folder("ping-preview");
    let today = day("2026-12-10");
    let state = seed(&dir, &["2026-12-09", "2026-12-10"], true);
    let app = crate::update_release::current().to_string();
    let macos = fuxx_base::os::macos_version().unwrap_or_else(|| "unknown".to_string());
    let shown = super::host::preview(&dir, today, &app, &macos);
    assert_eq!(shown, Some(state.body(&app, &macos).to_json()));
    let sent = Cell::new(String::new());
    tick_send(&dir, true, today, |json| {
        sent.set(json.to_string());
        Err(PingError::Offline)
    });
    assert_eq!(shown, Some(sent.take()));
}

#[test]
fn nothing_waiting_shows_no_body() {
    let dir = folder("ping-preview-empty");
    assert_eq!(
        super::host::preview(&dir, day("2026-12-10"), "0.14.6", "26.5"),
        None
    );
    assert!(!state_path(&dir).exists(), "Show never makes the file");
    seed(&dir, &[], true);
    assert_eq!(
        super::host::preview(&dir, day("2026-12-10"), "0.14.6", "26.5"),
        None
    );
}

#[test]
fn turning_off_forgets_days_at_once() {
    let dir = folder("ping-forget");
    let before = seed(&dir, &["2026-12-09", "2026-12-10"], true);
    super::host::forget_days(&dir);
    let after = on_disk(&dir);
    assert!(after.days.is_empty());
    assert_eq!(after.id, before.id);
}

#[test]
fn the_notice_is_due_once() {
    let dir = folder("ping-notice");
    assert!(
        !super::host::notice_due(&dir),
        "no state yet: the record tick makes it first"
    );
    seed(&dir, &["2026-12-10"], false);
    assert!(super::host::notice_due(&dir));
    super::host::mark_notice_shown(&dir);
    assert!(!super::host::notice_due(&dir));
    assert_eq!(on_disk(&dir).days, vec![day("2026-12-10")]);
}

/// Review I1: off means nothing is recorded, not only nothing sent.
#[test]
fn off_records_nothing() {
    let dir = folder("ping-off-record");
    seed(&dir, &[], true);
    tick_record(&dir, false, day("2026-12-10"));
    assert!(on_disk(&dir).days.is_empty());
    tick_record(&dir, true, day("2026-12-10"));
    assert_eq!(on_disk(&dir).days, vec![day("2026-12-10")]);
}

/// Review M1: the ticks, the switch and the notice change the file from different threads; none loses another's
/// change.
#[test]
fn concurrent_changes_all_land() {
    let dir = folder("ping-concurrent");
    seed(&dir, &[], false);
    let start = std::sync::Barrier::new(21);
    std::thread::scope(|s| {
        for n in 0..20 {
            let (dir, start) = (&dir, &start);
            s.spawn(move || {
                start.wait();
                let day = UtcDay::from_unix_secs(1_765_324_800 + n * 86_400);
                update(dir, |state| state.record(day)).expect("saved");
            });
        }
        s.spawn(|| {
            start.wait();
            super::host::mark_notice_shown(&dir);
        });
    });
    let state = on_disk(&dir);
    assert_eq!(state.days.len(), 20);
    assert!(state.notice_shown);
}

/// Review M3: a folder that exists but can't be written, and no state yet: no id is kept, nothing is sent.
#[test]
fn a_read_only_folder_sends_nothing() {
    use std::os::unix::fs::PermissionsExt;
    let dir = folder("ping-read-only");
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).expect("chmod");
    let loaded = load_or_create(&dir);
    let sent = tick_send(&dir, true, day("2026-12-10"), |_| Ok(vec![]));
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).expect("chmod back");
    assert!(loaded.is_err());
    assert_eq!(sent, Sent::Nothing);
    assert!(!state_path(&dir).exists());
}

/// Review M7: a state file from a later fuxx (another version) is left alone, not replaced by a new id.
#[test]
fn a_newer_state_file_keeps_its_id() {
    let dir = folder("ping-newer");
    let newer =
        r#"{"version":2,"id":"01010101010101010101010101010101","days":[],"notice_shown":true}"#;
    std::fs::write(state_path(&dir), newer).expect("written");
    assert!(load_or_create(&dir).is_err());
    assert_eq!(
        std::fs::read_to_string(state_path(&dir)).expect("read"),
        newer
    );
}
