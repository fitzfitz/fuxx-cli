use std::time::Instant;

use super::*;
use crate::storage::{AgentPlaces, FuxxPlace};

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

fn agent(name: &str) -> AgentPlaces {
    AgentPlaces {
        name: name.into(),
        agents: Vec::new(),
        places: Vec::new(),
    }
}

#[test]
fn toggle_opens_and_closes() {
    let mut s = StorageState::default();
    s.start(Places {
        agents: vec![agent("Claude")],
        ..Places::default()
    });
    s.toggle(PlaceKey::Agent(0));
    assert!(s.is_open(PlaceKey::Agent(0)));
    s.toggle(PlaceKey::Agent(0));
    assert!(!s.is_open(PlaceKey::Agent(0)));
}

/// "Measure again" with an agent more: the opened row is still Claude's, wherever it moved.
#[test]
fn open_rows_follow_their_place() {
    let mut s = StorageState::default();
    s.start(Places {
        agents: vec![agent("Claude")],
        ..Places::default()
    });
    s.toggle(PlaceKey::Agent(0));
    let job = s.start(Places::default());
    s.placed(
        job,
        Places {
            agents: vec![agent("Codex"), agent("Claude")],
            ..Places::default()
        },
    );
    assert!(!s.is_open(PlaceKey::Agent(0)));
    assert!(s.is_open(PlaceKey::Agent(1)));
}

/// A new measure clears what the last Clean said.
#[test]
fn start_clears_the_last_clean() {
    let mut s = StorageState {
        freed: Some(37),
        clean_problem: Some("no".into()),
        ..StorageState::default()
    };
    s.start(Places::default());
    assert_eq!((s.freed, s.clean_problem.clone()), (None, None));
}

/// Settings closed mid-measure: kept for the next open, which measures again.
#[test]
fn a_stopped_measure_is_measured_again() {
    let mut s = StorageState::default();
    assert!(s.needs_measure(), "never measured");
    let job = s.start(Places::default());
    assert!(!s.needs_measure(), "measuring");
    s.stopped();
    assert!(s.needs_measure(), "stopped before its end");
    let job2 = s.start(Places::default());
    s.done(job2, Instant::now());
    s.stopped();
    assert!(!s.needs_measure(), "a finished measure stays");
    assert_ne!(job, job2);
}
