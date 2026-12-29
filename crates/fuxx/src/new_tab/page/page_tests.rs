//! The page in a window: what the keyboard leaving it does, and a click while its list changes under the pointer.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{Modifiers, TestAppContext, VisualTestContext, point, px};

use super::*;
use crate::new_tab::last::LastThing;
use crate::new_tab::page::tab_item::Whereabouts;
use fuxx_ui::components::name_input::Cancel;
use fuxx_ui::typeface::Typeface;

type Said = Rc<RefCell<Vec<&'static str>>>;

fn web(url: &str) -> LastRow {
    LastRow {
        thing: LastThing::Page {
            url: url.into(),
            title: url.into(),
            seen: 1,
        },
        when: "Just now".into(),
    }
}

/// A page with the keyboard, and what it says; each time it is looked at it is told `news`.
fn page(
    cx: &mut TestAppContext,
    news: Vec<LastRow>,
) -> (Entity<NewTabPage>, Said, &mut VisualTestContext) {
    cx.update(|cx| {
        let typeface = Typeface::read(cx, &[]);
        cx.set_global(typeface);
    });
    let (page, cx) = cx.add_window_view(|window, cx| {
        let origin = Origin::at(None, Whereabouts::default(), true);
        NewTabPage::new(origin, Vec::new(), Vec::new(), window, cx)
    });
    let said = Said::default();
    let says = said.clone();
    cx.update(|window, cx| {
        window.activate_window();
        cx.subscribe(&page, move |page, event, cx| match event {
            NewTabPageEvent::Pick(Choice::Url(url)) if url == "https://a.dev" => {
                says.borrow_mut().push("a")
            }
            NewTabPageEvent::Pick(_) => says.borrow_mut().push("another"),
            NewTabPageEvent::Back => says.borrow_mut().push("back"),
            NewTabPageEvent::Looked if news.is_empty() => {}
            NewTabPageEvent::Looked => {
                page.update(cx, |page, cx| page.set_known(Vec::new(), news.clone(), cx))
            }
        })
        .detach();
    });
    (page, said, cx)
}

fn focus(page: &Entity<NewTabPage>, cx: &mut VisualTestContext) {
    cx.update(|window, cx| page.focus_handle(cx).focus(window, cx));
    cx.run_until_parked();
}

#[gpui::test]
fn another_app_in_front_leaves_the_page_alone(cx: &mut TestAppContext) {
    let (page, said, cx) = page(cx, Vec::new());
    focus(&page, cx);
    cx.deactivate_window();
    assert!(said.borrow().is_empty(), "nothing typed: it stays open");
    // Escape is still the way back.
    focus(&page, cx);
    cx.dispatch_action(Cancel);
    assert_eq!(*said.borrow(), ["back"]);
}

#[gpui::test]
fn a_click_picks_what_was_pressed(cx: &mut TestAppContext) {
    let news = vec![web("https://new.dev"), web("https://a.dev")];
    let (page, said, cx) = page(cx, news);
    // It shows without the keyboard (another pane has it), so what it lists may be old.
    page.update(cx, |page, cx| {
        page.set_known(
            Vec::new(),
            vec![web("https://a.dev"), web("https://b.dev")],
            cx,
        )
    });
    cx.run_until_parked();
    let spot = cx.read(|cx| {
        let spots = &page.read(cx).shown.spots;
        let a = spots.iter().find(|s| s.lit == Lit::Last(0));
        a.expect("a.dev shows").bounds.center()
    });
    let at = point(px(spot.x), px(spot.y));
    // The press gives it the keyboard: it is told what is new before the button is up.
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    assert_eq!(*said.borrow(), ["a"]);
}
