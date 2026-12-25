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

fn parse(method: &str, p: Value) -> Result<BrowserCommand, ApiError> {
    BrowserCommand::parse(method, &p)
}

#[test]
fn wait_needs_text_or_selector() {
    for neither in [
        json!({}),
        json!({"text": ""}),
        json!({"text": null, "selector": ""}),
        json!({"timeout_ms": 1000}),
    ] {
        let e = parse("browser.wait", neither.clone()).unwrap_err();
        assert_eq!(
            (e.code, e.message.as_str()),
            ("bad_request", "wait needs text or selector"),
            "{neither}"
        );
    }
    let wait = |text: Option<&str>, selector: Option<&str>, secs: u64| BrowserCommand::Wait {
        text: text.map(str::to_string),
        selector: selector.map(str::to_string),
        limit: Duration::from_secs(secs),
    };
    assert_eq!(
        parse("browser.wait", json!({"text": "Hi"})),
        Ok(wait(Some("Hi"), None, 30))
    );
    assert_eq!(
        parse(
            "browser.wait",
            json!({"selector": "#go", "timeout_ms": 5000})
        ),
        Ok(wait(None, Some("#go"), 5))
    );
    assert_eq!(
        parse("browser.wait", json!({"text": "a", "selector": "b"})),
        Ok(wait(Some("a"), Some("b"), 30))
    );
    // At most 300 s.
    assert_eq!(
        parse("browser.wait", json!({"text": "a", "timeout_ms": 900_000})),
        Ok(wait(Some("a"), None, 300))
    );
    for bad in [json!("5"), json!(-1), json!(1.5)] {
        let p = json!({"text": "a", "timeout_ms": bad});
        assert_eq!(parse("browser.wait", p).unwrap_err().code, "bad_request");
    }
    assert_eq!(
        parse("browser.wait", json!({"text": 3})).unwrap_err().code,
        "bad_request"
    );
}

#[test]
fn browser_methods_take_their_params() {
    let s = str::to_string;
    assert_eq!(
        parse(
            "browser.open",
            json!({"url": "localhost:3000", "target": "s2"})
        ),
        Ok(BrowserCommand::Open {
            url: s("localhost:3000")
        })
    );
    assert_eq!(
        parse("browser.click", json!({"ref": "e3"})),
        Ok(BrowserCommand::Click { r#ref: s("e3") })
    );
    // Empty text clears a field.
    assert_eq!(
        parse("browser.fill", json!({"ref": "e5", "text": ""})),
        Ok(BrowserCommand::Fill {
            r#ref: s("e5"),
            text: s("")
        })
    );
    assert_eq!(
        parse("browser.press", json!({"key": "Enter"})),
        Ok(BrowserCommand::Press { key: s("Enter") })
    );
    assert_eq!(
        parse("browser.eval", json!({"js": "document.title"})),
        Ok(BrowserCommand::Eval {
            js: s("document.title")
        })
    );
    for (method, command) in [
        ("browser.snapshot", BrowserCommand::Snapshot),
        ("browser.read", BrowserCommand::Read),
        ("browser.url", BrowserCommand::Url),
        ("browser.back", BrowserCommand::Back),
        ("browser.reload", BrowserCommand::Reload),
        ("browser.close", BrowserCommand::Close),
        (
            "browser.screenshot",
            BrowserCommand::Screenshot { path: None },
        ),
    ] {
        assert_eq!(parse(method, json!({"caller": 3})), Ok(command), "{method}");
    }
    for (method, missing) in [
        ("browser.open", json!({})),
        ("browser.click", json!({})),
        ("browser.fill", json!({"ref": "e5"})),
        ("browser.fill", json!({"text": "x"})),
        ("browser.press", json!({})),
        ("browser.eval", json!({"js": 1})),
    ] {
        let e = parse(method, missing.clone()).unwrap_err();
        assert_eq!(e.code, "bad_request", "{method} {missing}");
    }
    let e = parse("browser.forward", json!({})).unwrap_err();
    assert_eq!(e.code, "unknown_method");
    assert!(e.message.contains("browser.forward"), "{}", e.message);
}

#[test]
fn a_screenshot_goes_where_asked_or_to_a_temp_file() {
    let tmp = std::env::temp_dir();
    let shot = tmp.join("shot.png");
    assert_eq!(
        parse(
            "browser.screenshot",
            json!({"path": shot.display().to_string()})
        ),
        Ok(BrowserCommand::Screenshot { path: Some(shot) })
    );
    assert_eq!(
        parse("browser.screenshot", json!({"path": ""})),
        Ok(BrowserCommand::Screenshot { path: None })
    );
    let relative = parse("browser.screenshot", json!({"path": "shot.png"})).unwrap_err();
    assert_eq!(relative.code, "bad_request");
    let nowhere = tmp.join("fuxx-no-such-folder-5b1e").join("shot.png");
    let e = parse(
        "browser.screenshot",
        json!({"path": nowhere.display().to_string()}),
    )
    .unwrap_err();
    assert_eq!(e.code, "not_found");
    assert!(
        e.message.contains("fuxx-no-such-folder-5b1e"),
        "{}",
        e.message
    );
    assert_eq!(
        screenshot_file(Path::new("/tmp/x"), 4, 1_700_000_000_123),
        PathBuf::from("/tmp/x/fuxx-browser-s4-1700000000123.png")
    );
}

#[test]
fn page_actions_answer_ok_or_their_error() {
    assert_eq!(action_answer(&json!({"ok": true})), Ok(()));
    assert_eq!(
        action_answer(&json!({"error": "unknown ref e9"})),
        Err("unknown ref e9 (take a new snapshot)".to_string())
    );
    // Other errors (fill, press) pass through as they are.
    assert_eq!(
        action_answer(&json!({"error": "e3 is not a text field"})),
        Err("e3 is not a text field".to_string())
    );
    assert_eq!(
        action_answer(&json!({"error": "unknown key \"F13\" (use Enter, …)"})),
        Err("unknown key \"F13\" (use Enter, …)".to_string())
    );
    assert!(action_answer(&json!(null)).is_err());
    assert!(action_answer(&json!({"ok": false})).is_err());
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
