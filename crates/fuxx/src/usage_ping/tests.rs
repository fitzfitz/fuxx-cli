use std::cell::Cell;
use std::path::{Path, PathBuf};

use fuxx_ping::{MachineId, PingError, PingState, UtcDay};

use super::host::{load_or_create, save, state_path};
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
    let mut state = PingState::new(MachineId::from_bytes([1; 16]));
    state.days = days.iter().map(|d| day(d)).collect();
    state.notice_shown = notice_shown;
    save(dir, &state).expect("saved");
    state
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
    tick_record(&dir, day("2026-12-10"));
    tick_record(&dir, day("2026-12-10"));
    assert_eq!(on_disk(&dir).days, vec![day("2026-12-10")]);
}
