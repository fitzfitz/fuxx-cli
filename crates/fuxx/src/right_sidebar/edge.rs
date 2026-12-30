//! The right sidebar's width: what it may be, what a window has room for, the edge that resizes it, and the corners it
//! rounds while it slides.

use gpui::{
    AnyElement, Context, DispatchPhase, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Window, canvas, div, prelude::*, px,
};

use crate::panes;
use crate::workspace::Workspace;
use fuxx_ui::components::over_page;
use fuxx_ui::theme::UiColors;
use fuxx_ui::theme::tokens::size::{
    CARD_INSET, CARD_RADIUS, DIVIDER_ACTIVE, HAIRLINE, RIGHT_SIDEBAR_DEFAULT_WIDTH,
    RIGHT_SIDEBAR_MAX_WIDTH, RIGHT_SIDEBAR_MIN_WIDTH,
};

/// A width it can take: within 220–560 pt (the default for a missing or odd one).
pub fn clamp(width: Option<f32>) -> f32 {
    match width {
        Some(w) if w.is_finite() => w.clamp(RIGHT_SIDEBAR_MIN_WIDTH, RIGHT_SIDEBAR_MAX_WIDTH),
        _ => RIGHT_SIDEBAR_DEFAULT_WIDTH,
    }
}

/// The narrowest the pane cards get for the right sidebar (there's no pane minimum elsewhere).
pub const PANE_COLUMN_MIN: f32 = 200.0;

/// How wide it is drawn: its `width`, less what a window `window_width` wide needs to keep the
/// panes `PANE_COLUMN_MIN` wide beside a left sidebar `left` wide (0 when hidden), in the one
/// card (M11al §3.1): flush against a shown sidebar, else `CARD_INSET` from the window's left;
/// `CARD_INSET` from its right; less the card's 1 px left edge (inside which the panes are
/// counted) and the 1 px hairline between the panes and it. Never less than none. The saved
/// width stays as chosen.
pub fn drawn_width(width: f32, window_width: f32, left: f32) -> f32 {
    let left_inset = if left > 0.0 { 0.0 } else { CARD_INSET };
    let room = window_width - left - PANE_COLUMN_MIN - left_inset - CARD_INSET - 2.0 * HAIRLINE;
    width.min(room.max(0.0))
}

/// Its width with the pointer at `x`, on the middle of the hairline at its left, in a window
/// `window_width` wide (it ends where the card does, `CARD_INSET` short of the window's right).
pub fn width_for_edge(window_width: f32, x: f32) -> f32 {
    clamp(Some(window_width - CARD_INSET - x - HAIRLINE / 2.0))
}

/// While it slides (M11al §6.7): the canvas outside the card's `top` (else bottom) right
/// `CARD_RADIUS` curve, laid in the card over the sliding panel. The card clips its inside to a
/// rectangle (GPUI's mask has no corners), so the panel, cut square at the card's right edge,
/// would show past that curve. A ring of canvas `CARD_RADIUS` thick, its inner edge on the
/// card's outer curve, covers it; the card's own edge is drawn over it after. Placed from the
/// card's inside (its 1 px edge in), and twice its outer radius square so GPUI doesn't shrink
/// that radius to fit; its straight parts lie outside the card, where the clip hides them.
pub(super) fn corner_cap(top: bool, canvas: gpui::Hsla) -> gpui::Div {
    let ring = CARD_RADIUS;
    let outer = CARD_RADIUS + ring;
    let cap = div()
        .absolute()
        .size(px(2.0 * outer))
        .right(px(-(ring + HAIRLINE)))
        .border_r(px(ring))
        .border_color(canvas);
    if top {
        cap.top(px(-(ring + HAIRLINE)))
            .border_t(px(ring))
            .rounded_tr(px(outer))
    } else {
        cap.bottom(px(-(ring + HAIRLINE)))
            .border_b(px(ring))
            .rounded_br(px(outer))
    }
}

impl Workspace {
    /// Whether it is open and drawn (not too narrow a window): its toggle is then at its strip's
    /// right end, not on the top-right pane's bar (chore 2026-12-08).
    pub(crate) fn right_sidebar_drawn(&self, window: &Window) -> bool {
        !self.right_sidebar.hidden && self.right_sidebar_drawn_width(window) > 0.0
    }

    /// How wide the right sidebar is drawn this frame: as chosen, unless the window is too narrow
    /// to leave the panes `PANE_COLUMN_MIN` beside it and the left sidebar (`drawn_width`).
    pub(crate) fn right_sidebar_drawn_width(&self, window: &Window) -> f32 {
        let left = if self.sidebar.hidden {
            0.0
        } else {
            self.sidebar.width
        };
        let window_width = f32::from(window.viewport_size().width);
        drawn_width(self.right_sidebar.width, window_width, left)
    }

    /// The 6 pt grab strip centred on the hairline left of the right sidebar, the card's full
    /// height (M11al §6.7, as a split's): drag it to resize the sidebar. A 2 px accent line shows
    /// in its middle on hover and while dragging; while dragging, the whole window follows the
    /// mouse until release (as the left sidebar's edge does).
    pub(super) fn render_right_resize_edge(
        &self,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let resizing = self.right_sidebar.resizing;
        let this = cx.entity().downgrade();
        let follow = canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                if !resizing {
                    return;
                }
                // Window-wide, not tied to the strip, so a fast move off it keeps resizing.
                let moved = this.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    let window_width = f32::from(window.viewport_size().width);
                    moved
                        .update(cx, |this, cx| {
                            // Released where no mouse-up reached us (e.g. outside the window).
                            if event.dragging() {
                                let x = f32::from(event.position.x);
                                this.resize_right_sidebar(window_width, x, cx)
                            } else {
                                this.end_right_resize(cx)
                            }
                        })
                        .ok();
                });
                let released = this.clone();
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                        released
                            .update(cx, |this, cx| this.end_right_resize(cx))
                            .ok();
                    }
                });
            },
        )
        .absolute()
        .size_0();
        div()
            .id("right-sidebar-resize")
            .group("right-sidebar-edge")
            .absolute()
            .top_0()
            .bottom_0()
            .left(px((HAIRLINE - panes::GRAB) / 2.0))
            .w(px(panes::GRAB))
            .cursor_col_resize()
            .child(over_page::strip())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                    cx.stop_propagation(); // not a click in the sidebar
                    this.right_sidebar.resizing = true;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(px(panes::accent_offset(panes::GRAB)))
                    .w(px(DIVIDER_ACTIVE))
                    .bg(crate::panes::resize_line(&ui))
                    .when(!resizing, |line| {
                        line.invisible()
                            .group_hover("right-sidebar-edge", |style| style.visible())
                    }),
            )
            .child(follow)
            .into_any_element()
    }

    /// The right sidebar's left edge follows the mouse (it ends at the window's right).
    pub(crate) fn resize_right_sidebar(
        &mut self,
        window_width: f32,
        x: f32,
        cx: &mut Context<Self>,
    ) {
        let width = width_for_edge(window_width, x);
        if width != self.right_sidebar.width {
            self.right_sidebar.width = width;
            cx.notify();
        }
    }

    fn end_right_resize(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.right_sidebar.resizing) {
            self.save(); // once per drag, not on every move
            cx.notify();
        }
    }
}
