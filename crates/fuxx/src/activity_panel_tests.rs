use super::*;
use fuxx_term::command_name::Ending;
use fuxx_ui::theme::tokens::{MARK_MIN, contrast};
use std::time::Duration;

/// The designer's redesign: one rhythm across the panels, Activity's header the Files
/// panel's 36 (it was 42, beside a 54 repo card).
#[test]
fn the_header_is_the_panels_36() {
    assert_eq!(HEADER, 36.0);
    assert_eq!(HEADER, fuxx_ui::components::panel_kit::HEADER);
}

#[test]
fn only_the_rows_asked_for_are_built() {
    let t = |s: u64| UNIX_EPOCH + Duration::from_secs(1_000_000 + s * 60);
    let mut log = ActivityLog::default();
    for i in 0..6 {
        log.note(Some(&format!("note {i}")), t(i));
    }
    let built = std::cell::Cell::new(0);
    let some = rows_in(&log, 2..4, |_| {
        built.set(built.get() + 1);
        0
    });
    assert_eq!(built.get(), 2, "only the two rows in sight");
    assert_eq!(some, rows(&log, |_| 0)[2..4].to_vec());
    assert_eq!(some[0].text, "note 3", "newest first");
    // Past the end: what there is.
    assert_eq!(rows_in(&log, 5..9, |_| 0).len(), 1);
}

#[test]
fn rows_are_newest_first_with_local_times_details_and_tips() {
    // 14:02 UTC on some day.
    let start = 19_700 * 86_400 + 14 * 3600 + 2 * 60;
    let t = |min: u64| UNIX_EPOCH + Duration::from_secs(start + min * 60);
    let mins = |n: u64| Duration::from_secs(n * 60);
    let mut log = ActivityLog::default();
    log.status(Status::Working, mins(3), None, t(0));
    log.status(
        Status::Waiting,
        mins(7),
        Some("Proceed? (y/n)".into()),
        t(7),
    );
    log.note(Some("migrating"), t(9));
    log.status(Status::Done, mins(11), None, t(18));
    let row = |time: &str, mark, text: &str, detail: Option<&str>| ActivityRow {
        time: time.into(),
        mark,
        text: text.into(),
        detail: detail.map(String::from),
        progress: None,
        question: None,
        tip: None,
    };
    let at = |min: u64| clock_hm((start + min * 60) as i64, 0);
    assert_eq!(
        rows(&log, |_| 0),
        vec![
            row(
                &at(18),
                RowMark::Status(Status::Done),
                "Done",
                Some("Worked 11 min")
            ),
            ActivityRow {
                tip: Some("migrating".into()),
                ..row(&at(9), RowMark::Note, "migrating", Some("Note"))
            },
            ActivityRow {
                question: Some("Proceed? (y/n)".into()),
                tip: Some("Needs input\nProceed? (y/n)".into()),
                ..row(
                    &at(7),
                    RowMark::Status(Status::Waiting),
                    "Needs input",
                    None
                )
            },
            row(
                &at(0),
                RowMark::Status(Status::Working),
                "Cultivating",
                None
            ),
        ]
    );
    assert_eq!(at(18), "14:20");
    assert_eq!(at(7), "14:09");
    // The offset is the one at each entry's time (east of UTC).
    let ahead = rows(&log, |at| if at == t(18) { 3600 } else { 0 });
    assert_eq!(ahead[0].time, "15:20");
    assert_eq!(ahead[1].time, "14:11");
    // Progress: the accent's dot, its percent (the bar), its words in the tooltip.
    log.progress(Some((42, Some("build".into()))), t(20));
    assert_eq!(
        rows(&log, |_| 0)[0],
        ActivityRow {
            progress: Some(42),
            tip: Some("Progress 42% \u{b7} build".into()),
            ..row(
                &at(20),
                RowMark::Progress,
                "Progress 42% \u{b7} build",
                None
            )
        }
    );
    assert!(rows(&ActivityLog::default(), |_| 0).is_empty());
}

#[test]
fn a_command_row_is_marked_by_its_ending() {
    use fuxx_term::command_name::Finished;
    let t = |s: u64| UNIX_EPOCH + Duration::from_secs(s);
    let mut log = ActivityLog::default();
    let mut ran = |ending, secs, at| {
        let fin = Finished {
            short: Some("cargo test".into()),
            ending,
            ran: Duration::from_secs(secs),
        };
        log.command(&fin, t(at));
    };
    ran(Ending::Failed(101), 40, 0);
    ran(Ending::Stopped, 30, 1);
    ran(Ending::Done, 192, 2);
    ran(Ending::Finished, 5, 3);
    let got: Vec<_> = rows(&log, |_| 0)
        .into_iter()
        .map(|r| (r.mark, r.text, r.detail, r.tip))
        .collect();
    let row = |ending, text: &str| {
        (
            RowMark::Command(ending),
            text.to_string(),
            None,
            Some(text.to_string()),
        )
    };
    assert_eq!(
        got,
        vec![
            row(Ending::Finished, "cargo test \u{2014} Finished after 5s"),
            row(Ending::Done, "cargo test \u{2014} Done in 3m 12s"),
            row(Ending::Stopped, "cargo test \u{2014} Stopped after 30s"),
            row(
                Ending::Failed(101),
                "cargo test \u{2014} Failed (exit 101) after 40s"
            ),
        ]
    );
}

/// Part 4: a day's heading before each day's events, newest first; the day is the local one
/// at each event's time.
#[test]
fn the_timeline_groups_events_under_their_day() {
    let day = 20_768_u64; // 2026-11-11
    let at = |d: u64, h: u64| UNIX_EPOCH + Duration::from_secs(d * 86_400 + h * 3600);
    let mut log = ActivityLog::default();
    log.note(Some("old"), at(day - 1, 22));
    log.note(Some("a"), at(day, 9));
    log.note(Some("b"), at(day, 10));
    let today = day as i64;
    assert_eq!(
        timeline(&log, |_| 0, today),
        vec![
            Item::Day("Today".into()),
            Item::Event(0),
            Item::Event(1),
            Item::Day("10 Nov".into()),
            Item::Event(2),
        ]
    );
    // Three hours east of UTC, 22:00 on the 10th is already the 11th.
    assert_eq!(
        timeline(&log, |_| 3 * 3600, today),
        vec![
            Item::Day("Today".into()),
            Item::Event(0),
            Item::Event(1),
            Item::Event(2),
        ]
    );
    assert!(timeline(&ActivityLog::default(), |_| 0, today).is_empty());
}

/// The panel's words read (4.5:1) and its marks show (3:1) on what they are drawn on, in
/// every built-in theme: the card (header, events), the pill's fill (each status), the
/// question's tint.
#[test]
fn the_panel_reads_on_every_theme() {
    let mut failures = vec![];
    for (name, theme) in fuxx_ui::theme::every_theme() {
        let ui = theme.ui();
        let mut check = |what: &str, ink, fill, floor: f32| {
            let ratio = contrast(ink, fill);
            if ratio < floor {
                failures.push(format!("{name}: {what} is {ratio:.2}"));
            }
        };
        for (what, ink) in [
            ("the name, an event", ui.text),
            ("a second line, a time, a day", ui.text_faint),
        ] {
            check(&format!("{what} on the card"), ink, ui.card, TEXT_MIN);
        }
        for status in [Status::Idle, Status::Working, Status::Waiting, Status::Done] {
            let (fill, ink) = pill_inks(status, &ui);
            check(&format!("{status:?}'s pill"), ink, fill, TEXT_MIN);
        }
        check(
            "the question on its tint",
            ui.text,
            ui.waiting_tint,
            TEXT_MIN,
        );
        for mark in [
            RowMark::Status(Status::Working),
            RowMark::Status(Status::Waiting),
            RowMark::Status(Status::Done),
            RowMark::Status(Status::Idle),
            RowMark::Progress,
            RowMark::Note,
            RowMark::Command(Ending::Failed(1)),
            RowMark::Command(Ending::Stopped),
            RowMark::Command(Ending::Done),
        ] {
            check(
                &format!("{mark:?}'s dot on the card"),
                dot_ink(mark, &ui),
                ui.card,
                MARK_MIN,
            );
        }
        check("the progress bar", ui.accent, ui.card, MARK_MIN);
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}
