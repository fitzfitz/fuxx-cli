use std::time::{Duration, Instant};

use fuxx_term::resources::Owner;

use super::*;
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
    assert_eq!(p.rows().len(), 1, "the chip counts them while closed");
}
