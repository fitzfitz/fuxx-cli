//! A list's section as one soft rounded group (M11bm): its header on top (a chevron, a title, a count and what the caller
//! puts at its end), its rows under it. A click on the header folds it; the fold moves for `CHEVRON_TURN`, not at all with
//! Reduce Motion. `stuck` says which header stays at a scrolled list's top.
//!
//! Must not: keep whether it is folded, or know what its rows are.

use gpui::{
    Animation, AnimationExt, AnyElement, App, ClickEvent, Div, ElementId, FontWeight, SharedString,
    Stateful, Window, div, prelude::*, px,
};

use crate::components::panel_kit::{CHEVRON_TURN, TEXT, count_pill, turning_chevron};
use crate::theme::UiColors;
use crate::theme::hsla;

/// A group's header, its corners, its edge, and the room between two groups.
pub const HEAD: f32 = 36.0;
pub const RADIUS: f32 = 12.0;
const EDGE: f32 = 1.0;
pub const GAP: f32 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FoldGroup {
    pub id: &'static str,
    pub title: &'static str,
    pub count: usize,
    pub open: bool,
    /// A number of its own for each fold, which then moves once; none: it stands still.
    pub turned: Option<u64>,
    /// Its rows'.
    pub height: f32,
}

impl FoldGroup {
    /// As tall as it is once it stands still.
    pub fn total(&self) -> f32 {
        HEAD + 2.0 * EDGE + if self.open { self.height } else { 0.0 }
    }
}

/// The header alone, as `stuck` pins it.
pub fn fold_header(
    g: &FoldGroup,
    ui: &UiColors,
    end: Option<AnyElement>,
    toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let hover = ui.side_hover;
    div()
        .id(g.id)
        .flex_none()
        .flex()
        .items_center()
        .gap(px(8.0))
        .h(px(HEAD))
        .w_full()
        .pl(px(10.0))
        .pr(px(6.0))
        .rounded(px(RADIUS - EDGE))
        .cursor_pointer()
        .hover(move |s| s.bg(hsla(hover)))
        .on_click(toggle)
        .child(turning_chevron(g.open, g.turned, ui.text_dim))
        .child(
            div()
                .flex_none()
                .text_size(px(TEXT))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(hsla(ui.text))
                .child(g.title),
        )
        .child(count_pill(g.count, g.id, false, ui))
        .child(div().flex_1())
        .children(end)
}

/// The group: `rows` (as tall together as `g.height`) under its header.
pub fn fold_group(
    g: FoldGroup,
    ui: UiColors,
    end: Option<AnyElement>,
    rows: Vec<AnyElement>,
    toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    // The group's own height, room under its last row included.
    let inside = div().flex().flex_col().w_full().h(px(g.height));
    let rows = vec![inside.children(rows).into_any_element()];
    let room = fold_room(g.id, g.open, g.turned, g.height, rows);
    group_box(&ui)
        .child(fold_header(&g, &ui, end, toggle))
        .children(room)
}

/// The room of what folds: `rows` (`height` tall together) while `open`, sliding there once for each `turned` (`FoldGroup`'s).
/// Standing still it is as tall as its rows, so a fold inside it moves what is round it along.
pub fn fold_room(
    id: impl Into<SharedString>,
    open: bool,
    turned: Option<u64>,
    height: f32,
    rows: Vec<AnyElement>,
) -> Option<AnyElement> {
    let inside = div().flex().flex_col().w_full();
    let room = div()
        .flex_none()
        .w_full()
        .overflow_hidden()
        .child(inside.children(rows));
    let Some(n) = turned else {
        return open.then(|| room.into_any_element());
    };
    let (from, to) = if open { (0.0, height) } else { (height, 0.0) };
    let fold = Animation::new(CHEVRON_TURN).with_easing(gpui::ease_out_quint());
    let id = ElementId::NamedInteger(id.into(), n);
    let moving = room.with_animation(id, fold, move |room, t| room.h(px(from + (to - from) * t)));
    Some(moving.into_any_element())
}

/// The group's surface.
pub fn group_box(ui: &UiColors) -> Div {
    div()
        .flex_none()
        .flex()
        .flex_col()
        .w_full()
        .rounded(px(RADIUS))
        .border_1()
        .border_color(hsla(ui.card_border))
        .bg(hsla(ui.side_tab_hover))
}

/// Of groups `heights` tall one under another, `GAP` apart, in a list `scrolled` down: the one whose header stays at the
/// list's top, and how far up its own end pushes that header (0 or less).
pub fn stuck(scrolled: f32, heights: &[f32]) -> Option<(usize, f32)> {
    let mut top = 0.0;
    for (i, height) in heights.iter().enumerate() {
        let end = top + height;
        if scrolled <= top {
            return None;
        }
        if scrolled < end {
            return Some((i, (end - HEAD - 2.0 * EDGE - scrolled).min(0.0)));
        }
        top = end + GAP;
    }
    None
}

#[cfg(test)]
#[path = "fold_group_tests.rs"]
mod tests;
