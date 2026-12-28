//! A browser tab's picking, without a page (the self-test `fuxx __pane-browser-probe` has the page's side).

use super::*;
use fuxx_workspace::model::TabId;
use gpui::{AppContext, Entity, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;

fn tab(cx: &mut TestAppContext) -> Entity<BrowserTab> {
    cx.new(|cx| BrowserTab::new(TabId(1), Some("http://a.test/".into()), false, cx))
}

fn at(url: &str, loading: bool) -> BarState {
    BarState {
        url: url.into(),
        loading,
        ..BarState::default()
    }
}

fn picked(kind: &str) -> Value {
    json!({ "kind": kind, "pick": {
        "url": "http://a.test/", "title": "", "window": [800, 600],
        "element": { "selector": "#a", "rect": { "x": 0, "y": 0, "width": 1, "height": 1 } },
    } })
}

#[test]
fn a_new_page_ends_picking() {
    let (here, there) = ("http://a.test/", "http://a.test/b");
    for (before, after, ends) in [
        // A link, a reload, and a second link while the first still loads.
        (at(here, false), at(there, true), true),
        (at(here, false), at(here, true), true),
        (at(here, true), at(there, true), true),
        // The page's own `pushState`, its title, and the end of its loading.
        (at(here, false), at(there, false), false),
        (at(here, true), at(here, false), false),
        (at(here, true), at(here, true), false),
    ] {
        let mut cx = TestAppContext::single();
        let tab = tab(&mut cx);
        let on = tab.update(&mut cx, |tab, _| {
            tab.shown = before.clone();
            tab.picking.on = true;
            tab.picking_follows(&after);
            tab.picking()
        });
        assert_eq!(on, !ends, "{before:?} to {after:?}");
    }
}

#[test]
fn the_button_needs_someone_to_ask() {
    let mut cx = TestAppContext::single();
    let tab = tab(&mut cx);
    tab.update(&mut cx, |tab, cx| {
        assert_eq!(tab.pick_button().tip, "Agent tabs can't run on this host");
        let asks = Asks {
            words: Some("Ask claude ⌘↵".into()),
            ..Asks::default()
        };
        tab.set_ask(asks, cx);
        assert_eq!(tab.pick_button().tip, "Point or draw a box (⇧⌘C)");
        // Not without a page.
        assert!(!tab.pick_button().enabled && !tab.pick_button().on);
        tab.picking.on = true;
        assert!(tab.pick_button().on);
        // The workspace has no one to ask any more: it ends.
        tab.set_ask(Asks::default(), cx);
        assert!(!tab.picking());
    });
}

/// What each Ask told.
fn asked(tab: &Entity<BrowserTab>, cx: &mut TestAppContext) -> Rc<RefCell<Vec<PagePart>>> {
    let asked = Rc::new(RefCell::new(vec![]));
    let seen = asked.clone();
    let told = cx.update(|cx| {
        cx.subscribe(tab, move |_, event, _| {
            if let BrowserTabEvent::Ask(part) = event {
                seen.borrow_mut().push(part.clone());
            }
        })
    });
    told.detach();
    asked
}

#[test]
fn ask_is_told_and_only_while_picking() {
    let mut cx = TestAppContext::single();
    let tab = tab(&mut cx);
    let asked = asked(&tab, &mut cx);
    tab.update(&mut cx, |tab, cx| tab.on_said(&picked("ask"), cx));
    cx.run_until_parked();
    assert!(asked.borrow().is_empty(), "nobody is picking");
    tab.update(&mut cx, |tab, cx| {
        tab.picking.on = true;
        tab.on_said(&json!({ "kind": "nonsense" }), cx);
        assert!(tab.picking());
        tab.on_said(&json!({ "kind": "stopped" }), cx);
        assert!(!tab.picking());
        tab.picking.on = true;
        tab.on_said(&picked("ask"), cx);
    });
    cx.run_until_parked();
    let asked = asked.borrow();
    assert_eq!(asked.len(), 1);
    assert!(asked[0].text.contains("Element: #a"), "{}", asked[0].text);
    assert_eq!(asked[0].png, None, "there is no page to take a picture of");
}

#[test]
fn a_second_ask_while_waiting_is_one_ask() {
    let mut cx = TestAppContext::single();
    let tab = tab(&mut cx);
    let asked = asked(&tab, &mut cx);
    tab.update(&mut cx, |tab, cx| {
        tab.picking.on = true;
        tab.on_said(&picked("ask"), cx);
        assert!(!tab.picking(), "it ended the picking");
        tab.on_said(&picked("ask"), cx);
    });
    cx.run_until_parked();
    assert_eq!(asked.borrow().len(), 1);
}

#[test]
fn ask_goes_without_a_slow_source() {
    let mut cx = TestAppContext::single();
    let tab = tab(&mut cx);
    let asked = asked(&tab, &mut cx);
    // A page that never answers with its picture, nor with where the element is written.
    tab.update(&mut cx, |tab, cx| {
        let Some(Said::Ask(picked)) = pick::parse(&picked("ask")) else {
            panic!("not read");
        };
        let found = Found {
            shot: cx.spawn(async |_, _| future::pending().await).shared(),
            lookup: cx.spawn(async |_, _| future::pending().await).shared(),
        };
        tab.send_out(picked, found, cx);
    });
    cx.executor().advance_clock(Duration::from_millis(1900));
    cx.run_until_parked();
    assert!(asked.borrow().is_empty(), "it waits a little");
    cx.executor().advance_clock(Duration::from_millis(200));
    cx.run_until_parked();
    assert_eq!(asked.borrow().len(), 1);
}

#[test]
fn ask_says_where_the_element_is_written() {
    let mut cx = TestAppContext::single();
    let tab = tab(&mut cx);
    let asked = asked(&tab, &mut cx);
    tab.update(&mut cx, |tab, cx| {
        let Some(Said::Ask(picked)) = pick::parse(&picked("ask")) else {
            panic!("not read");
        };
        let source = Source {
            component: Some("Card".into()),
            file: Some("src/Card.tsx".into()),
            line: Some(8),
        };
        let found = Found {
            shot: Task::ready(Some(b"png".to_vec())).shared(),
            lookup: Task::ready(vec![Some(source)]).shared(),
        };
        tab.send_out(picked, found, cx);
    });
    cx.run_until_parked();
    let asked = asked.borrow();
    assert_eq!(asked[0].label, "Card · a.test");
    assert!(asked[0].text.contains("Component: Card, src/Card.tsx:8"));
    assert_eq!(asked[0].png.as_deref(), Some(&b"png"[..]));
}

/// The page's text says where it is; so does what is asked after a comment on the same pick was let go of.
#[test]
fn asked_after_a_comment_it_still_says_where() {
    let mut cx = TestAppContext::single();
    let tab = tab(&mut cx);
    let asked = asked(&tab, &mut cx);
    let closed = json!({ "kind": "card", "card": 1, "url": "http://a.test/", "does": "closed", "number": null,
        "intent": "fix", "words": "", "to": null });
    tab.update(&mut cx, |tab, cx| {
        let source = Source {
            component: Some("Card".into()),
            file: Some("src/Card.tsx".into()),
            line: Some(8),
        };
        tab.picking.on = true;
        tab.picking.lookup = Some(Task::ready(vec![Some(source)]).shared());
        tab.on_said(&picked("comment"), cx);
        tab.on_said(&closed, cx);
        tab.on_said(&picked("ask"), cx);
    });
    cx.run_until_parked();
    let asked = asked.borrow();
    assert!(
        asked[0].text.contains("Component: Card, src/Card.tsx:8"),
        "{}",
        asked[0].text
    );
}
