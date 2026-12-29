use std::time::{Duration, Instant};

use fuxx_term::resources::Owner;

use super::*;
use crate::status_bar::popover::Fold;
use crate::status_bar::ports_rows::{PortRow, StopOffer};

fn row(port: u16, pid: u32, stop: StopOffer) -> PortRow {
    PortRow {
        port,
        pid,
        started: u64::from(pid) * 7,
        label: format!("p{pid}"),
        owner: Owner::Fuxx,
        stop,
    }
}

#[test]
fn stop_then_force_after_five_seconds() {
    let t0 = Instant::now();
    let mut p = Ports::default();
    let r = row(3000, 12, StopOffer::Yes);
    p.take(vec![r.clone()]);
    assert_eq!(p.action(&r, t0), RowAction::Stop);
    p.stopped(3000, 12, 84, t0);
    assert_eq!(
        p.action(&r, t0 + Duration::from_secs(4)),
        RowAction::Stopping
    );
    assert_eq!(p.action(&r, t0 + FORCE_AFTER), RowAction::ForceStop);
    p.forced(3000);
    assert_eq!(p.action(&r, t0 + FORCE_AFTER), RowAction::Stopping);
}

#[test]
fn stopping_forgets_a_gone_port() {
    let t0 = Instant::now();
    let mut p = Ports::default();
    let r = row(3000, 12, StopOffer::Yes);
    p.take(vec![r.clone()]);
    p.stopped(3000, 12, 84, t0);
    p.take(vec![]);
    p.take(vec![r.clone()]);
    assert_eq!(
        p.action(&r, t0),
        RowAction::Stop,
        "back later: a fresh start"
    );
}

#[test]
fn stopping_forgets_a_new_process() {
    let t0 = Instant::now();
    let mut p = Ports::default();
    p.take(vec![row(3000, 12, StopOffer::Yes)]);
    p.stopped(3000, 12, 84, t0);
    // A reloader started another server on the port.
    let fresh = row(3000, 13, StopOffer::Yes);
    p.take(vec![fresh.clone()]);
    assert_eq!(p.action(&fresh, t0 + FORCE_AFTER), RowAction::Stop);
}

#[test]
fn root_and_helper_rows_have_no_action() {
    let t0 = Instant::now();
    let p = Ports::default();
    assert_eq!(p.action(&row(1, 1, StopOffer::Root), t0), RowAction::None);
    let helper = row(2, 2, StopOffer::Helper("claude".into()));
    assert_eq!(p.action(&helper, t0), RowAction::None);
}

#[test]
fn bar_off_closes_ports_popover() {
    let mut p = Ports::default();
    p.set_open(true);
    p.follow_bar(true);
    assert!(p.open());
    p.follow_bar(false);
    assert!(!p.open(), "no bar, no popover");
}

#[test]
fn take_while_closed_keeps_rows() {
    let mut p = Ports::default();
    p.take(vec![row(3000, 12, StopOffer::Yes)]);
    assert!(!p.open());
    assert_eq!(p.count(), Some(1), "the chip counts them while closed");
}

#[test]
fn press_stop_twice_sends_once() {
    let t0 = Instant::now();
    let mut p = Ports::default();
    let r = row(3000, 12, StopOffer::Yes);
    p.take(vec![r.clone()]);
    assert!(p.press(3000, 12, 84, false, t0), "the first click sends");
    assert_eq!(p.action(&r, t0), RowAction::Stopping, "shown at once");
    assert!(
        !p.press(3000, 12, 84, false, t0),
        "a second click sends nothing"
    );
}

#[test]
fn press_needs_the_row_shown() {
    let t0 = Instant::now();
    let mut p = Ports::default();
    // The row the click was on (pid 12); a read since put a new process (13) on the port.
    p.take(vec![row(3000, 13, StopOffer::Yes)]);
    assert!(!p.press(3000, 12, 84, false, t0), "not the process clicked");
    assert!(!p.press(4000, 12, 84, false, t0), "the port gone");
    p.take(vec![row(3000, 12, StopOffer::Root)]);
    assert!(!p.press(3000, 12, 84, false, t0), "no Stop offered");
}

#[test]
fn press_force_only_when_offered() {
    let t0 = Instant::now();
    let mut p = Ports::default();
    let r = row(3000, 12, StopOffer::Yes);
    p.take(vec![r.clone()]);
    assert!(
        !p.press(3000, 12, 84, true, t0),
        "Force Stop isn't offered yet"
    );
    assert!(p.press(3000, 12, 84, false, t0));
    let later = t0 + FORCE_AFTER;
    assert_eq!(p.action(&r, later), RowAction::ForceStop);
    assert!(p.press(3000, 12, 84, true, later), "offered now");
    assert_eq!(p.action(&r, later), RowAction::Stopping);
    assert!(
        !p.press(3000, 12, 84, true, later),
        "a second click sends nothing"
    );
}

#[test]
fn not_sent_shows_the_button_again() {
    let t0 = Instant::now();
    let mut p = Ports::default();
    let r = row(3000, 12, StopOffer::Yes);
    p.take(vec![r.clone()]);
    assert!(p.press(3000, 12, 84, false, t0));
    p.not_sent(3000, false);
    assert_eq!(p.action(&r, t0), RowAction::Stop);
    assert!(p.press(3000, 12, 84, false, t0));
    let later = t0 + FORCE_AFTER;
    assert!(p.press(3000, 12, 84, true, later));
    p.not_sent(3000, true);
    assert_eq!(p.action(&r, later), RowAction::ForceStop);
}

/// 0 is said only once it is known, and a read that failed later changes nothing.
#[test]
fn nothing_is_known_until_the_first_read() {
    let mut p = Ports::default();
    assert_eq!((p.rows(), p.count()), (None, None));
    p.read(None);
    assert_eq!(p.count(), None, "the first read failed");
    p.read(Some(vec![]));
    assert_eq!(p.count(), Some(0));
    p.read(Some(vec![row(3000, 12, StopOffer::Yes)]));
    p.read(None);
    assert_eq!(p.count(), Some(1), "a later one failed: the last rows stay");
}

/// Every title of the ports starts open, fuxx's too, and stays as it was left when the popover opens again.
#[test]
fn the_titles_start_open_and_stay_folded() {
    let mut p = Ports::default();
    let own = Fold::OwnPorts;
    assert!(p.folds.is_open(own));
    p.folds.toggle(own);
    assert!(p.folds.turned(own).is_some());
    p.set_open(true);
    assert!(!p.folds.is_open(own));
    assert_eq!(p.folds.turned(own), None, "nothing slides as it opens");
}
