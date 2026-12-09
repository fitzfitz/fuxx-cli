use super::*;
use crate::agent_activity::{CheckWhat, Outcome};
use crate::agent_ledger::Scope;

fn state<'a>(now: Instant) -> LineState<'a> {
    LineState {
        word: "Cultivating…",
        status: Status::Working,
        question: None,
        task: None,
        running: None,
        took: None,
        now,
    }
}

fn running(now: Instant, more: usize) -> Running {
    Running {
        id: "t1".into(),
        title: "Run the full e2e suite".into(),
        started: Some(now - Duration::from_secs(31)),
        more,
    }
}

#[test]
fn working_names_the_running_action_and_its_time() {
    let now = Instant::now();
    let r = running(now, 0);
    let s = LineState {
        running: Some(&r),
        ..state(now)
    };
    assert_eq!(
        status_line(&s),
        "Cultivating… · Run the full e2e suite · 0:31"
    );
}

#[test]
fn working_with_nothing_running_is_the_word_alone() {
    assert_eq!(status_line(&state(Instant::now())), "Cultivating…");
}

#[test]
fn parallel_actions_say_plus_more() {
    let now = Instant::now();
    let r = running(now, 2);
    let s = LineState {
        running: Some(&r),
        ..state(now)
    };
    assert_eq!(
        status_line(&s),
        "Cultivating… · Run the full e2e suite · 0:31 · +2 more"
    );
}

/// The review of chores 17–22 (finding 3): only the action gives way ("…"); the word before
/// it and the time and "+N more" after it stay.
#[test]
fn the_line_splits_round_its_action() {
    let now = Instant::now();
    let r = running(now, 2);
    let s = LineState {
        running: Some(&r),
        task: Some((5, 6)),
        ..state(now)
    };
    assert_eq!(
        line_parts(&s),
        LineParts {
            lead: "Task 5/6 · Cultivating…".into(),
            action: Some("Run the full e2e suite".into()),
            tail: Some("0:31 · +2 more".into()),
        }
    );
    let asking = LineState {
        status: Status::Waiting,
        question: Some("Allow Bash?"),
        ..state(now)
    };
    assert_eq!(
        line_parts(&asking),
        LineParts {
            lead: "Waiting for you".into(),
            action: Some("Allow Bash?".into()),
            tail: None,
        }
    );
    let done = LineState {
        status: Status::Done,
        took: Some(Duration::from_secs(42)),
        ..state(now)
    };
    assert_eq!(line_parts(&done).joined(), "Done · 0:42");
    assert_eq!(line_parts(&s).joined(), status_line(&s));
}

#[test]
fn a_plan_leads_with_the_task() {
    let now = Instant::now();
    let r = running(now, 0);
    let s = LineState {
        running: Some(&r),
        task: Some((5, 6)),
        ..state(now)
    };
    assert_eq!(
        status_line(&s),
        "Task 5/6 · Cultivating… · Run the full e2e suite · 0:31"
    );
}

#[test]
fn waiting_says_waiting_for_you() {
    let s = LineState {
        status: Status::Waiting,
        question: Some("Allow Bash?"),
        ..state(Instant::now())
    };
    assert_eq!(status_line(&s), "Waiting for you · Allow Bash?");
    let bare = LineState {
        question: None,
        ..s
    };
    assert_eq!(status_line(&bare), "Waiting for you");
}

/// A permission's command or a call's title may run over lines (a heredoc): the line keeps
/// its first (the review's finding 11).
#[test]
fn multi_line_words_keep_their_first_line() {
    let s = LineState {
        status: Status::Waiting,
        question: Some("Claude wants to run: cat <<EOF\nhello\nEOF"),
        ..state(Instant::now())
    };
    assert_eq!(
        status_line(&s),
        "Waiting for you · Claude wants to run: cat <<EOF"
    );
    let now = Instant::now();
    let r = Running {
        title: "Run a script\nwith two lines".into(),
        started: None,
        ..running(now, 0)
    };
    let s = LineState {
        running: Some(&r),
        ..state(now)
    };
    assert_eq!(status_line(&s), "Cultivating… · Run a script");
}

#[test]
fn done_says_done_and_the_time() {
    let s = LineState {
        status: Status::Done,
        took: Some(Duration::from_secs(42)),
        ..state(Instant::now())
    };
    assert_eq!(status_line(&s), "Done · 0:42");
    let untimed = LineState { took: None, ..s };
    assert_eq!(status_line(&untimed), "Done");
}

fn ledger(changed: usize, runs: &[Outcome], checking: bool) -> Ledger {
    Ledger {
        running: None,
        changed: (0..changed)
            .map(|n| crate::agent_ledger::Changed {
                path: format!("/tmp/fx/code/my-app/src/f{n}.rs").into(),
                plus: None,
                minus: None,
            })
            .collect(),
        scripted: Vec::new(),
        read: Vec::new(),
        checks: Vec::new(),
        scopes: if runs.is_empty() {
            Vec::new()
        } else {
            vec![Scope {
                what: CheckWhat::Tests,
                scope: "cargo test".into(),
                runs: runs.iter().map(|o| (o.clone(), false)).collect(),
            }]
        },
        passed: 0,
        total: 0,
        failing: None,
        checking,
    }
}

const ROOT: &str = "/tmp/fx/code/my-app";

fn chips_in(ledger: &Ledger) -> Vec<Chip> {
    chips(ledger, &[ROOT.into()])
}

/// Chore 36: a file outside the tab's folder (an agent's log in /tmp) isn't counted; with
/// only such files changed there is no changed chip.
#[test]
fn files_outside_the_project_are_not_counted() {
    let outside = |path: &str| crate::agent_ledger::Changed {
        path: path.into(),
        plus: None,
        minus: None,
    };
    let mut l = ledger(1, &[], false);
    l.changed.push(outside("/tmp/fx/logs/run.log"));
    l.changed.push(outside("/tmp/fx/code/my-app-old/x.rs"));
    assert_eq!(
        chips_in(&l),
        [chip(ChipKind::Changed, ChipState::Quiet, "1 changed")]
    );
    l.changed.remove(0);
    assert!(chips_in(&l).is_empty(), "only outside: {:?}", chips_in(&l));
}

fn chip(kind: ChipKind, state: ChipState, text: &str) -> Chip {
    Chip {
        kind,
        state,
        text: text.into(),
    }
}

/// Chore 22: the counts are chips on the row's right, as soon as there is something to say.
#[test]
fn chips_say_changed_and_how_the_checks_stand() {
    let passed = Outcome::Passed { n: Some(2) };
    assert_eq!(
        chips_in(&ledger(4, std::slice::from_ref(&passed), false)),
        [
            chip(ChipKind::Changed, ChipState::Quiet, "4 changed"),
            chip(ChipKind::Checks, ChipState::Passed, "checks"),
        ]
    );
    assert!(chips_in(&ledger(0, &[], false)).is_empty(), "nothing yet");
    assert_eq!(
        chips_in(&ledger(0, &[], true)),
        [chip(ChipKind::Checks, ChipState::Running, "checks")],
        "a check running, none finished yet"
    );
    assert_eq!(
        chips_in(&ledger(1, std::slice::from_ref(&passed), true))[1],
        chip(ChipKind::Checks, ChipState::Running, "checks"),
        "running again"
    );
    assert_eq!(
        chips_in(&ledger(0, &[Outcome::Unknown], false)),
        [chip(ChipKind::Checks, ChipState::Ran, "checks")]
    );
    let mut failing = ledger(0, &[Outcome::Unknown], false);
    failing.failing = Some(CheckWhat::Build);
    assert_eq!(
        chips_in(&failing),
        [chip(ChipKind::Checks, ChipState::Failed, "build")]
    );
}
