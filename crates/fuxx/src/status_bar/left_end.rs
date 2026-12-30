//! An item at the status bar's left end (M11bo): its icon and its words, lit while its popover hangs from it. Must not: know
//! what the words say, or what a click does.

use std::cell::Cell;
use std::rc::Rc;

use super::{GROUND, GROUND_RADIUS};
use fuxx_ui::components::figures::tabular;
use fuxx_ui::icons::{Icon, icon};
use fuxx_ui::theme::tokens::size::BOTTOM_ROW;
use fuxx_ui::theme::{UiColors, hsla};
use gpui::{Bounds, Div, MouseButton, MouseDownEvent, Pixels, Stateful, div, prelude::*, px};

/// The icon, and the space between it and the words.
pub const LEFT_ICON: f32 = 12.0;
pub const LEFT_GAP: f32 = 6.0;

/// How far an open item's ground reaches round it at its sides.
const GROUND_X: f32 = 7.0;

/// How wide an item with `words` (their width; 0: none) is drawn.
pub(super) fn left_width(words: f32) -> f32 {
    match words > 0.0 {
        true => LEFT_ICON + LEFT_GAP + words,
        false => LEFT_ICON,
    }
}

/// `at` gets where it is drawn: a press there isn't "outside" its popover.
pub(super) fn left_item(
    id: &'static str,
    kind: Icon,
    words: Option<String>,
    open: bool,
    at: Rc<Cell<Option<Bounds<Pixels>>>>,
    ui: UiColors,
) -> Stateful<Div> {
    let color = if open { ui.text } else { ui.text_dim };
    let ground = div()
        .absolute()
        .left(px(-GROUND_X))
        .right(px(-GROUND_X))
        .top(px((BOTTOM_ROW - GROUND) / 2.0))
        .h(px(GROUND))
        .rounded(px(GROUND_RADIUS))
        .bg(hsla(ui.row_active));
    let place = gpui::canvas(move |b, _, _| at.set(Some(b)), |_, _, _, _| {})
        .absolute()
        .size_full();
    let words = words.map(|words| {
        div()
            .relative()
            .flex_none()
            .whitespace_nowrap()
            .font_features(tabular())
            .child(words)
    });
    div()
        .id(id)
        .relative()
        .flex_none()
        .flex()
        .items_center()
        .h(px(BOTTOM_ROW))
        .gap(px(LEFT_GAP))
        .cursor_pointer()
        .text_color(hsla(color))
        .hover(move |s| s.text_color(hsla(ui.text)))
        .children(open.then_some(ground))
        .child(icon(kind, px(LEFT_ICON), hsla(color)))
        .child(place)
        .children(words)
        .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| {
            cx.stop_propagation()
        })
}
