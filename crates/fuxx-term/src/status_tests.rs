use super::*;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// A tracker where the user typed at `t0` (so output counts once past the echo window).
fn typed_at(t0: Instant) -> StatusTracker {
    let mut t = StatusTracker::new();
    t.on_input(t0);
    t
}

#[test]
fn waiting_line_returns_the_matching_line() {
    let tail = "building…\n  Do you want to overwrite foo.txt? (y/n)  \nmore";
    assert_eq!(
        waiting_line(tail).as_deref(),
        Some("Do you want to overwrite foo.txt? (y/n)")
    );
    assert_eq!(waiting_line("all quiet\nnothing here"), None);
    // Control characters go; the line is capped at 120 chars.
    assert_eq!(
        waiting_line("\x1b]0;x\x07Proceed? [y/n]\x1b[2J").as_deref(),
        Some("]0;xProceed? [y/n][2J")
    );
    let long = format!("{} (y/n)", "a".repeat(200));
    assert_eq!(waiting_line(&long).unwrap().chars().count(), 120);
}

#[test]
fn secret_prompts_give_no_line() {
    for tail in [
        "Enter your Password (y/n)",
        "Passphrase for key: do you want to continue",
        "paste the API TOKEN? [y/n]",
    ] {
        assert_eq!(waiting_line(tail), None, "{tail}");
    }
}

#[test]
fn waiting_line_trims_box_borders_and_tabs() {
    // Claude Code draws its prompt inside a box.
    let tail = "╭──────────────╮\n│ Do you want to make this edit to auth.rs? │\n│ ❯ 1. Yes │\n╰──────────────╯";
    assert_eq!(
        waiting_line(tail).as_deref(),
        Some("Do you want to make this edit to auth.rs?")
    );
    // A tab is a space; box characters inside the line stay.
    assert_eq!(
        waiting_line("┃\tProceed?\t(y/n) ┃").as_deref(),
        Some("Proceed? (y/n)")
    );
    assert_eq!(waiting_line("a ─ b (y/n)").as_deref(), Some("a ─ b (y/n)"));
}

#[test]
fn waiting_line_prefixes_the_previous_line_when_only_the_pattern() {
    assert_eq!(
        waiting_line("Overwrite foo.txt?\n  (y/n)  ").as_deref(),
        Some("Overwrite foo.txt? (y/n)")
    );
    // Blank lines and bare box borders in between are skipped.
    assert_eq!(
        waiting_line("│ Apply the patch? │\n│              │\n│ [Y/n] │").as_deref(),
        Some("Apply the patch? [Y/n]")
    );
    // Nothing above it: the pattern alone.
    assert_eq!(waiting_line("(yes/no)").as_deref(), Some("(yes/no)"));
}

#[test]
fn waiting_line_last_matching_line_wins() {
    let tail = "Do you want to edit a.rs? (y/n)\nok\nDo you want to edit b.rs? (y/n)\n";
    assert_eq!(
        waiting_line(tail).as_deref(),
        Some("Do you want to edit b.rs? (y/n)")
    );
}

#[test]
fn waiting_line_a_secret_on_the_newest_line_gives_none() {
    // An older, harmless question doesn't stand in for the newest one.
    let tail = "Do you want to continue? (y/n)\nEnter your password (y/n)";
    assert_eq!(waiting_line(tail), None);
    // Nor does a secret in the line the bare pattern borrows.
    assert_eq!(waiting_line("Paste your token\n(y/n)"), None);
}

#[test]
fn age_labels() {
    let s = Duration::from_secs;
    assert_eq!(age_label(s(0)), "0s");
    assert_eq!(age_label(s(12)), "12s");
    assert_eq!(age_label(s(59)), "59s");
    assert_eq!(age_label(s(60)), "1m");
    assert_eq!(age_label(s(4 * 60 + 59)), "4m");
    assert_eq!(age_label(s(59 * 60 + 59)), "59m");
    assert_eq!(age_label(s(3600)), "1h");
    assert_eq!(age_label(s(2 * 3600 + 1799)), "2h");
    assert_eq!(age_label(s(24 * 3600)), "1d");
    assert_eq!(age_label(s(3 * 86400 + 5)), "3d");
}

#[test]
fn starts_idle_and_ignores_startup_output() {
    let t0 = Instant::now();
    let mut t = StatusTracker::new();
    t.on_output(t0, 0);
    assert_eq!(t.status(), Status::Idle);
    assert_eq!(t.tick(t0 + ms(5000), String::new), None);
}

#[test]
fn echo_of_typing_is_not_work() {
    let t0 = Instant::now();
    let mut t = typed_at(t0);
    t.on_output(t0 + ms(20), 0);
    assert_eq!(t.status(), Status::Idle);
}

#[test]
fn output_after_the_echo_window_is_work() {
    let t0 = Instant::now();
    let mut t = typed_at(t0);
    t.on_output(t0 + ms(400), 0);
    assert_eq!(t.status(), Status::Working);
}

#[test]
fn output_reports_working_once() {
    let t0 = Instant::now();
    let mut t = StatusTracker::new();
    assert_eq!(t.on_output(t0, 0), None); // startup noise
    t.on_input(t0 + ms(100));
    assert_eq!(t.on_output(t0 + ms(120), 0), None); // echo of typing
    assert_eq!(t.on_output(t0 + ms(400), 0), Some(Status::Working));
    assert_eq!(t.on_output(t0 + ms(600), 0), None); // already working: no change to report
    assert_eq!(t.on_output(t0 + ms(700), 1), None); // a notification marks attention, not a change
}

#[test]
fn quiet_working_session_settles_to_done() {
    let t0 = Instant::now();
    let mut t = typed_at(t0);
    t.on_output(t0 + ms(400), 0);
    assert_eq!(t.tick(t0 + ms(1000), || "$ ".into()), None); // not quiet long enough
    assert_eq!(
        t.tick(t0 + ms(400) + IDLE_AFTER, || "$ ".into()),
        Some(Status::Done)
    );
    assert_eq!(t.tick(t0 + ms(9000), || "$ ".into()), None); // reports only changes
}

#[test]
fn quiet_session_with_a_question_is_waiting() {
    let t0 = Instant::now();
    let mut t = typed_at(t0);
    t.on_output(t0 + ms(400), 0);
    let tail = || "Edit src/main.rs\nDo you want to proceed?\n❯ 1. Yes".to_string();
    assert_eq!(
        t.tick(t0 + ms(400) + IDLE_AFTER, tail),
        Some(Status::Waiting)
    );
}

#[test]
fn notification_settles_on_the_next_tick_without_waiting_for_idle() {
    let t0 = Instant::now();
    let mut t = typed_at(t0);
    t.on_output(t0 + ms(400), 0);
    t.on_output(t0 + ms(500), 1);
    assert_eq!(
        t.tick(t0 + ms(550), || "all done".into()),
        Some(Status::Done)
    );
}

#[test]
fn output_after_a_notification_does_not_flip_back_to_working_until_input() {
    let t0 = Instant::now();
    let mut t = typed_at(t0);
    t.on_output(t0 + ms(400), 1);
    t.tick(t0 + ms(450), String::new);
    t.on_output(t0 + ms(600), 0);
    assert_eq!(t.status(), Status::Done);
    t.on_input(t0 + ms(2000));
    t.on_output(t0 + ms(2500), 0);
    assert_eq!(t.status(), Status::Working);
}

#[test]
fn typing_into_a_settled_session_acknowledges_it() {
    let t0 = Instant::now();
    let mut t = typed_at(t0);
    t.on_output(t0 + ms(400), 0);
    t.tick(t0 + ms(400) + IDLE_AFTER, || "Continue? (y/n)".into());
    assert_eq!(t.status(), Status::Waiting);
    assert_eq!(t.on_input(t0 + ms(9000)), Some(Status::Idle)); // you answered
    assert_eq!(t.on_input(t0 + ms(9100)), None); // already idle: no change to report
}

#[test]
fn bell_while_working_settles_on_the_next_tick() {
    let t0 = Instant::now();
    let mut t = typed_at(t0);
    t.on_output(t0 + ms(400), 0);
    t.on_bell(t0 + ms(500));
    assert_eq!(
        t.tick(t0 + ms(550), || "all done".into()),
        Some(Status::Done)
    );
}

#[test]
fn bell_when_not_working_is_ignored() {
    let t0 = Instant::now();
    let mut t = StatusTracker::new();
    t.on_bell(t0); // before any typing
    t.on_input(t0 + ms(100));
    t.on_bell(t0 + ms(120)); // the shell beeps at a failed tab completion
    assert_eq!(t.tick(t0 + ms(5000), || "$ ".into()), None);
    assert_eq!(t.status(), Status::Idle);
}

#[test]
fn waiting_patterns_are_case_insensitive() {
    assert!(looks_like_waiting("Overwrite file? (Y/n)"));
    assert!(looks_like_waiting("DO YOU WANT TO continue"));
    assert!(!looks_like_waiting("Compiling fuxx v0.1.0"));
}

#[test]
fn settled_session_does_not_reread_the_screen_until_new_output() {
    let t0 = Instant::now();
    let mut t = typed_at(t0);
    t.on_output(t0 + ms(400), 1);
    assert_eq!(
        t.tick(t0 + ms(450), || "all done".into()),
        Some(Status::Done)
    );
    // Nothing new arrived: the screen must not be read again.
    assert_eq!(
        t.tick(t0 + ms(500), || -> String {
            panic!("screen read without new output")
        }),
        None
    );
    // New output arrives while settled: re-read once (and it now asks a question).
    t.on_output(t0 + ms(600), 0);
    assert_eq!(
        t.tick(t0 + ms(650), || "Continue? (y/n)".into()),
        Some(Status::Waiting)
    );
}

#[test]
fn redraw_after_a_resize_does_not_make_an_idle_session_work() {
    let t0 = Instant::now();
    let mut t = typed_at(t0);
    t.on_resize(t0 + ms(1000));
    assert_eq!(t.on_output(t0 + ms(1100), 0), None);
    assert_eq!(t.status(), Status::Idle);
    // Nothing to settle either: the redraw left no trace for the idle timer.
    assert_eq!(
        t.tick(t0 + ms(1100) + IDLE_AFTER, || -> String {
            panic!("screen read for a redraw")
        }),
        None
    );
}

#[test]
fn redraw_after_a_resize_leaves_a_waiting_session_alone() {
    let t0 = Instant::now();
    let mut t = typed_at(t0);
    t.on_output(t0 + ms(400), 0);
    let ask = || "Continue? (y/n)".to_string();
    assert_eq!(
        t.tick(t0 + ms(400) + IDLE_AFTER, ask),
        Some(Status::Waiting)
    );
    t.on_resize(t0 + ms(5000));
    assert_eq!(t.on_output(t0 + ms(5100), 0), None);
    // The redraw doesn't make the screen get read again (so no repeat notification).
    assert_eq!(
        t.tick(t0 + ms(5200), || -> String {
            panic!("screen read for a redraw")
        }),
        None
    );
    assert_eq!(t.status(), Status::Waiting);
}

#[test]
fn output_after_the_resize_window_is_work_as_before() {
    let t0 = Instant::now();
    let mut t = typed_at(t0);
    t.on_resize(t0 + ms(1000));
    assert_eq!(
        t.on_output(t0 + ms(1000) + RESIZE_WINDOW, 0),
        Some(Status::Working)
    );
}

#[test]
fn a_resize_during_a_drag_keeps_extending_the_window() {
    let t0 = Instant::now();
    let mut t = typed_at(t0);
    for i in 0..5 {
        t.on_resize(t0 + ms(1000 + i * 300));
    }
    // 1000 + 4 * 300 = 2200 was the last resize: 2600 is still inside, 2700 is out.
    assert_eq!(t.on_output(t0 + ms(2600), 0), None);
    assert_eq!(t.status(), Status::Idle);
    assert_eq!(t.on_output(t0 + ms(2700), 0), Some(Status::Working));
}

#[test]
fn a_notification_inside_the_resize_window_still_counts() {
    let t0 = Instant::now();
    let mut t = typed_at(t0);
    t.on_output(t0 + ms(400), 0);
    t.on_resize(t0 + ms(1000));
    t.on_output(t0 + ms(1100), 1);
    assert_eq!(
        t.tick(t0 + ms(1150), || "all done".into()),
        Some(Status::Done)
    );
}

#[test]
fn a_working_session_stays_working_through_a_resize_and_settles_after() {
    let t0 = Instant::now();
    let mut t = typed_at(t0);
    t.on_output(t0 + ms(400), 0);
    assert_eq!(t.status(), Status::Working);
    t.on_resize(t0 + ms(1000));
    assert_eq!(t.on_output(t0 + ms(1100), 0), None);
    assert_eq!(t.status(), Status::Working);
    // A working session's output in the window still counts as output (the idle timer
    // runs from it), but it settles normally once quiet.
    assert_eq!(t.tick(t0 + ms(400) + IDLE_AFTER, || "$ ".into()), None);
    assert_eq!(
        t.tick(t0 + ms(1100) + IDLE_AFTER, || "$ ".into()),
        Some(Status::Done)
    );
}

#[test]
fn a_working_session_keeps_working_on_real_output_after_a_resize() {
    let t0 = Instant::now();
    let mut t = typed_at(t0);
    t.on_output(t0 + ms(400), 0);
    t.on_resize(t0 + ms(1000));
    t.on_output(t0 + ms(1600), 0); // real output past the window renews the idle timer
    assert_eq!(t.tick(t0 + ms(1600) + ms(2900), || "$ ".into()), None);
    assert_eq!(
        t.tick(t0 + ms(1600) + IDLE_AFTER, || "$ ".into()),
        Some(Status::Done)
    );
}

#[test]
fn a_working_session_streaming_through_a_long_drag_is_not_settled() {
    let t0 = Instant::now();
    let mut t = typed_at(t0);
    t.on_output(t0 + ms(400), 0);
    assert_eq!(t.status(), Status::Working);
    // A drag of resizes over 4 s (more than IDLE_AFTER), output and ticks all along.
    let mut at = 1000;
    while at <= 5000 {
        t.on_resize(t0 + ms(at));
        assert_eq!(t.on_output(t0 + ms(at + 50), 0), None);
        assert_eq!(t.tick(t0 + ms(at + 100), || "$ ".into()), None, "at {at}");
        assert_eq!(t.status(), Status::Working);
        at += 200;
    }
    // The output stops with the drag (last output at 5050): settles only once quiet.
    assert_eq!(
        t.tick(t0 + ms(5050) + IDLE_AFTER - ms(1), || "$ ".into()),
        None
    );
    assert_eq!(
        t.tick(t0 + ms(5050) + IDLE_AFTER, || "$ ".into()),
        Some(Status::Done)
    );
}

#[test]
fn a_quiet_working_session_is_not_settled_while_a_resize_window_is_open() {
    let t0 = Instant::now();
    let mut t = typed_at(t0);
    t.on_output(t0 + ms(400), 0);
    t.on_resize(t0 + ms(400) + IDLE_AFTER - ms(100));
    // Quiet for IDLE_AFTER, but the window is open.
    assert_eq!(t.tick(t0 + ms(400) + IDLE_AFTER, || "$ ".into()), None);
    // Once it closes, it settles.
    assert_eq!(
        t.tick(t0 + ms(400) + IDLE_AFTER + RESIZE_WINDOW, || "$ ".into()),
        Some(Status::Done)
    );
}

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

#[test]
fn settles_on_end_table() {
    assert!(settles_on_end(Status::Working, secs(0)));
    assert!(settles_on_end(Status::Waiting, secs(0)));
    // An idle session: only a command as long as the silence guess waits.
    assert!(!settles_on_end(Status::Idle, ms(2999)));
    assert!(settles_on_end(Status::Idle, secs(3)));
    // Done stays: no second Done.
    assert!(!settles_on_end(Status::Done, secs(0)));
    assert!(!settles_on_end(Status::Done, secs(60)));
}

#[test]
fn an_end_mark_settles_working_at_once() {
    let t0 = Instant::now();
    let mut t = typed_at(t0);
    assert_eq!(t.on_output(t0 + ms(400), 0), Some(Status::Working));
    // No tick in between: the mark says it ended.
    assert_eq!(t.on_command_end(t0 + ms(5000), secs(5)), Some(Status::Done));
    assert_eq!(t.status(), Status::Done);
}

#[test]
fn the_prompt_after_an_end_mark_is_not_work() {
    let t0 = Instant::now();
    let mut t = typed_at(t0);
    t.on_output(t0 + ms(400), 0);
    assert_eq!(t.on_command_end(t0 + ms(5000), secs(5)), Some(Status::Done));
    // The shell draws its prompt after the mark.
    assert_eq!(t.on_output(t0 + ms(5010), 0), None);
    // No second Done from it, and nothing new to read.
    assert_eq!(
        t.tick(t0 + ms(15010), || -> String {
            panic!("screen read after an end mark")
        }),
        None
    );
    assert_eq!(t.status(), Status::Done);
}

#[test]
fn an_end_mark_drops_a_pending_notification() {
    let t0 = Instant::now();
    let mut t = typed_at(t0);
    t.on_output(t0 + ms(400), 0);
    t.on_output(t0 + ms(500), 1); // the command's own notification, not yet settled on
    assert_eq!(t.on_command_end(t0 + ms(600), ms(600)), Some(Status::Done));
    // The command is over: an old question on screen is not read as its waiting.
    assert_eq!(
        t.tick(t0 + ms(650), || -> String {
            panic!("screen read after an end mark")
        }),
        None
    );
    assert_eq!(t.status(), Status::Done);
}

#[test]
fn a_quick_silent_command_stays_idle() {
    let t0 = Instant::now();
    let mut t = typed_at(t0);
    assert_eq!(t.on_command_end(t0 + ms(1000), secs(1)), None);
    assert_eq!(t.status(), Status::Idle);
    // The prompt's output, past the echo window of the typing.
    assert_eq!(t.on_output(t0 + ms(1010), 0), None);
    assert_eq!(t.status(), Status::Idle);
}

#[test]
fn a_silent_command_of_three_seconds_is_done() {
    let t0 = Instant::now();
    let mut t = typed_at(t0);
    // No output at all (`sleep 3`).
    assert_eq!(t.on_command_end(t0 + ms(3000), secs(3)), Some(Status::Done));
    assert_eq!(t.status(), Status::Done);
}

#[test]
fn typing_after_an_end_mark_works_as_before() {
    let t0 = Instant::now();
    let mut t = typed_at(t0);
    t.on_output(t0 + ms(400), 0);
    assert_eq!(t.on_command_end(t0 + ms(5000), secs(5)), Some(Status::Done));
    assert_eq!(t.on_input(t0 + ms(6000)), Some(Status::Idle)); // you saw it
    assert_eq!(t.on_output(t0 + ms(6020), 0), None); // echo of typing
    assert_eq!(t.on_output(t0 + ms(6400), 0), Some(Status::Working));
}

#[test]
fn a_typed_ahead_command_works_again() {
    let t0 = Instant::now();
    let mut t = typed_at(t0);
    assert_eq!(t.on_command_start(t0 + ms(10)), None); // idle already: no change
    assert_eq!(t.on_output(t0 + ms(400), 0), Some(Status::Working));
    // The next command, typed while this one runs.
    assert_eq!(t.on_input(t0 + ms(1000)), None);
    assert_eq!(t.on_command_end(t0 + ms(5000), secs(5)), Some(Status::Done));
    // It starts with no keystroke after the end mark, and works again.
    assert_eq!(t.on_command_start(t0 + ms(5010)), Some(Status::Idle));
    assert_eq!(t.on_output(t0 + ms(5400), 0), Some(Status::Working));
    assert_eq!(t.on_command_end(t0 + ms(9000), secs(4)), Some(Status::Done));
}

#[test]
fn starts_without_typing_do_not_rearm() {
    let t0 = Instant::now();
    // Never typed in: a start mark leaves output startup noise.
    let mut fresh = StatusTracker::new();
    assert_eq!(fresh.on_command_start(t0), None);
    assert_eq!(fresh.on_output(t0 + ms(400), 0), None);
    assert_eq!(fresh.status(), Status::Idle);

    let mut t = typed_at(t0);
    assert_eq!(t.on_command_start(t0 + ms(10)), None);
    assert_eq!(t.on_output(t0 + ms(400), 0), Some(Status::Working));
    assert_eq!(t.on_command_end(t0 + ms(5000), secs(5)), Some(Status::Done));
    // A second start with no keystroke since the first (pasted lines; marks a file printed).
    assert_eq!(t.on_command_start(t0 + ms(5010)), None);
    assert_eq!(t.on_output(t0 + ms(5400), 0), None);
    assert_eq!(t.on_command_end(t0 + ms(9000), secs(4)), None);
    assert_eq!(t.status(), Status::Done);
}

#[test]
fn the_silence_guess_still_runs_while_a_command_does() {
    let t0 = Instant::now();
    let mut t = typed_at(t0);
    t.on_command_start(t0 + ms(10));
    assert_eq!(t.on_output(t0 + ms(400), 0), Some(Status::Working));
    // An agent started from the prompt goes quiet: Done, with no end mark.
    assert_eq!(t.tick(t0 + ms(3000), || "> ".into()), None);
    assert_eq!(
        t.tick(t0 + ms(400) + IDLE_AFTER, || "> ".into()),
        Some(Status::Done)
    );
    assert_eq!(t.on_output(t0 + ms(4000), 0), Some(Status::Working));
    // Quiet with a question on screen: Waiting.
    assert_eq!(
        t.tick(t0 + ms(4000) + IDLE_AFTER, || "Continue? (y/n)".into()),
        Some(Status::Waiting)
    );
    assert_eq!(t.on_output(t0 + ms(8000), 0), Some(Status::Working));
}

#[test]
fn notifies_for_background_sessions_that_finish_or_wait() {
    assert!(should_notify(Status::Working, Status::Done, false, true));
    assert!(should_notify(Status::Working, Status::Waiting, false, true));
}

#[test]
fn never_nags_about_the_session_you_are_looking_at() {
    assert!(!should_notify(Status::Working, Status::Done, true, true));
}

#[test]
fn active_session_notifies_when_the_window_is_in_the_background() {
    assert!(should_notify(Status::Working, Status::Done, true, false));
}

#[test]
fn ignores_working_idle_and_repeats() {
    assert!(!should_notify(Status::Idle, Status::Working, false, false));
    assert!(!should_notify(Status::Done, Status::Done, false, false));
}

#[test]
fn messages() {
    assert_eq!(message(Status::Done), Some("Finished"));
    assert_eq!(message(Status::Waiting), Some("Needs your input"));
    assert_eq!(message(Status::Working), None);
}

#[test]
fn rolled_up_picks_the_most_urgent() {
    // Your report (2026-11-21): a workspace still working shows it, even beside a finished
    // tab — Waiting > Working > Done > Idle.
    assert_eq!(
        rolled_up([Status::Working, Status::Done, Status::Idle]),
        Status::Working
    );
    assert_eq!(rolled_up([Status::Done, Status::Waiting]), Status::Waiting);
    assert_eq!(rolled_up([Status::Idle, Status::Working]), Status::Working);
    assert_eq!(rolled_up([]), Status::Idle);
}
