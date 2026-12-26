//! Tests for the one open overlay.

use std::rc::Rc;

use gpui::{IntoElement, Render, TestAppContext, div};

use super::*;

/// The window's host: its slot, the tabs that are there, and which overlay drew or took ⌘W last.
#[derive(Default)]
struct Host {
    slot: OverlaySlot<Host>,
    tabs: Vec<u64>,
    did: Vec<&'static str>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// A box you type in, that keeps the keyboard when a tab closes under it, and takes ⌘W.
struct TypeBox {
    focus: Option<FocusHandle>,
    alive: Rc<()>,
}

impl Overlay<Host> for TypeBox {
    fn render(host: &mut Host, _: &mut Window, _: &mut Context<Host>) -> Option<AnyElement> {
        host.did.push("box drawn");
        Some(div().into_any_element())
    }

    fn keeps_keyboard(&self, why: Refocus, _: &Window, _: &App) -> Option<FocusHandle> {
        self.focus.clone().filter(|_| why == Refocus::TabClosed)
    }

    fn take_close(host: &mut Host, _: &mut Window, _: &mut Context<Host>) -> bool {
        host.slot.close();
        host.did.push("box closed");
        true
    }
}

/// A menu on a tab.
#[derive(Debug, PartialEq)]
struct Menu {
    tab: u64,
}

impl Overlay<Host> for Menu {
    const CLOSES_WITH_FOCUS: bool = true;

    fn render(host: &mut Host, _: &mut Window, _: &mut Context<Host>) -> Option<AnyElement> {
        host.did.push("menu drawn");
        None
    }

    fn stands(&self, host: &Host) -> bool {
        host.tabs.contains(&self.tab)
    }
}

fn type_box() -> (TypeBox, std::rc::Weak<()>) {
    let alive = Rc::new(());
    let weak = Rc::downgrade(&alive);
    (TypeBox { focus: None, alive }, weak)
}

#[test]
fn opening_replaces_what_was_open() {
    let mut slot = OverlaySlot::<Host>::default();
    assert!(!slot.is_open());
    let (first, alive) = type_box();
    assert_eq!(Rc::strong_count(&first.alive), 1);
    slot.open(first);
    assert!(slot.is_open() && slot.is::<TypeBox>());
    slot.open(Menu { tab: 1 });
    assert!(alive.upgrade().is_none(), "the box went, and what it owned");
    assert!(slot.is::<Menu>() && !slot.is::<TypeBox>());
    slot.close();
    assert!(!slot.is_open());
}

#[test]
fn take_gives_back_only_its_own_type() {
    let mut slot = OverlaySlot::<Host>::default();
    slot.open(Menu { tab: 1 });
    assert!(slot.take::<TypeBox>().is_none());
    assert!(slot.is_open(), "another type's stays open");
    slot.get_mut::<Menu>().expect("a menu").tab = 2;
    assert_eq!(slot.get::<Menu>(), Some(&Menu { tab: 2 }));
    assert_eq!(slot.take::<Menu>(), Some(Menu { tab: 2 }));
    assert!(!slot.is_open());
}

#[test]
fn closing_with_focus_spares_the_boxes() {
    let mut slot = OverlaySlot::<Host>::default();
    slot.open(type_box().0);
    slot.close_with_focus();
    assert!(slot.is_open(), "a box ends on losing the keyboard itself");
    slot.open(Menu { tab: 1 });
    slot.close_with_focus();
    assert!(!slot.is_open());
}

#[test]
fn an_overlay_about_something_gone_falls() {
    let mut host = Host {
        tabs: vec![1],
        ..Host::default()
    };
    assert!(host.slot.stands(&host), "none open: nothing falls");
    host.slot.open(Menu { tab: 1 });
    assert!(host.slot.stands(&host));
    host.tabs.clear();
    assert!(!host.slot.stands(&host));
    host.slot.open(type_box().0);
    assert!(host.slot.stands(&host), "one about nothing in particular");
}

/// The host hears once that one fell (its keyboard may be nobody's); one closed or replaced on purpose is no fall.
#[test]
fn a_fall_is_told_once() {
    let mut slot = OverlaySlot::<Host>::default();
    slot.fall();
    assert!(!slot.take_fallen(), "none open: nothing fell");
    slot.open(Menu { tab: 1 });
    slot.close();
    assert!(!slot.take_fallen());
    slot.open(Menu { tab: 1 });
    slot.fall();
    assert!(!slot.is_open());
    assert!(slot.take_fallen());
    assert!(!slot.take_fallen(), "told once");
    slot.open(Menu { tab: 1 });
    slot.fall();
    slot.open(type_box().0);
    assert!(!slot.take_fallen(), "the next one has the keyboard");
}

#[test]
fn keeps_keyboard_defaults_to_no() {
    let mut cx = TestAppContext::single();
    let window = cx.add_window(|_, _| Host::default());
    window
        .update(&mut cx, |host, window, cx| {
            let ask = |host: &Host, why, window: &Window, cx: &App| {
                host.slot.keeps_keyboard(why, window, cx)
            };
            assert!(ask(host, Refocus::Any, window, cx).is_none(), "none open");
            host.slot.open(Menu { tab: 1 });
            assert!(ask(host, Refocus::TabClosed, window, cx).is_none());
            let focus = cx.focus_handle();
            let mut open = type_box().0;
            open.focus = Some(focus.clone());
            host.slot.open(open);
            assert!(ask(host, Refocus::Any, window, cx).is_none());
            assert_eq!(ask(host, Refocus::TabClosed, window, cx), Some(focus));
        })
        .unwrap();
}

/// The host is lent whole to the open one's own functions, so it can close itself in them.
#[test]
fn the_render_function_is_the_open_ones() {
    let mut cx = TestAppContext::single();
    let window = cx.add_window(|_, _| Host::default());
    window
        .update(&mut cx, |host, window, cx| {
            assert!(host.slot.render_fn().is_none() && host.slot.close_fn().is_none());
            host.slot.open(Menu { tab: 1 });
            let render = host.slot.render_fn().expect("a menu's");
            assert!(render(host, window, cx).is_none());
            let close = host.slot.close_fn().expect("a menu's");
            assert!(!close(host, window, cx), "it doesn't take ⌘W");
            assert!(host.slot.is_open());
            host.slot.open(type_box().0);
            let render = host.slot.render_fn().expect("a box's");
            assert!(render(host, window, cx).is_some());
            let close = host.slot.close_fn().expect("a box's");
            assert!(close(host, window, cx));
            assert!(!host.slot.is_open());
            assert_eq!(host.did, ["menu drawn", "box drawn", "box closed"]);
        })
        .unwrap();
}
