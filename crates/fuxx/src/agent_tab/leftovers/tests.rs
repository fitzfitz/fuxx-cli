use std::collections::HashMap;
use std::time::{Duration, Instant};

use fuxx_agent::agent_shells::{Shell, Shells, Tone};
use fuxx_agent::providers::ShellEnd;
use fuxx_term::procs::{Proc, parse_ps};

use super::super::idle::{Busy, Left};
use super::*;

const CLEAR: Busy = Busy {
    turn: false,
    waiting: false,
    lanes: false,
    tools: false,
    shells: false,
    queued: false,
    held_shared: false,
    starting: false,
};

/// The dev server a turn left: a tool's shell, npm in it, node under that; the agent is 10.
fn tree() -> Vec<Proc> {
    parse_ps(
        "10 1 10 0 S claude\n\
         20 10 20 0 S /bin/zsh -c eval 'npm run dev'\n\
         21 20 20 0 S npm run dev\n\
         22 21 20 0 S node vite.js\n",
    )
}

fn work(pids: &[u32]) -> Left {
    Left {
        work: pids.to_vec(),
        helpers: Vec::new(),
    }
}

fn no_ages() -> HashMap<u32, Duration> {
    HashMap::new()
}

/// Two reads in a row that saw `left`.
fn seen_twice(left: &Left) -> Leftovers {
    let now = Instant::now();
    let mut l = Leftovers::default();
    l.note(left, &tree(), &no_ages(), now);
    l.note(left, &tree(), &no_ages(), now);
    l
}

#[test]
fn a_process_seen_once_is_not_shown() {
    let now = Instant::now();
    let mut l = Leftovers::default();
    let left = work(&[20, 21, 22]);
    let ages = [(20, Duration::from_secs(90))].into();
    assert!(
        !l.note(&left, &tree(), &ages, now),
        "a hook ending with the turn"
    );
    assert!(l.rows().is_empty());
    assert!(l.note(&left, &tree(), &ages, now));
    assert_eq!(l.rows().len(), 1);
    assert_eq!(l.rows()[0].started, now - Duration::from_secs(90));
    // The same again is no news, and its time doesn't jump.
    let later = now + Duration::from_secs(5);
    assert!(!l.note(&left, &tree(), &no_ages(), later));
    assert_eq!(l.rows()[0].started, now - Duration::from_secs(90));
}

#[test]
fn one_row_for_a_whole_tree() {
    let l = seen_twice(&work(&[20, 21, 22]));
    let rows: Vec<_> = l.rows().iter().map(|r| (r.pid, &*r.command)).collect();
    assert_eq!(rows, [(20, "npm run dev")]);
    // A shell alone is its own command.
    let l = seen_twice(&work(&[20]));
    assert_eq!(l.rows()[0].command, "/bin/zsh -c eval 'npm run dev'");
}

#[test]
fn a_process_that_ended_leaves_its_row() {
    let mut l = seen_twice(&work(&[20, 21, 22]));
    assert!(l.note(&work(&[]), &tree(), &no_ages(), Instant::now()));
    assert!(l.rows().is_empty());
}

#[test]
fn a_leftover_waits_for_the_listed_shells() {
    assert_eq!(still_running(&CLEAR, 2, 1), 2);
    assert_eq!(still_running(&CLEAR, 0, 1), 1);
    assert_eq!(still_running(&CLEAR, 0, 0), 0);
}

/// Seen live (2026-12-28): the server's shell had ended, and its process, read seconds before, showed as "Also
/// running" until the next read.
#[test]
fn an_ended_shells_own_process_is_no_leftover() {
    let left = work(&[20, 21, 22]);
    let mut l = Leftovers::default();
    assert!(!l.listed(1));
    l.note(&left, &tree(), &no_ages(), Instant::now());
    l.note(&left, &tree(), &no_ages(), Instant::now());
    assert!(!l.listed(1), "it still runs");
    assert_eq!(l.rows().len(), 1);
    assert!(l.listed(0), "it ended: read again");
    assert!(l.rows().is_empty());
    l.note(&left, &tree(), &no_ages(), Instant::now());
    assert!(l.rows().is_empty(), "a read from before its end");
    l.note(&left, &tree(), &no_ages(), Instant::now());
    assert_eq!(l.rows().len(), 1, "something of it does run on");
}

/// A listed server runs for hours: its processes are read again only for an open popover, or once it ended.
#[test]
fn a_listed_shell_needs_no_reading() {
    assert!(read_again(true, 0, false), "a leftover runs");
    assert!(!read_again(true, 1, false), "the list says what runs");
    assert!(read_again(true, 1, true) && read_again(false, 0, true));
    assert!(!read_again(false, 0, false));
}

#[test]
fn nothing_is_counted_during_a_turn() {
    let each: [fn(&mut Busy); 3] = [|b| b.turn = true, |b| b.waiting = true, |b| b.lanes = true];
    for (i, set) in each.iter().enumerate() {
        let mut busy = CLEAR;
        set(&mut busy);
        assert_eq!(still_running(&busy, 1, 1), 0, "field {i}");
    }
}

#[test]
fn the_git_monitor_is_never_counted() {
    let left = Left {
        work: Vec::new(),
        helpers: vec!["Git file monitor"],
    };
    let l = seen_twice(&left);
    assert_eq!(l.helpers(), ["Git file monitor"]);
    assert_eq!(still_running(&CLEAR, 0, l.rows().len()), 0);
    assert!(pill(&Shells::default(), l.rows().len()).is_none());
}

fn shell(id: &str) -> Shell {
    Shell {
        id: id.into(),
        call: format!("call-{id}"),
        description: String::new(),
        command: String::new(),
        output: None,
        started: Instant::now(),
        ended: None,
        stop: true,
        pid: None,
        last_line: None,
    }
}

#[test]
fn the_pill_counts_a_leftover() {
    let mut shells = Shells::default();
    assert_eq!(pill(&shells, 1), Some(("0/1".to_string(), Tone::Running)));
    shells.start(shell("a"));
    assert_eq!(pill(&shells, 0), Some(("0/1".to_string(), Tone::Running)));
    shells.end("a", ShellEnd::Done, None, Instant::now());
    assert_eq!(pill(&shells, 0), Some((String::new(), Tone::Done)));
    assert_eq!(pill(&shells, 1), Some(("1/2".to_string(), Tone::Running)));
    // A failure you haven't looked at stays red.
    shells.start(shell("b"));
    shells.end("b", ShellEnd::Failed, None, Instant::now());
    let red = ("2/3 \u{2715}".to_string(), Tone::Failed);
    assert_eq!(pill(&shells, 1), Some(red));
}

#[test]
fn cleared_leftovers_are_seen_anew() {
    let mut l = seen_twice(&work(&[20]));
    l.clear();
    assert!(l.rows().is_empty() && l.helpers().is_empty());
    assert!(!l.note(&work(&[20]), &tree(), &no_ages(), Instant::now()));
    assert!(l.rows().is_empty(), "two reads again");
}
