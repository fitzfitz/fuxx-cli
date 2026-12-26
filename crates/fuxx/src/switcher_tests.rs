use super::{Needing, next_needing, next_needing_you};
use fuxx_term::status::Status;
use fuxx_workspace::model::TabId;
use std::time::{Duration, Instant};

/// A session that has been `status` for `secs` seconds.
fn at(now: Instant, status: Status, secs: u64) -> (Status, Instant) {
    (status, now - Duration::from_secs(secs))
}

#[test]
fn urgency_order() {
    let now = Instant::now();
    let sessions = [
        at(now, Status::Idle, 900),     // #1
        at(now, Status::Working, 10),   // #2
        at(now, Status::Waiting, 30),   // #3
        at(now, Status::Done, 60),      // #4
        at(now, Status::Waiting, 300),  // #5: waited longest
        at(now, Status::Done, 600),     // #6: finished longest ago
        at(now, Status::Working, 5000), // #7
        at(now, Status::Idle, 1),       // #8
    ];
    // Waiting (longest first), Done (longest first), then Working and Idle by number.
    assert_eq!(super::urgency_order(&sessions), [4, 2, 5, 3, 1, 6, 0, 7]);
    // The same age: by number.
    let tied = [at(now, Status::Waiting, 9), at(now, Status::Waiting, 9)];
    assert_eq!(super::urgency_order(&tied), [0, 1]);
    assert!(super::urgency_order(&[]).is_empty());
}

#[test]
fn a_waiting_agent_tab_is_among_what_needs_you() {
    let now = Instant::now();
    let terminals = [
        at(now, Status::Waiting, 30), // s#1
        at(now, Status::Idle, 0),     // s#2
        at(now, Status::Done, 60),    // s#3
    ];
    let ago = |secs| now - std::time::Duration::from_secs(secs);
    let agents = [
        (TabId(7), Status::Waiting, ago(90)), // waited longest
        (TabId(8), Status::Done, ago(120)),   // done: not on the way
        (TabId(9), Status::Waiting, ago(30)), // as long as s#1: after it
    ];
    let next = |c| next_needing(&terminals, &agents, c);
    // From where nothing needs you: the agent tab that waited longest.
    assert_eq!(
        next(Some(Needing::Terminal(1))),
        Some(Needing::Agent(TabId(7)))
    );
    // Then the waiting terminal, the other waiting agent tab, the done terminal, round.
    assert_eq!(
        next(Some(Needing::Agent(TabId(7)))),
        Some(Needing::Terminal(0))
    );
    assert_eq!(
        next(Some(Needing::Terminal(0))),
        Some(Needing::Agent(TabId(9)))
    );
    assert_eq!(
        next(Some(Needing::Agent(TabId(9)))),
        Some(Needing::Terminal(2))
    );
    assert_eq!(
        next(Some(Needing::Terminal(2))),
        Some(Needing::Agent(TabId(7)))
    );
    // From an agent tab that doesn't need you: the first.
    assert_eq!(
        next(Some(Needing::Agent(TabId(8)))),
        Some(Needing::Agent(TabId(7)))
    );
    // No agent tabs: as before.
    assert_eq!(
        next_needing(&terminals, &[], Some(Needing::Terminal(0))),
        Some(Needing::Terminal(2))
    );
}

#[test]
fn next_needing_you_cycles() {
    let now = Instant::now();
    let sessions = [
        at(now, Status::Working, 10), // #1
        at(now, Status::Done, 60),    // #2
        at(now, Status::Waiting, 30), // #3
        at(now, Status::Waiting, 90), // #4: waited longest
        at(now, Status::Idle, 0),     // #5
    ];
    // From a session that doesn't need you: the one that waited longest.
    assert_eq!(next_needing_you(&sessions, Some(0)), Some(3));
    assert_eq!(next_needing_you(&sessions, None), Some(3));
    // Each press the next: the other waiting one, then the done one, then round again.
    assert_eq!(next_needing_you(&sessions, Some(3)), Some(2));
    assert_eq!(next_needing_you(&sessions, Some(2)), Some(1));
    assert_eq!(next_needing_you(&sessions, Some(1)), Some(3));
    // Only one: it stays there.
    let one = [at(now, Status::Idle, 0), at(now, Status::Done, 5)];
    assert_eq!(next_needing_you(&one, Some(1)), Some(1));
    // Nothing needs you: nowhere.
    let calm = [at(now, Status::Working, 1), at(now, Status::Idle, 1)];
    assert_eq!(next_needing_you(&calm, Some(0)), None);
    assert_eq!(next_needing_you(&[], None), None);
}
