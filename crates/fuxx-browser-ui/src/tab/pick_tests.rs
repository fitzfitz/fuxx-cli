//! A browser tab's picking, without a page (the self-test `fuxx __pane-browser-probe` has the page's side).

use super::*;
use fuxx_workspace::model::TabId;
use gpui::{AppContext, Entity, TestAppContext};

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
        tab.set_ask(Some("Ask claude ⌘↵".into()), cx);
        assert_eq!(tab.pick_button().tip, "Point or draw a box (⇧⌘C)");
        // Not without a page.
        assert!(!tab.pick_button().enabled && !tab.pick_button().on);
        tab.picking.on = true;
        assert!(tab.pick_button().on);
        // The workspace has no one to ask any more: it ends.
        tab.set_ask(None, cx);
        assert!(!tab.picking());
    });
}

#[test]
fn ask_is_told_and_only_while_picking() {
    let mut cx = TestAppContext::single();
    let tab = tab(&mut cx);
    let asked = std::rc::Rc::new(std::cell::RefCell::new(vec![]));
    let seen = asked.clone();
    let _told = cx.update(|cx| {
        cx.subscribe(&tab, move |_, event, _| {
            if let BrowserTabEvent::Ask(picked) = event {
                seen.borrow_mut().push(picked.url.clone());
            }
        })
    });
    tab.update(&mut cx, |tab, cx| tab.on_said(&picked("ask"), cx));
    assert!(asked.borrow().is_empty(), "nobody is picking");
    tab.update(&mut cx, |tab, cx| {
        tab.picking.on = true;
        tab.on_said(&json!({ "kind": "nonsense" }), cx);
        tab.on_said(&picked("selected"), cx);
        tab.on_said(&picked("ask"), cx);
    });
    assert_eq!(*asked.borrow(), ["http://a.test/"]);
    tab.update(&mut cx, |tab, cx| {
        assert!(tab.picking());
        tab.on_said(&json!({ "kind": "stopped" }), cx);
        assert!(!tab.picking());
    });
}
