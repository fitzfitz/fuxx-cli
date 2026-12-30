use gpui::{
    AnyView, Bounds, Context, Entity, Pixels, Render, StyleRefinement, TestAppContext, Window,
    bounds, div, point, prelude::*, px, size,
};

use super::*;
use crate::components::popup::{Placement, placed};

fn at(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
    bounds(point(px(x), px(y)), size(px(w), px(h)))
}

fn all(b: Bounds<Pixels>, radius: f32) -> Area {
    Area {
        bounds: b,
        gives: Gives::All { radius: px(radius) },
    }
}

/// What the test window draws.
#[derive(Clone, Copy, PartialEq)]
enum Shows {
    Nothing,
    /// A popup that says nothing of itself.
    Plain,
    /// Two surfaces of different heights in one popup.
    Two,
    Strip,
    /// Two popups from one place in the code, with no id between them.
    Twins,
}

struct Popups(Shows);

impl Render for Popups {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let place = || Placement::at(point(px(20.0), px(30.0))).over();
        let panel = |id: &'static str, h: f32| {
            div()
                .id(id)
                .border_1()
                .p(px(6.0))
                .w(px(50.0))
                .h(px(h))
                .child(surface(px(8.0), px(1.0)))
        };
        let shown = match self.0 {
            Shows::Nothing => None,
            Shows::Plain => Some(placed(place(), div().w(px(100.0)).h(px(40.0)))),
            Shows::Two => Some(placed(
                place(),
                div()
                    .flex()
                    .items_end()
                    .gap(px(5.0))
                    .child(panel("low", 40.0))
                    .child(panel("high", 60.0)),
            )),
            Shows::Strip => Some(
                div()
                    .absolute()
                    .left(px(7.0))
                    .top(px(0.0))
                    .w(px(6.0))
                    .h(px(90.0))
                    .child(strip())
                    .into_any_element(),
            ),
            Shows::Twins => Some(
                div()
                    .children([1.0, 2.0].map(|n| placed(place(), div().w(px(n * 10.0)).h(px(9.0)))))
                    .into_any_element(),
            ),
        };
        div().size_full().children(shown)
    }
}

/// Draws `inner` from GPUI's cache, as the panes' tabs are.
struct Cached(Entity<Popups>, u32);

impl Render for Cached {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let whole = StyleRefinement::default().size_full();
        div()
            .size_full()
            .child(AnyView::from(self.0.clone()).cached(whole))
            .child(format!("{}", self.1))
    }
}

#[gpui::test]
fn an_area_lasts_as_long_as_what_is_drawn_there(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| Popups(Shows::Nothing));
    let mut show = |shows| {
        view.update(cx, |v, cx| {
            v.0 = shows;
            cx.notify();
        });
        cx.run_until_parked();
        areas()
    };
    assert_eq!(show(Shows::Nothing), []);
    assert_eq!(show(Shows::Plain), [all(at(20.0, 30.0, 100.0, 40.0), 10.0)]);
    assert_eq!(
        show(Shows::Two),
        [
            all(at(20.0, 50.0, 50.0, 40.0), 8.0),
            all(at(75.0, 30.0, 50.0, 60.0), 8.0)
        ],
        "each surface its own, not the box round both"
    );
    assert_eq!(
        show(Shows::Strip),
        [Area {
            bounds: at(7.0, 0.0, 6.0, 90.0),
            gives: Gives::Presses
        }]
    );
    assert_eq!(show(Shows::Nothing), []);
}

#[gpui::test]
fn a_popup_in_a_view_drawn_from_the_cache_keeps_its_area(cx: &mut TestAppContext) {
    let inner = cx.new(|_| Popups(Shows::Two));
    let (outer, cx) = cx.add_window_view(|_, _| Cached(inner.clone(), 0));
    let drawn = areas();
    assert_eq!(drawn.len(), 2);
    for _ in 0..3 {
        outer.update(cx, |v, cx| {
            v.1 += 1;
            cx.notify();
        });
        cx.run_until_parked();
        assert_eq!(areas(), drawn);
    }
    inner.update(cx, |v, cx| {
        v.0 = Shows::Nothing;
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(areas(), []);
}

#[gpui::test]
fn a_watcher_hears_a_change_and_only_a_change(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| Popups(Shows::Nothing));
    let heard: Rc<RefCell<Vec<usize>>> = Rc::default();
    let log = heard.clone();
    let watcher: Rc<dyn Fn()> = Rc::new(move || log.borrow_mut().push(areas().len()));
    watch(&watcher);
    let mut show = |shows| {
        view.update(cx, |v, cx| {
            v.0 = shows;
            cx.notify();
        });
        cx.run_until_parked();
        std::mem::take(&mut *heard.borrow_mut())
    };
    assert_eq!(show(Shows::Plain), [1]);
    assert!(show(Shows::Plain).is_empty(), "drawn again where it was");
    assert_eq!(show(Shows::Nothing), [0], "told in the frame it goes");
    drop(watcher);
    assert!(show(Shows::Plain).is_empty());
}

/// One of them would lose its area without a word, and the page would cover it.
#[gpui::test]
#[should_panic(expected = "two areas over the page share the id")]
fn two_popups_of_one_id_are_told_apart_by_nobody(cx: &mut TestAppContext) {
    let (_, cx) = cx.add_window_view(|_, _| Popups(Shows::Twins));
    cx.run_until_parked();
}
