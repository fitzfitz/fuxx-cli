//! The rows of a list you pick from while typing (the palette, the branch switcher, the agent box's and the + menu's
//! lists): an item's row, its name with the matched letters, and how tall the list may be. Must not: know what is picked.

use gpui::{Div, FontWeight, HighlightStyle, StyledText, div, prelude::*, px};

use crate::marks::MARK_SLOT;
use crate::theme::tokens::text;
use crate::theme::{UiColors, hsla};
use fuxx_text::fuzzy::byte_ranges;

/// A row's height.
pub const ROW: f32 = 28.0;
/// Wider than the Help panel: a row holds a name, a folder or keys.
pub const PANEL_WIDTH: f32 = 600.0;
/// The list's tallest; it also keeps `LIST_BOTTOM` from the window's bottom, but is never
/// shorter than `LIST_MIN`.
const LIST_MAX: f32 = 420.0;
const LIST_MIN: f32 = 120.0;
const LIST_BOTTOM: f32 = 200.0;
/// The room between a row's icon slot and its name.
const SLOT_GAP: f32 = 8.0;

/// How tall the list may grow in a window `window_h` tall.
pub fn list_max_height(window_h: f32) -> f32 {
    (window_h - LIST_BOTTOM).clamp(LIST_MIN, LIST_MAX)
}

/// An item's row (not a workspace's): `ROW` tall, its icon slot (empty but for a file's or a
/// setting's icon, so the names line up), filled `row_active` while chosen, `panel_hover` under
/// the pointer.
pub fn item_row(chosen: bool, ui: &UiColors, icon: Option<Div>) -> Div {
    let hover = ui.panel_hover;
    item_frame(chosen, ui, icon).when(!chosen, |row| row.hover(move |s| s.bg(hsla(hover))))
}

/// `item_row` without the hover fill: a row that can't be chosen (the branch switcher's).
pub fn item_frame(chosen: bool, ui: &UiColors, icon: Option<Div>) -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .h(px(ROW))
        .px(px(8.0))
        .rounded(px(6.0))
        .text_size(px(text::NAME))
        .when(chosen, |row| row.bg(hsla(ui.row_active)))
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .w(px(MARK_SLOT))
                .mr(px(SLOT_GAP))
                .children(icon),
        )
}

/// `text` with the chars at `positions` semibold.
pub fn highlighted(text: &str, positions: &[usize]) -> StyledText {
    let matched = HighlightStyle {
        font_weight: Some(FontWeight::SEMIBOLD),
        ..Default::default()
    };
    let ranges = byte_ranges(text, positions);
    StyledText::new(text.to_string()).with_highlights(ranges.into_iter().map(|r| (r, matched)))
}

/// A row's name, cut at its end, the matched letters (char `positions`) semibold; medium while
/// chosen.
pub fn name_cell(name: &str, positions: &[usize], chosen: bool) -> Div {
    div()
        .flex_1()
        .min_w(px(0.0))
        .truncate()
        .when(chosen, |cell| cell.font_weight(FontWeight::MEDIUM))
        .child(highlighted(name, positions))
}

#[cfg(test)]
#[path = "pick_rows_tests.rs"]
mod tests;
