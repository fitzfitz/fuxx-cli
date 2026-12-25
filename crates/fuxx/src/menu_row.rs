//! One menu row (the icons chore, 2026-12-04): the shared right-click menu's, the workspace and
//! tab menus' and the sidebar's New menu's rows were each drawn by hand; now each is this row,
//! with an icon slot before its words (empty when it has none, so the words line up), its keys at
//! the right, and its ink: faint when off, the danger colour for the rows that close or trash.
//! Callers add the hover and the click.

use gpui::{Div, ElementId, SharedString, Stateful, div, prelude::*, px};

use crate::icons::{Icon, icon};
use fuxx_ui::theme::UiColors;
use fuxx_ui::theme::hsla;
use fuxx_ui::theme::tokens::text;

/// A row's height, its side padding and corner, and its icon's size.
pub(crate) const ITEM: f32 = 26.0;
const PAD_X: f32 = 8.0;
const RADIUS: f32 = 5.0;
const ICON: f32 = 14.0;

/// What a row shows.
pub(crate) struct RowLook {
    pub icon: Option<Icon>,
    pub label: SharedString,
    /// Its shortcut as the menu shows it (`⌘C`).
    pub keys: Option<SharedString>,
    /// Whether it can be chosen (else drawn faint).
    pub on: bool,
    pub danger: bool,
    /// Lit by the keys or the pointer.
    pub lit: bool,
}

/// The row `look`, as `id`.
pub(crate) fn menu_row(id: impl Into<ElementId>, look: RowLook, ui: &UiColors) -> Stateful<Div> {
    let ink = if !look.on {
        ui.text_faint
    } else if look.danger {
        ui.menu_danger
    } else {
        ui.text
    };
    let icon_ink = if look.on && !look.danger {
        ui.text_dim
    } else {
        ink
    };
    let keys_ink = if look.on { ui.text_dim } else { ui.text_faint };
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(PAD_X))
        .h(px(ITEM))
        .px(px(PAD_X))
        .rounded(px(RADIUS))
        .text_size(px(text::NAME))
        .text_color(hsla(ink))
        .when(look.lit, |row| row.bg(hsla(ui.panel_hover)))
        .child(
            div()
                .flex_none()
                .size(px(ICON))
                .children(look.icon.map(|i| icon(i, px(ICON), hsla(icon_ink)))),
        )
        .child(div().flex_1().min_w(px(0.0)).truncate().child(look.label))
        .children(look.keys.map(|keys| {
            div()
                .flex_none()
                .ml(px(4.0))
                .text_size(px(text::KEYS))
                .text_color(hsla(keys_ink))
                .child(keys)
        }))
}
