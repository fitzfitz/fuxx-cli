use crate::terminal_layout::TerminalData;
use fuxx_workspace::tab::TabData;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::*;
use alacritty_terminal::vte::ansi::Rgb;

/// A browser that says when it has been dropped (its window closed).
struct Fake {
    closed: Cell<bool>,
    title: RefCell<String>,
    dropped: Rc<Cell<bool>>,
}

impl Fake {
    fn new() -> (Fake, Rc<Cell<bool>>) {
        let dropped = Rc::new(Cell::new(false));
        let fake = Fake {
            closed: Cell::new(false),
            title: RefCell::new(String::new()),
            dropped: dropped.clone(),
        };
        (fake, dropped)
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        self.dropped.set(true);
    }
}

impl BrowserWindow for Fake {
    fn is_closed(&self) -> bool {
        self.closed.get()
    }

    fn set_title(&self, title: &str) {
        self.title.replace(title.to_string());
    }
}

#[test]
fn a_popped_out_window_is_titled_by_its_page() {
    assert_eq!(popped_title("Docs"), "Docs");
    assert_eq!(popped_title("  "), "Browser");
    assert_eq!(popped_title(""), "Browser");
}

#[test]
fn a_user_closed_window_is_forgotten() {
    let mut browsers = Browsers::new();
    let (one, one_dropped) = Fake::new();
    let (two, two_dropped) = Fake::new();
    browsers.insert(1, one, "one".into());
    browsers.insert(2, two, "two".into());
    assert_eq!(browsers.forget_closed(), 0);
    browsers.get(1).unwrap().closed.set(true);
    assert_eq!(browsers.forget_closed(), 1);
    assert!(one_dropped.get() && browsers.get(1).is_none());
    assert!(!two_dropped.get() && browsers.get(2).is_some());
}

#[test]
fn a_window_is_retitled_only_when_its_title_changes() {
    let mut browsers = Browsers::new();
    let (one, _) = Fake::new();
    browsers.insert(1, one, "Docs".into());
    browsers.retitle(|_| "Docs".into());
    assert_eq!(
        *browsers.get(1).unwrap().title.borrow(),
        "",
        "unchanged: not set"
    );
    browsers.retitle(|_| "Docs \u{2014} API".into());
    assert_eq!(
        *browsers.get(1).unwrap().title.borrow(),
        "Docs \u{2014} API"
    );
}

#[test]
fn a_new_browser_under_a_number_replaces_the_old_one() {
    let mut browsers = Browsers::new();
    let (old, old_dropped) = Fake::new();
    let (new, _) = Fake::new();
    browsers.insert(1, old, "old".into());
    browsers.insert(1, new, "new".into());
    assert!(old_dropped.get());
    assert!(browsers.get(1).is_some());
}

/// Workspace one: terminal s1 alone in its pane; workspace two: s2.
fn two_workspaces() -> (Model, PaneId, PaneId) {
    let mut m = Model::new();
    let one = m.new_workspace(0, TerminalData::boxed(1)).unwrap();
    let two = m.new_workspace(1, TerminalData::boxed(2)).unwrap();
    (m, one.pane, two.pane)
}

fn browser() -> Box<dyn TabData> {
    crate::browser_tab_item::BrowserData::new(None).boxed()
}

#[test]
fn an_agent_s_browser_is_its_workspace_s_browser_tab_else_a_split_of_its_pane() {
    let (mut m, pane, other) = two_workspaces();
    let never = |_| 0;
    // No browser tab yet: split the agent's pane to the right.
    assert_eq!(agent_place(&m, 1, never), Some(BrowserPlace::Split(pane)));
    // Another workspace's browser tab isn't the agent's.
    let theirs = m.add_tab(other, browser()).unwrap().tab;
    assert_eq!(agent_place(&m, 1, never), Some(BrowserPlace::Split(pane)));
    assert_eq!(agent_place(&m, 2, never), Some(BrowserPlace::Reuse(theirs)));
    // A browser tab anywhere in the agent's workspace (here in a pane split beside it).
    let first = m.split(pane, Axis::Row, browser()).unwrap();
    assert_eq!(
        agent_place(&m, 1, never),
        Some(BrowserPlace::Reuse(first.tab))
    );
    // Two of them: the most recently used; a tie goes to the first in reading order.
    let second = m.add_tab(pane, browser()).unwrap().tab;
    assert_eq!(
        agent_place(&m, 1, never),
        Some(BrowserPlace::Reuse(second)),
        "the agent's own pane reads first"
    );
    let used = |t: TabId| if t == first.tab { 5 } else { 2 };
    assert_eq!(
        agent_place(&m, 1, used),
        Some(BrowserPlace::Reuse(first.tab))
    );
    // A terminal no tab shows: nowhere.
    assert_eq!(agent_place(&m, 9, never), None);
    // The person's (⇧⌘B): the focused workspace's, else a split of the focused pane.
    let (m, pane, _) = two_workspaces();
    let ws = m.workspaces()[0].id;
    assert_eq!(
        browser_place(&m, ws, pane, never),
        BrowserPlace::Split(pane)
    );
}

#[test]
fn a_command_without_a_browser_tab_errors_as_before() {
    let e = no_browser(3);
    assert_eq!(
        (e.code, e.message.as_str()),
        (
            "not_found",
            "no browser for s3 (fuxx browser open URL first)"
        )
    );
}

#[test]
fn a_page_settles_once_it_stops_loading() {
    let state = |loading: bool, error: Option<&str>| PageState {
        url: "http://localhost:3000/".into(),
        title: "App".into(),
        loading,
        error: error.map(str::to_string),
    };
    assert_eq!(settled(&state(true, None)), None);
    assert_eq!(
        settled(&state(false, None)),
        Some(Ok(json!({"url": "http://localhost:3000/", "title": "App"})))
    );
    let failed = "the page failed to load: Could not connect to the server.";
    let e = settled(&state(false, Some(failed))).unwrap().unwrap_err();
    assert_eq!((e.code, e.message.as_str()), ("refused", failed));
    // Timeouts are `timeout` (exit 124); other page errors are refusals.
    assert_eq!(page_error(didnt_answer(SCRIPT_LIMIT)).code, "timeout");
    assert_eq!(page_error("the script failed: x".into()).code, "refused");
}

#[test]
fn fuxx_stays_while_a_terminal_a_workspace_or_a_popped_out_window_is_left() {
    assert!(nothing_left(0, 0, 0));
    assert!(!nothing_left(1, 1, 0));
    // Browser tabs only.
    assert!(!nothing_left(0, 1, 0));
    // The last tab popped out: its window keeps fuxx running.
    assert!(!nothing_left(0, 0, 1));
    assert!(!nothing_left(0, 0, 2));
}

#[test]
fn closing_the_last_popped_out_window_with_nothing_else_left_quits() {
    // The last tab popped out, then its window closed.
    assert!(quits_after_closing(1, 0, 0, 0));
    assert!(quits_after_closing(2, 0, 0, 0));
    // Another popped-out window is still open.
    assert!(!quits_after_closing(1, 0, 0, 1));
    // A workspace (browser tabs only) or a terminal is left.
    assert!(!quits_after_closing(1, 0, 1, 0));
    assert!(!quits_after_closing(1, 1, 1, 0));
    // No window closed: the empty first-run window stays.
    assert!(!quits_after_closing(0, 0, 0, 0));
}

#[test]
fn saved_data_is_deleted_only_when_off_flagged_and_no_on_page_is_open() {
    // Off, the saved store may hold data, no window opened with it on is left.
    assert!(should_wipe(false, true, 0));
    // Nothing saved (the flag is clear): nothing to delete.
    assert!(!should_wipe(false, false, 0));
    // Still on: keep it.
    assert!(!should_wipe(true, true, 0));
    assert!(!should_wipe(true, false, 0));
    // A window opened with it on still writes there: wait until it closes.
    assert!(!should_wipe(false, true, 1));
    assert!(!should_wipe(false, true, 3));
}

#[test]
fn the_bar_follows_the_theme_and_the_setting() {
    let dark = Theme::default();
    assert_eq!(
        bar_look(&dark, true),
        BarLook {
            dark: true,
            accent: dark.ui().accent,
            address_bar: true,
        }
    );
    let light = Theme {
        background: Rgb {
            r: 0xff,
            g: 0xff,
            b: 0xff,
        },
        foreground: Rgb { r: 0, g: 0, b: 0 },
        ..Theme::default()
    };
    assert_eq!(
        bar_look(&light, false),
        BarLook {
            dark: false,
            accent: light.ui().accent,
            address_bar: false,
        }
    );
}

#[test]
fn the_check_runs_faster_while_a_page_loads() {
    assert_eq!(tick_interval([]), BROWSER_TICK);
    assert_eq!(tick_interval([(false, true)]), BROWSER_TICK);
    assert_eq!(tick_interval([(true, true)]), BROWSER_TICK_LOADING);
    // Loading in a window no one can see (hidden, minimised, covered): the slow check.
    assert_eq!(tick_interval([(true, false)]), BROWSER_TICK);
    assert_eq!(tick_interval([(true, false), (false, true)]), BROWSER_TICK);
    assert_eq!(
        tick_interval([(true, false), (true, true)]),
        BROWSER_TICK_LOADING
    );
    assert!(BROWSER_TICK_LOADING < BROWSER_TICK);
}
