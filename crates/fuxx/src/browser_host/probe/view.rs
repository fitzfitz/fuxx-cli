//! The self-test window's root: a placeholder the page is placed over, and an overlay drawn over it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::{
    Bounds, Context, DispatchPhase, FocusHandle, IntoElement, KeyDownEvent, MouseMoveEvent, Pixels,
    Point, Render, Window, canvas, div, point, prelude::*, px, rgb, size,
};

use fuxx_browser_ui::webkit::PaneWebView;

/// The placeholder before and after its bounds change.
pub(super) fn first_place() -> Bounds<Pixels> {
    Bounds::new(point(px(100.0), px(80.0)), size(px(400.0), px(300.0)))
}

pub(super) fn second_place() -> Bounds<Pixels> {
    Bounds::new(point(px(60.0), px(120.0)), size(px(520.0), px(260.0)))
}

/// A GPUI overlay drawn over part of the placeholder (as a menu or the rename box would be).
pub(super) fn overlay_place() -> Bounds<Pixels> {
    Bounds::new(point(px(100.0), px(150.0)), size(px(200.0), px(100.0)))
}

/// The probe window's root: a placeholder whose `canvas` places the web view, and maybe an
/// overlay over it.
pub(super) struct ProbeView {
    pub(super) web: Rc<PaneWebView>,
    pub(super) placeholder: Bounds<Pixels>,
    pub(super) overlay: bool,
    /// The hide rule: the web view hides while the overlay shows.
    pub(super) hide_under_overlay: bool,
    /// The bounds the placeholder's prepaint last placed the web view at.
    pub(super) placed: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// Where GPUI saw the mouse move, in GPUI's coordinates.
    pub(super) moves: Rc<RefCell<Vec<Point<Pixels>>>>,
    /// The keys GPUI saw go down.
    pub(super) keys: Rc<RefCell<Vec<String>>>,
    /// GPUI's keyboard focus, and the key context of what has it (`Terminal`: fuxx binds ⌘C
    /// there; `BrowserTab`: ⌃Tab and the browser keys, nothing of the page's editing).
    pub(super) focus: FocusHandle,
    pub(super) context: &'static str,
}

impl Render for ProbeView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let web = self.web.clone();
        let placed = self.placed.clone();
        let moves = self.moves.clone();
        let keys = self.keys.clone();
        let hidden = self.overlay && self.hide_under_overlay;
        let p = self.placeholder;
        let o = overlay_place();
        div()
            .size_full()
            .relative()
            .track_focus(&self.focus)
            .key_context(self.context)
            .bg(rgb(0x1e1e2e))
            .child(
                div()
                    .absolute()
                    .left(p.origin.x)
                    .top(p.origin.y)
                    .w(p.size.width)
                    .h(p.size.height)
                    .child(
                        canvas(
                            move |bounds, window, _| {
                                web.place(bounds, window.viewport_size().height, hidden);
                                placed.set(Some(bounds));
                            },
                            move |_, _, window, _| {
                                window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, _| {
                                    if phase == DispatchPhase::Bubble {
                                        moves.borrow_mut().push(e.position);
                                    }
                                });
                                window.on_key_event(move |e: &KeyDownEvent, phase, _, _| {
                                    if phase == DispatchPhase::Bubble {
                                        keys.borrow_mut().push(e.keystroke.to_string());
                                    }
                                });
                            },
                        )
                        .size_full(),
                    ),
            )
            .when(self.overlay, |d| {
                d.child(
                    div()
                        .absolute()
                        .left(o.origin.x)
                        .top(o.origin.y)
                        .w(o.size.width)
                        .h(o.size.height)
                        .bg(rgb(0xf38ba8)),
                )
            })
    }
}
