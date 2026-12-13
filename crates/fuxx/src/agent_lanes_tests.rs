use super::*;
use crate::agent_conversation::Lane;
use crate::providers::LaneControls;
use std::time::{Duration, Instant};

fn lane(id: &str, label: &str) -> Lane {
    Lane {
        id: id.into(),
        parent: None,
        label: label.into(),
        kind: "Explore".into(),
        task: String::new(),
        model: None,
        status: LaneStatus::Working,
        tokens: None,
        tools: None,
        last_tool: None,
        controls: LaneControls::default(),
        runs: 1,
    }
}

#[test]
fn a_pill_s_tooltip_says_its_state_its_task_and_a_resume() {
    let mut l = lane("a", "Explore");
    l.task = "Read the test setup\nand report".into();
    l.controls.message = true;
    let t = Some(Duration::from_secs(62));
    assert_eq!(
        pill_tip(&l, t, true),
        "Running 1m 2s \u{b7} Read the test setup \u{b7} you can message it"
    );
    l.controls.message = false;
    assert_eq!(
        pill_tip(&l, t, true),
        "Running 1m 2s \u{b7} Read the test setup \u{b7} Main is waiting on it"
    );
    assert_eq!(
        pill_tip(&l, t, false),
        "Running 1m 2s \u{b7} Read the test setup",
        "agy: no message words"
    );
    l.status = LaneStatus::Done;
    let done = Some(Duration::from_secs(93));
    assert_eq!(
        pill_tip(&l, done, true),
        "Done in 1m 33s \u{b7} Read the test setup"
    );
    l.runs = 2;
    assert_eq!(
        pill_tip(&l, done, true),
        "Done in 1m 33s \u{b7} Read the test setup \u{b7} resumed"
    );
    l.runs = 1;
    l.status = LaneStatus::Failed("no such file".into());
    assert_eq!(
        pill_tip(&l, done, true),
        "Failed \u{b7} Read the test setup"
    );
    l.status = LaneStatus::Stopped;
    assert_eq!(
        pill_tip(&l, Some(Duration::from_secs(48)), true),
        "Stopped after 48s \u{b7} Read the test setup"
    );
    l.status = LaneStatus::Ended;
    assert_eq!(
        pill_tip(&l, None, true),
        "Ended without a report \u{b7} Read the test setup"
    );
}

#[test]
fn lane_box_states() {
    let mut bg = lane("a", "Explore");
    bg.controls = LaneControls {
        stop: true,
        message: true,
        woken_by_steps: false,
        without_call: false,
    };
    // agy (no relay): a running lane's box talks to Main.
    assert_eq!(lane_box(&bg, false, true, false), LaneBox::ToMain);
    // Claude, live, in the background, ready: a relay.
    assert_eq!(
        lane_box(&bg, true, true, false),
        LaneBox::Relay { images: false }
    );
    let mut waiting = bg.clone();
    waiting.status = LaneStatus::Waiting;
    assert_eq!(
        lane_box(&waiting, true, true, false),
        LaneBox::Relay { images: false }
    );
    // Images can't be passed on: the relay box, its send off.
    assert_eq!(
        lane_box(&bg, true, true, true),
        LaneBox::Relay { images: true }
    );
    // Not ready.
    assert_eq!(
        lane_box(&bg, true, false, false),
        LaneBox::Bar(Bar::NotReady)
    );
    // Live in the foreground: inside Main's step.
    let mut fg = bg.clone();
    fg.controls.message = false;
    assert_eq!(
        lane_box(&fg, true, true, false),
        LaneBox::Bar(Bar::Foreground)
    );
    // Finished, however: the closing bar.
    for status in [
        LaneStatus::Done,
        LaneStatus::Failed("no such file".into()),
        LaneStatus::Stopped,
        LaneStatus::Ended,
    ] {
        let mut done = bg.clone();
        done.status = status.clone();
        assert_eq!(
            lane_box(&done, true, true, false),
            LaneBox::Bar(Bar::Finished(status.clone()))
        );
        assert_eq!(
            lane_box(&done, true, false, true),
            LaneBox::Bar(Bar::Finished(status))
        );
    }
}

/// The lanes review, fix 6: no "Explore Explore" — the header's kind goes when it is the
/// label (any case); the model stays.
#[test]
fn the_header_drops_a_kind_that_is_the_label() {
    let mut l = lane("a", "Explore");
    l.kind = "explore".into();
    assert_eq!(header_kind(&l), "");
    l.model = Some("Haiku".into());
    assert_eq!(header_kind(&l), "Haiku");
    l.kind = "Plan".into();
    assert_eq!(header_kind(&l), "Plan \u{b7} Haiku");
    l.model = None;
    assert_eq!(header_kind(&l), "Plan");
}

/// The closing bar's words (the lanes review, fix 2 and the not-ready copy): the strong
/// words, the quiet rest, and a tooltip on the words.
#[test]
fn the_closing_bar_says_what_became_of_the_lane() {
    let t = Some("1m 33s");
    let words = |why: &Bar, time| bar_words(why, "Explore", time);
    assert_eq!(
        words(&Bar::Finished(LaneStatus::Done), t),
        ("Explore finished".into(), Some(" in 1m 33s".into()), None)
    );
    assert_eq!(
        words(&Bar::Finished(LaneStatus::Done), None),
        ("Explore finished".into(), None, None)
    );
    assert_eq!(
        words(
            &Bar::Finished(LaneStatus::Failed(" no such file ".into())),
            t
        ),
        (
            "Explore failed".into(),
            Some(" \u{b7} no such file".into()),
            Some("no such file".into())
        )
    );
    assert_eq!(
        words(&Bar::Finished(LaneStatus::Failed(String::new())), t),
        ("Explore failed".into(), None, None)
    );
    assert_eq!(
        words(&Bar::Finished(LaneStatus::Stopped), Some("48s")),
        (
            "Explore was stopped".into(),
            Some(" after 48s".into()),
            None
        )
    );
    assert_eq!(
        words(&Bar::Finished(LaneStatus::Ended), t),
        (
            "Explore ended".into(),
            Some(" without a report".into()),
            None
        )
    );
    assert_eq!(
        words(&Bar::Foreground, t),
        (
            "Explore is working".into(),
            Some(" \u{b7} Main is waiting on it, so messages can't reach it yet".into()),
            Some(
                "Main waits for Explore to finish, so it can't pass a message on until \
                     then. Ask Main now and it reads it when Explore is done."
                    .into()
            )
        )
    );
    assert_eq!(
        words(&Bar::NotReady, t),
        (
            "Explore is working".into(),
            Some(" \u{b7} you can message it once Main has started".into()),
            None
        )
    );
}

/// The user's rule ("make sure I cannot send a message when subagent is done"), for every
/// provider: a finished agy lane gets the closing bar too, never a box to Main.
#[test]
fn a_finished_agy_lane_gets_the_closing_bar() {
    let mut agy = lane("a", "Explore");
    agy.controls = LaneControls {
        stop: false,
        message: false,
        woken_by_steps: true,
        without_call: false,
    };
    for status in [
        LaneStatus::Done,
        LaneStatus::Failed("no such file".into()),
        LaneStatus::Stopped,
        LaneStatus::Ended,
    ] {
        let mut done = agy.clone();
        done.status = status.clone();
        for (ready, images) in [(true, false), (false, false), (true, true)] {
            assert_eq!(
                lane_box(&done, false, ready, images),
                LaneBox::Bar(Bar::Finished(status.clone())),
                "{status:?}"
            );
        }
    }
    // Only a running agy lane keeps the box to Main.
    let mut waiting = agy.clone();
    waiting.status = LaneStatus::Waiting;
    assert_eq!(lane_box(&waiting, false, true, false), LaneBox::ToMain);
}

#[test]
fn elapsed_stops_when_the_lane_ends() {
    let t0 = Instant::now();
    let t1 = t0 + Duration::from_secs(62);
    let later = t1 + Duration::from_secs(100);
    assert_eq!(elapsed(Some(t0), None, t1), Some(Duration::from_secs(62)));
    assert_eq!(
        elapsed(Some(t0), Some(t1), later),
        Some(Duration::from_secs(62)),
        "it stops at the end"
    );
    assert_eq!(elapsed(None, None, later), None, "no start: no time");
    // The turn header's own words (chore: one time format): "3m 51s", not "3:51".
    assert_eq!(clock(Duration::from_secs(231)), "3m 51s");
    assert_eq!(clock(Duration::from_secs(62)), "1m 2s");
    assert_eq!(clock(Duration::from_secs(5)), "5s");
    assert_eq!(clock(Duration::from_secs(0)), "0s");
}

#[test]
fn a_lane_that_stopped_without_an_event_stops_its_clock() {
    // Review 4: a lane stopped by the process ending gets its end stamped.
    let t0 = Instant::now();
    let mut times = std::collections::HashMap::from([
        ("live".to_string(), (t0, None)),
        ("gone".to_string(), (t0, None)),
    ]);
    let mut live = lane("live", "A");
    live.status = LaneStatus::Working;
    let mut gone = lane("gone", "B");
    gone.status = LaneStatus::Stopped;
    let now = t0 + Duration::from_secs(5);
    stamp_ends(&mut times, &[live, gone], now);
    assert_eq!(times["live"].1, None);
    assert_eq!(times["gone"].1, Some(now));
    // Stamped once: a later pass keeps the first end.
    stamp_ends(
        &mut times,
        &[lane("gone", "B")],
        now + Duration::from_secs(9),
    );
    assert_eq!(times["gone"].1, Some(now));
}

#[test]
fn subagents_still_running_keep_the_tab_working() {
    // Your report (2026-11-22): "it says done … but in reality there are subagents running".
    use fuxx_term::status::Status;
    let running = lane("a", "A");
    let mut done = lane("b", "B");
    done.status = LaneStatus::Done;
    assert_eq!(
        shown_status(Status::Done, &[done.clone(), running.clone()]),
        Status::Working
    );
    assert_eq!(
        shown_status(Status::Idle, std::slice::from_ref(&running)),
        Status::Working
    );
    assert_eq!(
        shown_status(Status::Done, &[done.clone()]),
        Status::Done,
        "all finished"
    );
    assert_eq!(
        shown_status(Status::Waiting, std::slice::from_ref(&running)),
        Status::Waiting,
        "a question wins"
    );
    // Your words (2026-11-22): "if subagents are working, change cultivating to divining";
    // renamed 2026-11-24: "'Divining' label status indicator, change it to 'Orchestrating'".
    assert_eq!(
        running_word(std::slice::from_ref(&running)),
        Some("Orchestrating…".into())
    );
    assert_eq!(
        running_word(&[running.clone(), lane("c", "C")]),
        Some("Orchestrating…".into())
    );
    assert_eq!(running_word(&[done]), None);
}

#[test]
fn a_finished_lanes_file_is_read_less_often() {
    let mut l = lane("a", "A");
    assert_eq!(
        follow_every(Some(&l), false),
        Duration::from_millis(500),
        "working"
    );
    l.status = LaneStatus::Done;
    assert_eq!(
        follow_every(Some(&l), false),
        Duration::from_secs(5),
        "done: a woken one still shows"
    );
    assert_eq!(follow_every(None, false), Duration::from_secs(5), "gone");
    // agy's main transcript (2026-11-24): a question shows within half a second.
    assert_eq!(follow_every(None, true), Duration::from_millis(500), "main");
}

#[test]
fn stop_shows_only_when_the_lane_can() {
    let mut working = lane("a", "A");
    working.controls.stop = true;
    assert!(shows_stop(&working), "Claude's, working");
    let mut waiting = working.clone();
    waiting.status = LaneStatus::Waiting;
    assert!(shows_stop(&waiting));
    let mut done = working.clone();
    done.status = LaneStatus::Done;
    assert!(!shows_stop(&done), "nothing to stop");
    assert!(!shows_stop(&lane("b", "B")), "agy's: no control");
}

#[test]
fn steps_say_one_or_many() {
    assert_eq!(steps_label(1), "1 step");
    assert_eq!(steps_label(14), "14 steps");
    assert_eq!(steps_label(0), "No steps");
}

#[test]
fn stepping_goes_through_main_then_the_lanes() {
    // Newest first after Main (your words, 2026-11-22: "make sure it sorts by
    // newest"): `b` started after `a`.
    let lanes = [lane("a", "A"), lane("b", "B")];
    assert_eq!(shown_order(&lanes), [1, 0]);
    assert_eq!(
        step(&View::Main, &lanes, 1),
        View::Lane("b".into()),
        "the newest"
    );
    assert_eq!(step(&View::Main, &lanes, -1), View::Main, "Main is first");
    assert_eq!(step(&View::Lane("b".into()), &lanes, -1), View::Main);
    assert_eq!(
        step(&View::Lane("b".into()), &lanes, 1),
        View::Lane("a".into())
    );
    assert_eq!(
        step(&View::Lane("a".into()), &lanes, 1),
        View::Lane("a".into()),
        "no wrap"
    );
    assert_eq!(step(&View::Main, &[], 1), View::Main, "no lanes");
    assert_eq!(
        step(&View::Lane("gone".into()), &lanes, 1),
        View::Main,
        "a lane that went: back to Main"
    );
}
/// The subagent row chore (2026-11-24): the row's right side leads with a verb; under 480 pt
/// a known tool drops "Running ".
#[test]
fn a_lane_row_says_what_its_subagent_is_doing() {
    let t = |s| Some(Duration::from_secs(s));
    let words = lane_row_words;
    assert_eq!(
        words(&LaneStatus::Working, Some("Read"), 3, t(12), false),
        ("Running Read \u{b7} 12s".into(), Tone::Dim)
    );
    assert_eq!(
        words(&LaneStatus::Working, Some("Read"), 3, t(12), true),
        ("Read \u{b7} 12s".into(), Tone::Dim),
        "narrow"
    );
    assert_eq!(
        words(&LaneStatus::Working, None, 0, t(12), false),
        ("Running \u{b7} 12s".into(), Tone::Dim),
        "no tool yet"
    );
    assert_eq!(
        words(&LaneStatus::Working, None, 0, t(12), true),
        ("Running \u{b7} 12s".into(), Tone::Dim),
        "narrow, no tool: the verb stays"
    );
    assert_eq!(
        words(&LaneStatus::Working, Some("Read"), 3, None, false),
        ("Running Read".into(), Tone::Dim),
        "a resumed lane: no time"
    );
    assert_eq!(
        words(&LaneStatus::Waiting, Some("Bash"), 3, t(62), false),
        ("Needs input \u{b7} 1m 2s".into(), Tone::Ask)
    );
    assert_eq!(
        words(&LaneStatus::Done, Some("Read"), 14, t(130), false),
        ("14 steps \u{b7} 2m 10s".into(), Tone::Dim)
    );
    assert_eq!(
        words(
            &LaneStatus::Failed("no such file".into()),
            None,
            3,
            t(48),
            false
        ),
        ("Failed \u{b7} 48s".into(), Tone::Failed)
    );
    assert_eq!(
        words(&LaneStatus::Stopped, None, 3, t(48), false),
        ("Stopped \u{b7} 48s".into(), Tone::Dim)
    );
    assert_eq!(
        words(&LaneStatus::Ended, None, 12, t(48), false),
        ("Ended \u{b7} 12 steps".into(), Tone::Dim)
    );
    assert_eq!(
        words(&LaneStatus::Ended, None, 1, None, false),
        ("Ended \u{b7} 1 step".into(), Tone::Dim)
    );
}

/// The row's tooltip: the pill's line, then what it is and what a click does.
#[test]
fn a_lane_row_s_tooltip_names_its_kind_on_a_second_line() {
    let mut l = lane("a", "Explore");
    l.task = "Read the test setup".into();
    l.controls.message = true;
    let t = Some(Duration::from_secs(12));
    assert_eq!(
        lane_row_tip(&l, t, true, Some("Explore")),
        "Running 12s \u{b7} Read the test setup \u{b7} you can message it\n\
             Explore subagent \u{b7} click to open its lane"
    );
    for generic in [None, Some(""), Some("  ")] {
        assert_eq!(
            lane_row_tip(&l, t, false, generic),
            "Running 12s \u{b7} Read the test setup\n\
                 Subagent \u{b7} click to open its lane",
            "{generic:?}"
        );
    }
}

fn rgb(v: u32) -> Rgb {
    Rgb {
        r: (v >> 16) as u8,
        g: (v >> 8) as u8,
        b: v as u8,
    }
}

/// The lane ink: of blue, magenta and cyan, the hue farthest from the accent and the
/// status colours; none when the best is under 25 degrees away.
#[test]
fn the_lane_ink_stands_apart_from_the_accent_and_the_status_colours() {
    let expected = [
        ("Catppuccin Latte", 0x179299),
        ("Catppuccin Mocha", 0x94e2d5),
        ("Dracula", 0xff79c6),
        ("Nord", 0xb48ead),
        ("Gruvbox Dark", 0x689d6a),
        ("TokyoNight", 0xbb9af7),
    ];
    let themes = crate::theme::every_theme();
    for (name, want) in expected {
        let theme = &themes.iter().find(|(n, _)| *n == name).expect(name).1;
        let ui = theme.ui();
        let p = theme.palette;
        let got = lane_hue(
            &[p[4], p[5], p[6]],
            &[ui.accent, ui.ring_working, ui.ring_waiting, ui.ring_done],
        );
        assert_eq!(got, Some(rgb(want)), "{name}");
    }
    // Too close to everything: none.
    let red = rgb(0xff0000);
    assert_eq!(lane_hue(&[rgb(0xff1000)], &[red]), None, "6 degrees off");
    assert_eq!(
        lane_hue(&[rgb(0xff1000), rgb(0x00ffff)], &[red]),
        Some(rgb(0x00ffff))
    );
    // A grey candidate has no hue to stand apart with; grey avoids don't count.
    let grey = rgb(0x808080);
    assert_eq!(lane_hue(&[grey], &[red]), None);
    assert_eq!(lane_hue(&[red], &[grey]), Some(red));
}
