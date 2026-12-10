use super::*;
use crate::cli;
use std::time::Duration;

const S4: EventSession = EventSession {
    subject: Subject::Terminal(4),
    number: Some(2),
    name: "api",
};

#[test]
fn event_shapes() {
    let ts = 43_263_000u64;
    let session = json!({"id": "s4", "number": 2, "name": "api"});
    let cases = [
        (
            event_json(&Event::Opened, Some(&S4), ts),
            json!({"event": "session.opened", "session": session, "ts": ts}),
        ),
        (
            event_json(&Event::Closed, Some(&S4), ts),
            json!({"event": "session.closed", "session": session, "ts": ts}),
        ),
        (
            event_json(
                &Event::StatusChanged {
                    from: Status::Working,
                    to: Status::Waiting,
                },
                Some(&S4),
                ts,
            ),
            json!({"event": "status.changed", "session": session, "from": "working", "to": "waiting", "ts": ts}),
        ),
        (
            event_json(
                &Event::TitleChanged {
                    title: Some("claude"),
                },
                Some(&S4),
                ts,
            ),
            json!({"event": "title.changed", "session": session, "title": "claude", "ts": ts}),
        ),
        (
            event_json(&Event::TitleChanged { title: None }, Some(&S4), ts),
            json!({"event": "title.changed", "session": session, "title": null, "ts": ts}),
        ),
        (
            event_json(&Event::Renamed { name: "api" }, Some(&S4), ts),
            json!({"event": "session.renamed", "session": session, "name": "api", "ts": ts}),
        ),
        (
            event_json(&Event::FocusChanged, Some(&S4), ts),
            json!({"event": "focus.changed", "session": session, "ts": ts}),
        ),
        (
            event_json(
                &Event::Notification {
                    title: "build",
                    body: "done",
                },
                None,
                ts,
            ),
            json!({"event": "notification", "title": "build", "body": "done", "ts": ts}),
        ),
    ];
    for (got, want) in cases {
        assert_eq!(got, want);
    }
}

#[test]
fn subjects_print_as_ids() {
    assert_eq!(Subject::Agent(2).to_string(), "a2");
    assert_eq!(Subject::Terminal(2).to_string(), "s2");
}

#[test]
fn an_event_about_an_agent_tab_names_it_by_its_id() {
    // An agent tab has no `#N` (that targets a terminal): its event has no number.
    let about = EventSession {
        subject: Subject::Agent(1),
        number: None,
        name: "Fix the build",
    };
    let line = event_json(
        &Event::StatusChanged {
            from: Status::Working,
            to: Status::Waiting,
        },
        Some(&about),
        7,
    );
    assert_eq!(
        line["session"],
        json!({"id": "a1", "name": "Fix the build"})
    );
}

#[test]
fn wait_any_sees_agent_waiting() {
    let now = Instant::now();
    let mut screen = no_screen();
    let start = [(s(1), Status::Working)];
    let mut w = wait(Watch::Any, WaitFor::Status(Status::Waiting), &start);
    assert_eq!(w.outcome(now, &start, &[], &mut screen), None);
    let later = [(s(1), Status::Working), (a(1), Status::Waiting)];
    assert_eq!(
        w.outcome(now, &later, &[], &mut screen),
        Some(Outcome::Met(a(1)))
    );
    assert_eq!(wait_reply(Outcome::Met(a(1))), Ok(json!({"id": "a1"})));
}

#[test]
fn a_closed_agent_tab_meets_exit_and_ends_its_status_wait() {
    let now = Instant::now();
    let mut screen = no_screen();
    let open = [(s(1), Status::Idle), (a(2), Status::Working)];
    let mut exit = wait(Watch::One(a(2)), WaitFor::Exit, &open);
    assert_eq!(
        exit.outcome(now, &[(s(1), Status::Idle)], &[a(2)], &mut screen),
        Some(Outcome::Met(a(2)))
    );
    let mut done = wait(Watch::One(a(2)), WaitFor::Status(Status::Done), &open);
    assert_eq!(
        done.outcome(now, &[(s(1), Status::Idle)], &[a(2)], &mut screen),
        Some(Outcome::Closed(a(2)))
    );
    let closed = wait_reply(Outcome::Closed(a(2))).unwrap_err();
    assert!(closed.message.starts_with("a2 "), "{}", closed.message);
    // Terminal s2 and agent tab a2 are different subjects.
    let mut other = wait(Watch::One(s(2)), WaitFor::Exit, &[(s(2), Status::Idle)]);
    assert_eq!(
        other.outcome(now, &[(s(2), Status::Idle)], &[a(2)], &mut screen),
        None
    );
}

#[test]
fn events_print_as_the_cli_expects() {
    let line = |e: Event, s: Option<&EventSession>| {
        cli::render("events", &event_json(&e, s, 43_263_000), false)
    };
    let status = line(
        Event::StatusChanged {
            from: Status::Working,
            to: Status::Waiting,
        },
        Some(&S4),
    );
    assert!(
        status.ends_with("  s4 #2 api  working → waiting"),
        "{status}"
    );
    let opened = line(Event::Opened, Some(&S4));
    assert!(opened.ends_with("  s4 #2 api  session.opened"), "{opened}");
    let note = line(
        Event::Notification {
            title: "build",
            body: "done",
        },
        None,
    );
    assert!(note.ends_with("  notification build: done"), "{note}");
}

fn s(id: u64) -> Subject {
    Subject::Terminal(id)
}

fn a(id: u64) -> Subject {
    Subject::Agent(id)
}

fn at(base: Instant, ms: u64) -> Instant {
    base + Duration::from_millis(ms)
}

fn no_screen() -> impl FnMut(Subject) -> String {
    |id| panic!("screen of {id} read for a non-text wait")
}

fn wait(watch: Watch, cond: WaitFor, sessions: &[(Subject, Status)]) -> Wait<()> {
    Wait::new((), Some(1), watch, cond, sessions, None, &mut no_screen())
}

/// A text wait started while every session showed `start`.
fn text_wait(watch: Watch, text: &str, sessions: &[(Subject, Status)], start: &str) -> Wait<()> {
    let mut screen = |_| start.to_string();
    Wait::new(
        (),
        Some(1),
        watch,
        WaitFor::Text(text.into()),
        sessions,
        None,
        &mut screen,
    )
}

#[test]
fn new_occurrences_count_only_text_that_wasnt_there() {
    // Nothing new: the same lines, or more lines without it.
    assert_eq!(new_occurrences("x PASS\ny", "x PASS\ny", "PASS"), 0);
    assert_eq!(new_occurrences("x PASS\ny", "x PASS\ny\nz", "PASS"), 0);
    // A second one.
    assert_eq!(
        new_occurrences("PASS\n$ again", "PASS\n$ again\nPASS", "PASS"),
        1
    );
    // Appended to a line already there (e.g. `Building... PASS`).
    assert_eq!(
        new_occurrences("a\nBuilding...", "a\nBuilding... PASS", "PASS"),
        1
    );
    // The old one scrolled off the top in the same pass a new one appeared.
    assert_eq!(new_occurrences("a\nPASS\nb\nc", "b\nc\nd\nPASS", "PASS"), 1);
    // Erased (a cleared screen, a redrawn prompt) isn't new, and what follows is.
    assert_eq!(new_occurrences("PASS\n$ clear", "$", "PASS"), 0);
    assert_eq!(new_occurrences("$", "$\nPASS", "PASS"), 1);
    // Nothing lines up (a screenful of new output, or a new session): all of it is new.
    assert_eq!(new_occurrences("a\nb", "PASS\nc\nPASS", "PASS"), 2);
    assert_eq!(new_occurrences("", "PASS", "PASS"), 1);
    assert_eq!(new_occurrences("", "", "PASS"), 0);
}

#[test]
fn text_on_screen_when_the_wait_starts_doesnt_count() {
    // `fuxx send s4 "make test && echo ALLDONE" --enter; fuxx wait s4 --text ALLDONE`:
    // the echoed command line already holds the text.
    let now = Instant::now();
    let open = [(s(4), Status::Idle)];
    let start = "ALLDONE (an earlier run)\n$ make test && echo ALLDONE";
    let mut w = text_wait(Watch::One(s(4)), "ALLDONE", &open, start);
    let mut screen = |_| start.to_string();
    assert_eq!(w.outcome(now, &open, &[], &mut screen), None);
    let mut screen = |_| format!("{start}\nrunning 3 tests");
    assert_eq!(w.outcome(now, &open, &[], &mut screen), None);
    let mut screen = |_| format!("{start}\nrunning 3 tests\nALLDONE");
    assert_eq!(
        w.outcome(now, &open, &[], &mut screen),
        Some(Outcome::Met(s(4)))
    );
}

#[test]
fn any_text_wait_counts_from_each_sessions_start() {
    let now = Instant::now();
    let start = [(s(1), Status::Idle), (s(4), Status::Idle)];
    let mut w = text_wait(Watch::Any, "PASS", &start, "old PASS");
    let mut screen = |_| "old PASS".to_string();
    assert_eq!(w.outcome(now, &start, &[], &mut screen), None);
    // s7 opened after the wait began: everything on it is new.
    let later = [
        (s(1), Status::Idle),
        (s(4), Status::Idle),
        (s(7), Status::Idle),
    ];
    assert_eq!(
        w.outcome(now, &later, &[], &mut screen),
        Some(Outcome::Met(s(7)))
    );
}

#[test]
fn one_session_waits_for_its_status() {
    let now = Instant::now();
    let mut w = wait(
        Watch::One(s(4)),
        WaitFor::Status(Status::Waiting),
        &[(s(4), Status::Working)],
    );
    let mut screen = no_screen();
    assert_eq!(
        w.outcome(now, &[(s(4), Status::Working)], &[], &mut screen),
        None
    );
    // Another session waiting doesn't count.
    assert_eq!(
        w.outcome(
            now,
            &[(s(1), Status::Waiting), (s(4), Status::Done)],
            &[],
            &mut screen
        ),
        None
    );
    assert_eq!(
        w.outcome(now, &[(s(4), Status::Waiting)], &[], &mut screen),
        Some(Outcome::Met(s(4)))
    );
}

#[test]
fn change_compares_with_the_status_at_the_start() {
    let now = Instant::now();
    let mut screen = no_screen();
    let mut w = wait(
        Watch::One(s(4)),
        WaitFor::Change,
        &[(s(4), Status::Working)],
    );
    assert_eq!(
        w.outcome(now, &[(s(4), Status::Working)], &[], &mut screen),
        None
    );
    assert_eq!(
        w.outcome(now, &[(s(4), Status::Done)], &[], &mut screen),
        Some(Outcome::Met(s(4)))
    );
    // Closing is a change too.
    let mut w = wait(
        Watch::One(s(4)),
        WaitFor::Change,
        &[(s(4), Status::Working)],
    );
    assert_eq!(
        w.outcome(now, &[], &[s(4)], &mut screen),
        Some(Outcome::Met(s(4)))
    );
}

#[test]
fn a_closed_session_meets_exit_and_ends_other_waits() {
    let now = Instant::now();
    let mut screen = no_screen();
    let open = [(s(4), Status::Idle), (s(5), Status::Idle)];
    let mut exit = wait(Watch::One(s(4)), WaitFor::Exit, &open);
    assert_eq!(exit.outcome(now, &open, &[], &mut screen), None);
    assert_eq!(
        exit.outcome(now, &[(s(4), Status::Idle)], &[s(5)], &mut screen),
        None
    );
    assert_eq!(
        exit.outcome(now, &[(s(5), Status::Idle)], &[s(4)], &mut screen),
        Some(Outcome::Met(s(4)))
    );
    let mut status = wait(Watch::One(s(4)), WaitFor::Status(Status::Done), &open);
    assert_eq!(
        status.outcome(now, &[(s(5), Status::Idle)], &[s(4)], &mut screen),
        Some(Outcome::Closed(s(4)))
    );
    // Gone without being reported closed (never, but not forever pending either).
    let mut status = wait(Watch::One(s(4)), WaitFor::Status(Status::Done), &open);
    assert_eq!(
        status.outcome(now, &[(s(5), Status::Idle)], &[], &mut screen),
        Some(Outcome::Closed(s(4)))
    );
}

#[test]
fn any_is_met_by_the_first_session_in_sidebar_order() {
    let now = Instant::now();
    let mut screen = no_screen();
    let start = [(s(1), Status::Working), (s(4), Status::Working)];
    let mut w = wait(Watch::Any, WaitFor::Status(Status::Done), &start);
    assert_eq!(w.outcome(now, &start, &[], &mut screen), None);
    assert_eq!(
        w.outcome(
            now,
            &[(s(4), Status::Done), (s(1), Status::Done)],
            &[],
            &mut screen
        ),
        Some(Outcome::Met(s(4)))
    );
    // `exit`: any session closing, named in the reply.
    let mut w = wait(Watch::Any, WaitFor::Exit, &start);
    assert_eq!(w.outcome(now, &start, &[], &mut screen), None);
    assert_eq!(
        w.outcome(now, &[(s(1), Status::Working)], &[s(4)], &mut screen),
        Some(Outcome::Met(s(4)))
    );
    // A status wait isn't met by a session closing.
    let mut w = wait(Watch::Any, WaitFor::Status(Status::Done), &start);
    assert_eq!(
        w.outcome(now, &[(s(1), Status::Working)], &[s(4)], &mut screen),
        None
    );
}

#[test]
fn any_change_counts_new_sessions_from_idle() {
    let now = Instant::now();
    let mut screen = no_screen();
    let mut w = wait(Watch::Any, WaitFor::Change, &[(s(1), Status::Working)]);
    // s7 opened after the wait began: every session opens idle, so idle is no change...
    let later = [(s(1), Status::Working), (s(7), Status::Idle)];
    assert_eq!(w.outcome(now, &later, &[], &mut screen), None);
    assert_eq!(
        w.outcome(
            now,
            &[(s(1), Status::Working), (s(7), Status::Working)],
            &[],
            &mut screen
        ),
        Some(Outcome::Met(s(7)))
    );
    // ...and one first seen already working has changed (from idle), even unseen at idle.
    let mut w = wait(Watch::Any, WaitFor::Change, &[(s(1), Status::Working)]);
    assert_eq!(
        w.outcome(
            now,
            &[(s(1), Status::Working), (s(8), Status::Working)],
            &[],
            &mut screen
        ),
        Some(Outcome::Met(s(8)))
    );
}

#[test]
fn a_closing_session_gets_a_last_look() {
    // Checked just before removal: the closing session is still in `sessions`, and in
    // `closed`. PASS printed and the shell exited within one tick still meets the wait.
    let now = Instant::now();
    let mut screen = |id: Subject| {
        if id == s(4) {
            "$ make test\ntests PASS".to_string()
        } else {
            String::new()
        }
    };
    let open = [(s(1), Status::Idle), (s(4), Status::Done)];
    let mut text = text_wait(Watch::One(s(4)), "PASS", &open, "$ make test");
    assert_eq!(
        text.outcome(now, &open, &[s(4)], &mut screen),
        Some(Outcome::Met(s(4)))
    );
    let mut done = wait(Watch::One(s(4)), WaitFor::Status(Status::Done), &open);
    assert_eq!(
        done.outcome(now, &open, &[s(4)], &mut screen),
        Some(Outcome::Met(s(4)))
    );
    let mut any = text_wait(Watch::Any, "PASS", &open, "$ make test");
    assert_eq!(
        any.outcome(now, &open, &[s(4)], &mut screen),
        Some(Outcome::Met(s(4)))
    );
    // Not on its last screen either: closed.
    let mut fail = text_wait(Watch::One(s(4)), "FAIL", &open, "$ make test");
    assert_eq!(
        fail.outcome(now, &open, &[s(4)], &mut screen),
        Some(Outcome::Closed(s(4)))
    );
}

#[test]
fn text_waits_read_the_screen() {
    let now = Instant::now();
    let mut reads = Vec::new();
    let mut screen = |id: Subject| {
        reads.push(id);
        if id == s(4) {
            "tests PASS".to_string()
        } else {
            String::new()
        }
    };
    let open = [(s(1), Status::Idle), (s(4), Status::Idle)];
    let mut one = text_wait(Watch::One(s(1)), "PASS", &open, "");
    assert_eq!(one.outcome(now, &open, &[], &mut screen), None);
    let mut any = text_wait(Watch::Any, "PASS", &open, "");
    assert_eq!(
        any.outcome(now, &open, &[], &mut screen),
        Some(Outcome::Met(s(4)))
    );
    assert_eq!(reads, vec![s(1), s(1), s(4)]);
}

#[test]
fn deadlines() {
    let base = Instant::now();
    let mut screen = no_screen();
    let open = [(s(4), Status::Working)];
    let mut w = Wait::new(
        (),
        None,
        Watch::One(s(4)),
        WaitFor::Status(Status::Done),
        &open,
        Some(at(base, 1000)),
        &mut no_screen(),
    );
    assert_eq!(w.outcome(at(base, 999), &open, &[], &mut screen), None);
    // Met beats the deadline in the same pass.
    assert_eq!(
        w.outcome(at(base, 1000), &[(s(4), Status::Done)], &[], &mut screen),
        Some(Outcome::Met(s(4)))
    );
    assert_eq!(
        w.outcome(at(base, 1000), &open, &[], &mut screen),
        Some(Outcome::TimedOut)
    );
    // No deadline: never times out.
    let mut w = wait(Watch::One(s(4)), WaitFor::Status(Status::Done), &open);
    assert_eq!(
        w.outcome(at(base, 86_400_000), &open, &[], &mut screen),
        None
    );
}

#[test]
fn replies() {
    assert_eq!(wait_reply(Outcome::Met(s(4))), Ok(json!({"id": "s4"})));
    assert_eq!(
        cli::render("wait", &wait_reply(Outcome::Met(s(4))).unwrap(), false),
        "s4"
    );
    assert_eq!(wait_reply(Outcome::TimedOut).unwrap_err().code, "timeout");
    let closed = wait_reply(Outcome::Closed(s(4))).unwrap_err();
    assert_eq!(closed.code, "not_found");
    assert!(closed.message.contains("s4"), "{}", closed.message);
}

#[test]
fn table_drops_gone_clients_and_takes_out_finished_waits() {
    let now = Instant::now();
    let open = [(s(1), Status::Working), (s(4), Status::Working)];
    let mut table = WaitTable::new();
    // conn = (name, gone)
    for (conn, watch) in [
        (("done", false), Watch::One(s(4))),
        (("pending", false), Watch::One(s(1))),
        (("gone", true), Watch::One(s(4))),
    ] {
        table.push(Wait::new(
            conn,
            None,
            watch,
            WaitFor::Status(Status::Done),
            &open,
            None,
            &mut no_screen(),
        ));
    }
    let finished = table.check(
        now,
        &[(s(1), Status::Working), (s(4), Status::Done)],
        &[],
        no_screen(),
        |c: &(&str, bool)| c.1,
    );
    let names: Vec<_> = finished.iter().map(|(w, o)| (w.conn.0, *o)).collect();
    assert_eq!(names, vec![("done", Outcome::Met(s(4)))]);
    assert!(!table.is_empty());
    let finished = table.check(now, &[(s(1), Status::Done)], &[s(4)], no_screen(), |c| c.1);
    assert_eq!(finished.len(), 1);
    assert!(table.is_empty());
}

#[test]
fn table_reads_each_screen_once_per_pass() {
    let now = Instant::now();
    let open = [(s(4), Status::Idle)];
    let mut table = WaitTable::new();
    for text in ["PASS", "FAIL"] {
        table.push(text_wait(Watch::One(s(4)), text, &open, ""));
    }
    let mut reads = 0;
    let finished = table.check(
        now,
        &open,
        &[],
        |_| {
            reads += 1;
            "all PASS".to_string()
        },
        |_| false,
    );
    assert_eq!(reads, 1);
    assert_eq!(finished.len(), 1);
}

/// Pins the scripting socket's reply and event lines (Arch 2a): they must not change when the protocol
/// moves into its own crate.
#[test]
fn replies_and_events_json_are_unchanged() {
    use crate::api::{ApiError, reply};
    let mut lines = vec![
        reply(Some(7), Ok(json!({ "ok": true }))),
        reply(None, Err(ApiError::not_found("no session s9"))),
    ];
    let events = [
        Event::Opened,
        Event::Closed,
        Event::StatusChanged {
            from: Status::Working,
            to: Status::Waiting,
        },
        Event::TitleChanged { title: Some("t") },
        Event::TitleChanged { title: None },
        Event::Renamed { name: "n" },
        Event::FocusChanged,
        Event::Notification {
            title: "a",
            body: "b",
        },
    ];
    let terminal = EventSession {
        subject: Subject::Terminal(2),
        number: Some(1),
        name: "zsh",
    };
    let agent = EventSession {
        subject: Subject::Agent(3),
        number: None,
        name: "claude",
    };
    for event in &events {
        for session in [None, Some(&terminal), Some(&agent)] {
            lines.push(event_json(event, session, 1).to_string());
        }
    }
    insta::with_settings!({ prepend_module_to_snapshot => false }, {
        insta::assert_snapshot!("replies_and_events_json", lines.join("\n"));
    });
}
