//! Which sessions an action takes, and the setting.

use std::path::PathBuf;

use crate::agent_sessions::model::{Entry, Facts, Keep, Why, takes};

const NOW: u64 = 2_000_000_000;
const MIN: u64 = 60;
const DAY: u64 = 24 * 60 * MIN;

fn entry(from_setup: bool) -> Entry {
    Entry {
        agent: "claude".into(),
        home: PathBuf::from("/h/.claude"),
        env: Vec::new(),
        id: "s1".into(),
        project: PathBuf::from("/w/my-app"),
        title: None,
        started: NOW - 100 * DAY,
        seen: NOW - 100 * DAY,
        from_setup,
    }
}

fn facts(open: bool, held: bool, used: u64) -> Facts {
    Facts { open, held, used }
}

const ALL_WHYS: [Why; 4] = [
    Why::Clean,
    Why::Sweep(Keep::Day30),
    Why::Sweep(Keep::Day90),
    Why::Ticked,
];

#[test]
fn nothing_goes_without_a_process_list() {
    for why in ALL_WHYS {
        assert!(!takes(&entry(false), None, NOW, why), "{why:?}");
        assert!(!takes(&entry(true), None, NOW, why), "{why:?}");
    }
}

#[test]
fn open_and_held_are_never_taken() {
    let old = NOW - 200 * DAY;
    for why in ALL_WHYS {
        assert!(
            !takes(&entry(false), Some(&facts(true, false, old)), NOW, why),
            "open {why:?}"
        );
        assert!(
            !takes(&entry(false), Some(&facts(false, true, old)), NOW, why),
            "held {why:?}"
        );
    }
}

#[test]
fn clean_skips_from_setup_and_the_last_hour() {
    let old = NOW - 2 * DAY;
    assert!(!takes(
        &entry(true),
        Some(&facts(false, false, old)),
        NOW,
        Why::Clean
    ));
    assert!(!takes(
        &entry(false),
        Some(&facts(false, false, NOW - 59 * MIN)),
        NOW,
        Why::Clean
    ));
    assert!(takes(
        &entry(false),
        Some(&facts(false, false, NOW - 61 * MIN)),
        NOW,
        Why::Clean
    ));
}

#[test]
fn ticked_takes_from_setup_and_recent() {
    let recent = NOW - MIN;
    assert!(takes(
        &entry(true),
        Some(&facts(false, false, recent)),
        NOW,
        Why::Ticked
    ));
    assert!(takes(
        &entry(false),
        Some(&facts(false, false, recent)),
        NOW,
        Why::Ticked
    ));
    assert!(!takes(
        &entry(true),
        Some(&facts(true, false, recent)),
        NOW,
        Why::Ticked
    ));
    assert!(!takes(
        &entry(true),
        Some(&facts(false, true, recent)),
        NOW,
        Why::Ticked
    ));
}

#[test]
fn sweep_waits_the_days() {
    let at = |days| Some(facts(false, false, NOW - days * DAY));
    assert!(!takes(
        &entry(false),
        at(400).as_ref(),
        NOW,
        Why::Sweep(Keep::Off)
    ));
    assert!(takes(
        &entry(false),
        at(31).as_ref(),
        NOW,
        Why::Sweep(Keep::Day30)
    ));
    assert!(!takes(
        &entry(false),
        at(29).as_ref(),
        NOW,
        Why::Sweep(Keep::Day30)
    ));
    assert!(!takes(
        &entry(false),
        at(89).as_ref(),
        NOW,
        Why::Sweep(Keep::Day90)
    ));
    assert!(takes(
        &entry(false),
        at(91).as_ref(),
        NOW,
        Why::Sweep(Keep::Day90)
    ));
    // From your setup: never by the timer.
    assert!(!takes(
        &entry(true),
        at(400).as_ref(),
        NOW,
        Why::Sweep(Keep::Day30)
    ));
}

#[test]
fn keep_round_trips() {
    assert_eq!(Keep::default(), Keep::Off);
    let values: Vec<&str> = Keep::ALL.iter().map(|k| k.value()).collect();
    assert_eq!(values, ["off", "30d", "90d"]);
    let labels: Vec<&str> = Keep::ALL.iter().map(|k| k.label()).collect();
    assert_eq!(labels, ["Off", "30 days", "90 days"]);
}

#[test]
fn the_first_sweep_waits_for_restored_tabs() {
    // At launch the restored tabs aren't in the window yet: a sweep then would see none open.
    assert!(crate::agent_sessions::sweep_wait() >= std::time::Duration::from_secs(30 * 60));
}
