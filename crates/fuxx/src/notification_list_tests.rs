use super::*;
use std::time::Duration;

/// Notification `n` (terminal `sN`, raised `n` seconds after `start`).
fn entry(start: Instant, n: u64) -> Entry {
    Entry {
        terminal: Some(n),
        title: format!("ws{n}"),
        message: format!("question {n}"),
        status: Some(if n.is_multiple_of(2) {
            Status::Done
        } else {
            Status::Waiting
        }),
        failed: false,
        at: start + Duration::from_secs(n),
    }
}

fn terminals(list: &NotificationList) -> Vec<u64> {
    list.newest_first().filter_map(|e| e.terminal).collect()
}

#[test]
fn the_newest_comes_first() {
    let start = Instant::now();
    let mut list = NotificationList::default();
    assert_eq!(list.newest_first().count(), 0);
    for n in 1..=3 {
        list.push(entry(start, n));
    }
    assert_eq!(terminals(&list), [3, 2, 1]);
    // Kept as raised.
    let newest = list.newest_first().next().expect("an entry");
    assert_eq!(*newest, entry(start, 3));
}

#[test]
fn past_fifty_the_oldest_go() {
    let start = Instant::now();
    let mut list = NotificationList::default();
    for n in 1..=MAX as u64 {
        list.push(entry(start, n));
    }
    assert_eq!(terminals(&list).len(), 50);
    list.push(entry(start, 51));
    list.push(entry(start, 52));
    let shown = terminals(&list);
    assert_eq!(shown.len(), 50);
    assert_eq!(shown.first(), Some(&52));
    assert_eq!(shown.last(), Some(&3), "1 and 2 went");
}

#[test]
fn what_came_since_the_popover_opened_is_unseen() {
    let start = Instant::now();
    let mut list = NotificationList::default();
    assert_eq!(list.unseen(), 0);
    list.push(entry(start, 1));
    list.push(entry(start, 2));
    assert_eq!(list.unseen(), 2);
    list.mark_seen();
    assert_eq!(list.unseen(), 0);
    assert_eq!(terminals(&list), [2, 1], "seen ones stay listed");
    list.push(entry(start, 3));
    assert_eq!(list.unseen(), 1);
    // Never more unseen than listed: 60 raised unseen, 50 kept.
    let mut full = NotificationList::default();
    for n in 1..=60 {
        full.push(entry(start, n));
    }
    assert_eq!(full.unseen(), MAX);
}

#[test]
fn a_closed_terminals_entries_stay_but_cannot_be_clicked() {
    let start = Instant::now();
    let mut list = NotificationList::default();
    for n in [1, 2, 1, 3] {
        list.push(entry(start, n));
    }
    // s1 closed since.
    let shown: Vec<(Option<u64>, bool)> = list
        .shown(|id| id != 1)
        .into_iter()
        .map(|(e, open)| (e.terminal, open))
        .collect();
    let s = Some;
    assert_eq!(
        shown,
        [(s(3), true), (s(1), false), (s(2), true), (s(1), false)]
    );
}

/// M11q Task 8: only a command that failed is a failure; a script's never is.
#[test]
fn a_scripts_notification_is_never_failed() {
    let at = Instant::now();
    assert!(!Entry::scripted("fuxx", "Failed (exit 1) after 4s", None, |_| true, at).failed);
}

#[test]
fn a_scripts_notification_goes_to_the_terminal_it_ran_in() {
    let at = Instant::now();
    let open = |id| id == 4;
    let from_s4 = Entry::scripted("Build", "Tests passed", Some(4), open, at);
    assert_eq!(
        from_s4,
        Entry {
            terminal: Some(4),
            title: "Build".into(),
            message: "Tests passed".into(),
            status: None,
            failed: false,
            at,
        }
    );
    // From outside fuxx's terminals, or one closed since (an id never comes back): no
    // terminal to go to.
    assert_eq!(Entry::scripted("fuxx", "hi", None, open, at).terminal, None);
    assert_eq!(
        Entry::scripted("fuxx", "hi", Some(9), open, at).terminal,
        None
    );
}

#[test]
fn a_notification_with_no_terminal_is_listed_but_cannot_be_clicked() {
    let at = Instant::now();
    let mut list = NotificationList::default();
    list.push(Entry::scripted("fuxx", "deployed", None, |_| true, at));
    list.push(entry(at, 2));
    assert_eq!(list.unseen(), 2, "it counts for the dot");
    let shown: Vec<(&str, bool)> = list
        .shown(|_| true)
        .into_iter()
        .map(|(e, open)| (e.message.as_str(), open))
        .collect();
    assert_eq!(shown, [("question 2", true), ("deployed", false)]);
}
