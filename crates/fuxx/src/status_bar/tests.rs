use super::*;

#[test]
fn the_update_pill_is_blue_rounded_and_readable() {
    let rgb = |r, g, b| Rgb { r, g, b };
    assert_eq!(UPDATE_FILL, rgb(0x1F, 0x6F, 0xEB));
    assert_eq!(UPDATE_HOVER, rgb(0x1A, 0x5F, 0xCC));
    assert_eq!(UPDATE_TEXT, rgb(0xFF, 0xFF, 0xFF));
    assert_eq!(UPDATE_VERSION_ALPHA, 0.75);
    assert_eq!(
        (PILL, PILL_RADIUS, PILL_ICON, PILL_GAP),
        (16.0, 8.0, 12.0, 6.0)
    );
    // White text meets the 4.5:1 floor on both fills, whatever the theme.
    for fill in [UPDATE_FILL, UPDATE_HOVER] {
        let ratio = crate::ui_tokens::contrast(UPDATE_TEXT, fill);
        assert!(ratio >= 4.5, "white on {fill:?} is {ratio:.2}");
    }
}

#[test]
fn a_long_branch_is_cut_to_eight_characters() {
    assert_eq!(cut_branch("main"), "main");
    assert_eq!(cut_branch("feature/"), "feature/");
    assert_eq!(cut_branch("feature/rows"), "feature/\u{2026}");
    // An SSH terminal's host is cut, `ssh` kept.
    assert_eq!(cut_branch("ssh build-box"), "ssh build-bo\u{2026}");
    assert_eq!(cut_branch("ssh pi"), "ssh pi");
}

#[test]
fn the_word_follows_the_status_and_when_idle_what_runs() {
    let running = ProgramState::Running("npm run dev".into());
    for program in [&running, &ProgramState::Prompt, &ProgramState::Unknown] {
        assert_eq!(status_word(Status::Working, program), StatusWord::Working);
        assert_eq!(
            status_word(Status::Waiting, program),
            StatusWord::NeedsInput
        );
        assert_eq!(status_word(Status::Done, program), StatusWord::Done);
    }
    assert_eq!(status_word(Status::Idle, &running), StatusWord::Running);
    assert_eq!(
        status_word(Status::Idle, &ProgramState::Prompt),
        StatusWord::Ready
    );
    assert_eq!(
        status_word(Status::Idle, &ProgramState::Unknown),
        StatusWord::Idle
    );
}

#[test]
fn the_words_say_how_long_only_while_there_is_news() {
    let min = |m: u64| Some(Duration::from_secs(m * 60));
    assert_eq!(
        word_text(StatusWord::Working, min(4)),
        "Cultivating \u{b7} 4m"
    );
    assert_eq!(
        word_text(StatusWord::NeedsInput, min(2)),
        "Needs input \u{b7} 2m"
    );
    assert_eq!(word_text(StatusWord::Done, min(1)), "Done \u{b7} 1m");
    assert_eq!(
        word_text(StatusWord::Working, Some(Duration::from_secs(12))),
        "Cultivating \u{b7} 12s"
    );
    assert_eq!(word_text(StatusWord::Working, None), "Cultivating");
    assert_eq!(word_text(StatusWord::Running, min(9)), "Running");
    assert_eq!(word_text(StatusWord::Ready, min(9)), "Ready");
    assert_eq!(word_text(StatusWord::Idle, None), "Idle");
}

/// A long branch, a deep folder, five ports and an update with its version.
const LONG: Measured = Measured {
    status_word: 80.0,
    branch: 260.0,
    branch_cut: 70.0,
    folder: 240.0,
    folder_min: 60.0,
    ports: 160.0,
    ports_collapsed: 50.0,
    update_wide: 170.0,
    update_narrow: 120.0,
    usage_full: 0.0,
    usage_short: 0.0,
    usage_one: 0.0,
};

/// M11ap: the usage strip gives way in the lead designer's order — its resets after the
/// ports collapse, one agent after the folder is cut, gone just before the ports.
#[test]
fn the_usage_strip_gives_way_in_its_order() {
    let m = Measured {
        usage_full: 200.0,
        usage_short: 120.0,
        usage_one: 50.0,
        ..LONG
    };
    let at = |room: f32| fit_status_bar(&m, room);
    // Everything: the strip whole, before the ports (+ 14).
    assert_eq!(needed(&m, &ALL), 982.0 + 200.0 + 14.0);
    assert_eq!(at(1196.0).usage, UsageShown::Full);
    // Short of room: the version, the ports collapse, then the strip's resets.
    let s = at(1196.0 - 50.0 - 110.0 - 1.0);
    assert_eq!(
        (s.update_wide, s.ports, s.usage),
        (false, PortsShown::Collapsed, UsageShown::Short)
    );
    assert_eq!(s.branch, Cut::Full, "the branch waits");
    // Much less: one agent once the folder is cut.
    let tight = at(400.0);
    assert!(matches!(tight.usage, UsageShown::One | UsageShown::Hidden));
    assert_eq!(tight.folder, Cut::Hidden);
    // Least of all: gone before the ports.
    let least = at(10.0);
    assert_eq!(
        (least.usage, least.ports),
        (UsageShown::Hidden, PortsShown::None)
    );
}

#[test]
fn with_room_for_everything_everything_shows() {
    // mark 10 + 6 + word 80, + 14 + branch 260, + 14 + folder 240 = 624 on the left;
    // ports 160 + 14 + update 170 = 344 on the right; 14 between: 982.
    assert_eq!(needed(&LONG, &ALL), 982.0);
    assert_eq!(fit_status_bar(&LONG, 982.0), ALL);
    assert_eq!(fit_status_bar(&LONG, 5000.0), ALL);
}

#[test]
fn short_of_room_pieces_go_in_the_stated_order() {
    let narrow = Shown {
        update_wide: false,
        ..ALL
    };
    let collapsed = Shown {
        ports: PortsShown::Collapsed,
        ..narrow
    };
    let branch_cut = Shown {
        branch: Cut::Short,
        ..collapsed
    };
    let folder_cut = Shown {
        folder: Cut::Short,
        ..branch_cut
    };
    let no_word = Shown {
        status_word: false,
        ..folder_cut
    };
    let no_folder = Shown {
        folder: Cut::Hidden,
        ..no_word
    };
    let no_branch = Shown {
        branch: Cut::Hidden,
        ..no_folder
    };
    let no_ports = Shown {
        ports: PortsShown::None,
        ..no_branch
    };
    // Each step's width: the one before less what it saves.
    let steps = [
        (narrow, 932.0),     // the version: 170 → 120
        (collapsed, 822.0),  // the ports: 160 → 50
        (branch_cut, 632.0), // the branch: 260 → 70
        (folder_cut, 452.0), // the folder: 240 → its least, 60
        (no_word, 366.0),    // the word and its gap: 86
        (no_folder, 292.0),  // the cut folder and its gap: 74
        (no_branch, 208.0),  // the cut branch and its gap: 84
        (no_ports, 144.0),   // the ports chip and its gap: 64
    ];
    let mut above = 982.0;
    for (shown, width) in steps {
        assert_eq!(needed(&LONG, &shown), width, "{shown:?}");
        // Just short of the step before: this step.
        assert_eq!(
            fit_status_bar(&LONG, above - 1.0),
            shown,
            "room {}",
            above - 1.0
        );
        assert_eq!(fit_status_bar(&LONG, width), shown, "room {width}");
        above = width;
    }
    // The mark and the short update pill always show, however little room there is.
    assert_eq!(
        needed(&LONG, &no_ports),
        MARK + ITEM_GAP + LONG.update_narrow
    );
    assert_eq!(fit_status_bar(&LONG, 50.0), no_ports);
    assert_eq!(fit_status_bar(&LONG, 0.0), no_ports);
}

#[test]
fn pieces_that_are_not_there_take_no_room() {
    // A terminal at a prompt outside a repo, no ports, nothing to update.
    let m = Measured {
        status_word: 40.0,
        folder: 100.0,
        folder_min: 50.0,
        ..Measured::default()
    };
    assert_eq!(needed(&m, &ALL), MARK + MARK_GAP + 40.0 + ITEM_GAP + 100.0);
    assert_eq!(fit_status_bar(&m, 170.0), ALL);
    // No terminal at all: the update pill alone (and the mark's room, kept).
    let m = Measured {
        update_wide: 170.0,
        update_narrow: 120.0,
        ..Measured::default()
    };
    assert_eq!(needed(&m, &ALL), MARK + ITEM_GAP + 170.0);
}

#[test]
fn a_cut_folder_gets_the_room_the_rest_leaves() {
    let shown = fit_status_bar(&LONG, 500.0);
    assert_eq!(shown.folder, Cut::Short);
    // 500 less the rest (452 less the folder's least 60 and its gap 14 = 378) and its gap.
    assert_eq!(folder_room(&LONG, &shown, 500.0), 500.0 - 378.0 - ITEM_GAP);
    assert!(folder_room(&LONG, &shown, 500.0) >= LONG.folder_min);
}

#[test]
fn at_most_three_port_chips_then_how_many_more() {
    assert_eq!(
        port_chips(&[3000, 5173, 8080, 9000, 9229]),
        (
            vec![":3000".into(), ":5173".into(), ":8080".into()],
            Some(2)
        )
    );
    assert_eq!(
        port_chips(&[3000, 5173, 8080]),
        (vec![":3000".into(), ":5173".into(), ":8080".into()], None)
    );
    assert_eq!(port_chips(&[4000]), (vec![":4000".into()], None));
    assert_eq!(port_chips(&[]), (Vec::<String>::new(), None));
    assert_eq!(ports_collapsed(6), "6 ports");
    assert_eq!(ports_collapsed(1), "1 port");
}

#[test]
fn a_failed_lsof_waits_30_s_and_a_good_one_5_s() {
    assert_eq!(ports_wait(false), Duration::from_secs(30));
    assert_eq!(ports_wait(true), Duration::from_secs(5));
    assert_eq!(ports_wait(true), PORTS_REFRESH);

    let t = Instant::now();
    let s = Duration::from_secs;
    let mut ports = Ports::default();
    assert!(ports.due(7, t), "never looked up: at once");
    ports.ask(7);
    assert!(!ports.due(7, t), "not while it runs");
    assert_eq!(ports.wait(t), PORTS_ASKING, "a short sleep while it runs");
    // It fails: nothing shown, and the next try 30 s on.
    assert!(!ports.take(7, None, t));
    assert_eq!(ports.of(7), &[] as &[u16]);
    assert!(!ports.due(7, t + s(5)));
    assert!(!ports.due(7, t + s(29)));
    assert!(ports.due(7, t + s(30)));
    assert_eq!(ports.wait(t + s(10)), s(20));
    // It works again: shown, and back to every 5 s.
    ports.ask(7);
    assert!(ports.take(7, Some(vec![3000]), t + s(30)));
    assert_eq!(ports.of(7), &[3000]);
    assert!(!ports.due(7, t + s(34)));
    assert!(ports.due(7, t + s(35)));
    // The same answer again: nothing changed.
    ports.ask(7);
    assert!(!ports.take(7, Some(vec![3000]), t + s(35)));
}

#[test]
fn another_terminal_is_looked_up_at_once_and_shows_only_its_own_ports() {
    let t = Instant::now();
    let mut ports = Ports::default();
    ports.ask(7);
    ports.take(7, Some(vec![3000]), t);
    assert_eq!(ports.of(8), &[] as &[u16], "not 7's");
    assert!(ports.due(8, t), "a newly followed terminal: at once");
    ports.ask(8);
    assert_eq!(ports.of(7), &[] as &[u16], "7's are let go");
    ports.take(8, Some(vec![5173]), t);
    assert_eq!(ports.of(8), &[5173]);
    // Cleared (its program ended): nothing shown, and it's looked up at once again.
    assert!(ports.clear());
    assert!(!ports.clear());
    assert_eq!(ports.of(8), &[] as &[u16]);
    assert!(ports.due(8, t));
    // Frozen (the screenshots): never.
    ports.frozen = true;
    assert!(!ports.due(9, t));
}

#[test]
fn an_answer_for_a_terminal_no_longer_asked_about_is_dropped() {
    let t = Instant::now();
    let mut ports = Ports::default();
    ports.ask(7);
    ports.clear();
    assert!(!ports.take(7, Some(vec![3000]), t));
    assert_eq!(ports.of(7), &[] as &[u16]);
}

/// The refresh (`Workspace::tick_ports`) sleeps `Ports::sleep` between looks: the next
/// lookup lands 5 s after the last answer, not a clamp's second later.
#[test]
fn the_next_lookup_lands_5_s_after_the_answer() {
    let t = Instant::now();
    let ms = Duration::from_millis;
    assert!(PORTS_ASKING <= Duration::from_secs(1));
    let mut ports = Ports::default();
    ports.ask(7);
    // Asleep while lsof runs; it answers 300 ms in.
    let first = ports.sleep(t);
    assert!(ports.take(7, Some(vec![3000]), t + ms(300)));
    let mut now = t + first;
    while !ports.due(7, now) {
        now += ports.sleep(now);
    }
    assert_eq!(now, t + ms(300) + PORTS_REFRESH);
    // Never sooner than a second, never later than the retry.
    let mut idle = Ports::default();
    assert_eq!(idle.sleep(t), Duration::from_secs(1));
    idle.ask(7);
    idle.take(7, None, t);
    assert_eq!(idle.sleep(t), PORTS_RETRY);
}

/// Note 60 §7: the followed terminal's ports are looked up at once when it changes. One
/// lookup runs at a time, so a terminal followed while another's runs is asked when that
/// answer comes: the answer redraws, and the redraw asks.
#[test]
fn an_answer_for_a_terminal_no_longer_followed_asks_the_followed_one_at_once() {
    let t = Instant::now();
    let mut ports = Ports::default();
    ports.ask(7);
    // Terminal 8 is followed while 7's lookup runs: not asked yet.
    assert!(!ports.due(8, t));
    let changed = ports.take(7, Some(vec![]), t);
    assert!(!changed, "nothing shown changed");
    assert!(ports.due(8, t));
    assert!(
        ports.redraw_after_answer(changed, Some(8), t),
        "8 is asked at once"
    );
    // Still 7 (or nothing followed): nothing to redraw for.
    assert!(!ports.redraw_after_answer(changed, Some(7), t));
    assert!(!ports.redraw_after_answer(changed, None, t));
    assert!(
        ports.redraw_after_answer(true, Some(7), t),
        "what's shown changed"
    );
}
