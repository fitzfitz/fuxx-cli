use super::*;
use fuxx_term::command_name::{Ending, Finished};
use std::time::UNIX_EPOCH;

fn t(s: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(s)
}

fn st(log: &mut ActivityLog, s: Status, at: u64) {
    log.status(s, Duration::ZERO, None, t(at));
}

#[test]
fn a_status_change_is_an_entry_with_how_long_the_last_lasted() {
    let mut log = ActivityLog::default();
    log.status(
        Status::Done,
        Duration::from_secs(660),
        Some("q?".into()),
        t(5),
    );
    let e = log.newest_first().next().unwrap();
    assert_eq!(e.at, t(5));
    assert_eq!(
        e.kind,
        Kind::Status {
            status: Status::Done,
            lasted: Duration::from_secs(660),
            question: Some("q?".into())
        }
    );
}

/// Spec §1.5: an agent's error is a note in its own words, each time it happens.
#[test]
fn what_happened_is_a_note_each_time() {
    let mut log = ActivityLog::default();
    log.happened("The agent exited (code 1): boom", t(1));
    log.happened("The agent exited (code 1): boom", t(2));
    log.happened("  ", t(3));
    assert_eq!(log.len(), 2);
    let e = log.newest_first().next().unwrap();
    assert_eq!(e.kind, Kind::Note("The agent exited (code 1): boom".into()));
    assert_eq!(e.at, t(2));
}

#[test]
fn it_keeps_the_last_200() {
    let mut log = ActivityLog::default();
    for i in 0..205 {
        st(&mut log, Status::Working, i);
    }
    assert_eq!(log.len(), 200);
    assert_eq!(log.newest_first().next().unwrap().at, t(204));
    assert_eq!(log.newest_first().last().unwrap().at, t(5));
}

#[test]
fn progress_updates_in_a_row_are_one_entry() {
    let mut log = ActivityLog::default();
    log.progress(Some((10, None)), t(0));
    log.progress(Some((20, None)), t(1));
    log.progress(Some((30, None)), t(2));
    assert_eq!(log.len(), 1);
    let e = log.newest_first().next().unwrap();
    assert_eq!(e.kind, Kind::Progress(30, None));
    assert_eq!(e.at, t(2));
    log.progress(Some((40, None)), t(3));
    st(&mut log, Status::Done, 4);
    log.progress(Some((50, None)), t(5));
    assert_eq!(log.len(), 3);
}

#[test]
fn notes_skip_blank_cleared_and_repeats() {
    let mut log = ActivityLog::default();
    log.note(Some("a"), t(0));
    log.note(Some("a"), t(1));
    assert_eq!(log.len(), 1);
    log.note(Some("  "), t(2));
    log.note(None, t(3));
    assert_eq!(log.len(), 1);
    log.note(Some("b"), t(4));
    assert_eq!(log.len(), 2);
}

fn notes(log: &ActivityLog) -> Vec<String> {
    log.newest_first()
        .filter_map(|e| match &e.kind {
            Kind::Note(n) => Some(n.clone()),
            _ => None,
        })
        .collect()
}

/// "The same as the last note entry": the last note in the log, whatever came between.
#[test]
fn a_note_repeated_after_a_status_change_is_still_a_repeat() {
    let mut log = ActivityLog::default();
    log.note(Some("a"), t(0));
    st(&mut log, Status::Working, 1);
    log.note(Some("a"), t(2));
    assert_eq!(notes(&log), ["a"]);
    assert_eq!(log.len(), 2, "1 note and 1 status");
}

#[test]
fn a_note_back_after_another_is_a_new_entry() {
    let mut log = ActivityLog::default();
    log.note(Some("a"), t(0));
    log.note(Some("b"), t(1));
    log.note(Some("a"), t(2));
    assert_eq!(notes(&log), ["a", "b", "a"]);
}

#[test]
fn cleared_progress_is_not_an_entry() {
    let mut log = ActivityLog::default();
    log.progress(None, t(0));
    assert!(log.is_empty());
    log.progress(Some((5, None)), t(1));
    log.progress(None, t(2));
    assert_eq!(log.len(), 1);
}

fn fin(ending: Ending, ms: u64) -> Finished {
    Finished {
        short: Some("pnpm build".into()),
        ending,
        ran: Duration::from_millis(ms),
    }
}

#[test]
fn a_command_is_logged_when_it_ran_three_seconds_or_failed() {
    let mut log = ActivityLog::default();
    log.command(&fin(Ending::Done, 2_999), t(0));
    assert!(log.is_empty(), "2999 ms done");
    log.command(&fin(Ending::Done, 3_000), t(1));
    assert_eq!(log.len(), 1, "3 s done");
    log.command(&fin(Ending::Failed(1), 0), t(2));
    assert_eq!(log.len(), 2, "0 s failed");
    log.command(&fin(Ending::Stopped, 1_000), t(3));
    assert_eq!(log.len(), 2, "1 s stopped");
    log.command(&fin(Ending::Stopped, 30_000), t(4));
    assert_eq!(log.len(), 3, "30 s stopped");
    assert_eq!(
        log.newest_first().next().unwrap().kind,
        Kind::Command {
            name: "pnpm build".into(),
            ending: Ending::Stopped,
            ran: Duration::from_secs(30)
        }
    );
}

#[test]
fn a_commands_words() {
    let mut log = ActivityLog::default();
    log.command(&fin(Ending::Done, 192_000), t(0));
    let kind = &log.newest_first().next().unwrap().kind;
    assert_eq!(event_title(kind), "pnpm build \u{2014} Done in 3m 12s");
    assert_eq!(event_detail(kind), None);
    let none = Finished {
        short: None,
        ending: Ending::Failed(2),
        ran: Duration::from_secs(5),
    };
    log.command(&none, t(1));
    let kind = &log.newest_first().next().unwrap().kind;
    assert_eq!(
        event_title(kind),
        "command \u{2014} Failed (exit 2) after 5s"
    );
}

#[test]
fn clock_hm_is_local_24_hour() {
    assert_eq!(clock_hm(0, 0), "00:00");
    assert_eq!(clock_hm(14 * 3600 + 2 * 60, 0), "14:02");
    assert_eq!(clock_hm(23 * 3600, 3600), "00:00");
    assert_eq!(clock_hm(30 * 60, -3600), "23:30");
}

#[test]
fn lasted_label_formats() {
    let m = |n: u64| Duration::from_secs(n * 60);
    assert_eq!(lasted_label(Duration::from_secs(45)), "45 s");
    assert_eq!(lasted_label(m(11)), "11 min");
    assert_eq!(lasted_label(m(65)), "1 h 5 min");
    assert_eq!(lasted_label(m(120)), "2 h");
}

/// Part 4 (Activity A): an event's words and its faint second line.
#[test]
fn an_event_s_title_and_second_line() {
    let s = |status, mins: u64| Kind::Status {
        status,
        lasted: Duration::from_secs(mins * 60),
        question: Some("q?".into()),
    };
    assert_eq!(event_title(&s(Status::Working, 0)), "Cultivating");
    assert_eq!(event_title(&s(Status::Waiting, 0)), "Needs input");
    assert_eq!(event_title(&s(Status::Done, 11)), "Done");
    assert_eq!(event_title(&s(Status::Idle, 0)), "Idle");
    assert_eq!(
        event_title(&Kind::Progress(42, Some("build".into()))),
        "Progress 42% \u{b7} build"
    );
    assert_eq!(event_title(&Kind::Progress(42, None)), "Progress 42%");
    assert_eq!(event_title(&Kind::Note("x".into())), "x");
    // How long it worked under Done; "Note" under a note; nothing else has one (a question
    // has its box, progress its bar).
    assert_eq!(
        event_detail(&s(Status::Done, 11)).as_deref(),
        Some("Worked 11 min")
    );
    assert_eq!(
        event_detail(&Kind::Note("x".into())).as_deref(),
        Some("Note")
    );
    for kind in [
        s(Status::Working, 3),
        s(Status::Waiting, 3),
        s(Status::Idle, 3),
        Kind::Progress(5, None),
    ] {
        assert_eq!(event_detail(&kind), None, "{kind:?}");
    }
}

/// The day an event falls on, where you are, and its heading: `Today`, else the date (with
/// its year when it isn't this one).
#[test]
fn days_and_their_headings() {
    // 2026-11-11 00:30 UTC: still the 10th an hour west of UTC.
    let secs = 20_768 * 86_400 + 30 * 60;
    assert_eq!(local_day(secs, 0), 20_768);
    assert_eq!(local_day(secs, -3600), 20_767);
    assert_eq!(local_day(secs - 3600, 3600), 20_768);
    assert_eq!(civil_date(20_768), (2026, 11, 11));
    assert_eq!(civil_date(0), (1970, 1, 1));
    assert_eq!(civil_date(-1), (1969, 12, 31));
    assert_eq!(civil_date(11_016), (2000, 2, 29));
    assert_eq!(day_heading(20_768, 20_768), "Today");
    assert_eq!(day_heading(20_767, 20_768), "10 Nov");
    assert_eq!(day_heading(20_768 - 365, 20_768), "11 Nov 2025");
}
