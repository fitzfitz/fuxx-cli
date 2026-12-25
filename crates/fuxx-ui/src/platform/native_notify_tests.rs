use super::*;

#[test]
fn bundled_only_for_our_own_identifier() {
    assert!(is_bundled_id(Some(BUNDLE_ID)));
    assert!(!is_bundled_id(None));
    assert!(!is_bundled_id(Some("com.apple.ScriptEditor2")));
    assert!(!is_bundled_id(Some("")));
}

/// Terminal `sN` as numbered by run 41.
fn t(id: u64) -> Terminal {
    Terminal { run: 41, id }
}

/// The terminal a request identifier is about, if it names one.
fn terminal_of(request_id: &str) -> Option<Terminal> {
    about_of(request_id).and_then(About::terminal)
}

/// A banner about terminal `sN` of run 41.
fn a(id: u64) -> About {
    About::Terminal(t(id))
}

#[test]
fn a_terminals_banners_replace_each_other() {
    let about = Some(About::Terminal(Terminal { run: 7, id: 3 }));
    // Part 5: every banner of terminal 3 in this process has one identifier, so the next
    // replaces the last; a script's banners (no terminal) stay apart.
    let first = request_id(about, 42, banner_number(about, 1));
    let second = request_id(about, 42, banner_number(about, 2));
    assert_eq!(first, second);
    assert_eq!(about_of(&first), about, "a click still finds the terminal");
    assert_ne!(
        request_id(None, 42, banner_number(None, 1)),
        request_id(None, 42, banner_number(None, 2))
    );
}

#[test]
fn request_ids_carry_the_terminal_and_its_run() {
    assert_eq!(request_id(Some(a(3)), 9, 7), "fuxx-s3-r41-9-7");
    assert_eq!(request_id(None, 9, 7), "fuxx-9-7");
    assert_eq!(terminal_of("fuxx-s3-r41-9-7"), Some(t(3)));
    let max = Terminal {
        run: u64::MAX,
        id: u64::MAX,
    };
    assert_eq!(
        terminal_of(&request_id(Some(About::Terminal(max)), u64::MAX, u64::MAX)),
        Some(max)
    );
    assert_eq!(terminal_of("fuxx-9-7"), None);
    // Malformed, and the old form (no run: from before ids named it) name no terminal.
    for bad in [
        "fuxx-s3-7",
        "fuxx-s3-41-9-7",
        "fuxx-s3-r41-9",
        "fuxx-s3-r41-9-7-1",
        "fuxx-sx-r41-9-7",
        "fuxx-s3-rx-9-7",
        "fuxx-s3-r41-x-7",
        "fuxx-s3-r41-9-x",
        "fuxx-s-r41-9-7",
        "fuxx-s3-r-9-7",
        "other",
        "",
    ] {
        assert_eq!(terminal_of(bad), None, "{bad}");
    }
}

/// An agent tab's banner (the opens fixed, 2026-11-23): it names the tab and the window's
/// run, so a click goes to that tab; its banners replace each other as a terminal's do.
#[test]
fn request_ids_carry_an_agent_tab_and_its_run() {
    let tab = About::Tab { run: 41, id: 3 };
    assert_eq!(request_id(Some(tab), 9, 7), "fuxx-t3-r41-9-7");
    assert_eq!(about_of("fuxx-t3-r41-9-7"), Some(tab));
    assert_eq!(terminal_of("fuxx-t3-r41-9-7"), None, "not a terminal");
    assert_eq!(about_of("fuxx-s3-r41-9-7"), Some(a(3)));
    assert_eq!(
        request_id(Some(tab), 42, banner_number(Some(tab), 1)),
        request_id(Some(tab), 42, banner_number(Some(tab), 2)),
        "the next replaces the last"
    );
    assert_ne!(
        request_id(Some(tab), 9, 0),
        request_id(Some(a(3)), 9, 0),
        "tab 3 is not terminal s3"
    );
    for bad in [
        "fuxx-t3-41-9-7",
        "fuxx-tx-r41-9-7",
        "fuxx-t3-r41-9",
        "fuxx-t-r41-9-7",
    ] {
        assert_eq!(about_of(bad), None, "{bad}");
    }
}

/// Where a click lands: a terminal of the run numbering them now; an agent tab of this
/// window's run while it is open, its question's or permission's card; else (the tab gone,
/// or a banner about nothing) the oldest waiting question, as before.
#[test]
fn a_banner_click_lands_on_its_own_tab_and_falls_back_when_it_is_gone() {
    let open = |id: u64| id == 3;
    let tab = |run, id| Some(About::Tab { run, id });
    assert_eq!(landing(Some(a(5)), Some(41), 7, open), Landing::Terminal(5));
    assert_eq!(landing(Some(a(5)), Some(40), 7, open), Landing::Nothing);
    assert_eq!(landing(tab(7, 3), Some(41), 7, open), Landing::Tab(3));
    assert_eq!(
        landing(tab(7, 4), Some(41), 7, open),
        Landing::OldestQuestion
    );
    assert_eq!(
        landing(tab(6, 3), Some(41), 7, open),
        Landing::OldestQuestion,
        "another run's tab 3 is not this one"
    );
    assert_eq!(landing(None, Some(41), 7, open), Landing::OldestQuestion);
}

#[test]
fn request_ids_differ_across_processes_and_runs() {
    // The same terminal and count from two processes (a window and the service, or two
    // runs of fuxx), and from two numbering runs.
    assert_ne!(request_id(Some(a(2)), 1, 0), request_id(Some(a(2)), 2, 0));
    assert_ne!(request_id(None, 1, 0), request_id(None, 2, 0));
    let other_run = About::Terminal(Terminal { run: 42, id: 2 });
    assert_ne!(
        request_id(Some(a(2)), 1, 0),
        request_id(Some(other_run), 1, 0)
    );
}

#[test]
fn a_terminal_is_shown_only_in_the_run_that_numbered_it() {
    assert_eq!(t(3).in_run(Some(41)), Some(3));
    // An earlier run's s3 is not today's s3.
    assert_eq!(t(3).in_run(Some(42)), None);
    // The numbering isn't known (yet): nothing to show.
    assert_eq!(t(3).in_run(None), None);
}

#[test]
fn this_process_has_one_run_id() {
    assert_eq!(this_run(), this_run());
}

#[test]
fn a_click_is_shown_at_once_when_no_restore_runs() {
    let mut pending = PendingShow::default();
    assert_eq!(pending.click(Some(a(3)), false), Some(Some(a(3))));
    assert_eq!(pending.click(None, false), Some(None));
    assert_eq!(pending.restored(), None);
}

#[test]
fn a_click_during_a_restore_waits_for_it_once() {
    let mut pending = PendingShow::default();
    assert_eq!(pending.click(Some(a(3)), true), None);
    assert_eq!(pending.restored(), Some(Some(a(3))));
    assert_eq!(pending.restored(), None);
    // A script's banner (no terminal) is held the same way: fuxx still comes forward.
    assert_eq!(pending.click(None, true), None);
    assert_eq!(pending.restored(), Some(None));
}

#[test]
fn the_later_of_two_clicks_during_a_restore_wins() {
    let mut pending = PendingShow::default();
    assert_eq!(pending.click(Some(a(3)), true), None);
    assert_eq!(pending.click(Some(a(5)), true), None);
    assert_eq!(pending.restored(), Some(Some(a(5))));
    assert_eq!(pending.restored(), None);
}
