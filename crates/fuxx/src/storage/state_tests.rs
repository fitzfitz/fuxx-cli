use std::time::Instant;

use super::*;
use crate::storage::FuxxPlace;

fn measured(bytes: u64) -> Measured {
    Measured {
        key: PlaceKey::Fuxx(FuxxPlace::Logs),
        bytes,
        parts: Vec::new(),
        changes: Vec::new(),
    }
}

/// "Measure again" while a measure runs: the first job's late results are dropped.
#[test]
fn a_second_measure_replaces_the_first() {
    let mut s = StorageState::default();
    let first = s.start(Places::default());
    let second = s.start(Places::default());
    assert_ne!(first, second);
    s.take(first, measured(1));
    assert!(s.sizes.is_empty(), "the first job's result is dropped");
    s.take(second, measured(2));
    assert_eq!(s.sizes[&PlaceKey::Fuxx(FuxxPlace::Logs)].bytes, 2);
    assert!(s.measuring);
}

#[test]
fn done_stamps_the_time() {
    let mut s = StorageState::default();
    let job = s.start(Places::default());
    let now = Instant::now();
    s.done(job - 1, now);
    assert!(s.measuring, "an old job's end changes nothing");
    s.done(job, now);
    assert!(!s.measuring);
    assert_eq!(s.measured_at, Some(now));
}

#[test]
fn toggle_opens_and_closes() {
    let mut s = StorageState::default();
    s.toggle(PlaceKey::Agent(0));
    assert!(s.open.contains(&PlaceKey::Agent(0)));
    s.toggle(PlaceKey::Agent(0));
    assert!(s.open.is_empty());
}
