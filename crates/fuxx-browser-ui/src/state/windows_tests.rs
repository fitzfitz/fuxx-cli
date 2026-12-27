use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::*;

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
