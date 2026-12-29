//! The Network view's rows' parts: a line, its chevron, its name and its cells. Must not: know what a line says.

use fuxx_ui::components::figures::tabular;
use fuxx_ui::icons::{Icon, icon};
use fuxx_ui::theme::{UiColors, hsla};
use fuxx_workspace::model::TabId;
use gpui::{ClickEvent, Context, SharedString, Window, div, prelude::*, px};

use super::TEXT;
use super::popover::Fold;
use crate::workspace::Workspace;

const ROW: f32 = 26.0;
pub(super) const CHEVRON: f32 = 12.0;

/// A row of the resources popover (either view): `ROW` tall, its numbers tabular, `hover`'s
/// fill under the pointer.
pub(super) fn row_base(
    id: impl Into<gpui::ElementId>,
    hover: alacritty_terminal::vte::ansi::Rgb,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .h(px(ROW))
        .px(px(8.))
        .rounded(px(6.))
        .flex()
        .items_center()
        .text_size(px(TEXT))
        .font_features(tabular())
        .hover(move |s| s.bg(hsla(hover)))
}

/// A row's chevron: down when it's open.
pub(super) fn chevron(open: bool, ui: UiColors) -> gpui::Svg {
    let glyph = if open {
        Icon::ChevronDown
    } else {
        Icon::ChevronRight
    };
    icon(glyph, px(CHEVRON), hsla(ui.text_dim))
}

/// A row's name, cut short with `…` when it doesn't fit.
pub(super) fn row_name(text: SharedString, color: alacritty_terminal::vte::ansi::Rgb) -> gpui::Div {
    div()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .text_color(hsla(color))
        .child(text)
}

/// A click that opens or closes row `key` (both views share what's open).
pub(super) fn toggle_row(
    key: Fold,
    cx: &Context<Workspace>,
) -> impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static {
    cx.listener(move |this: &mut Workspace, _: &ClickEvent, _, cx| {
        this.resources.folds.toggle(key);
        cx.notify();
    })
}

/// A tab row's chevron, opening or closing it.
pub(super) fn tab_opener(
    id: impl Into<gpui::ElementId>,
    tab: TabId,
    open: bool,
    ui: UiColors,
    cx: &Context<Workspace>,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .cursor_pointer()
        .child(chevron(open, ui))
        .on_click(toggle_row(Fold::Tab(tab), cx))
}

/// A tab row's icon and name: a click goes to the tab (`go_to_bar_tab`).
pub(super) fn tab_link(
    id: impl Into<gpui::ElementId>,
    tab: TabId,
    agent: bool,
    label: SharedString,
    ui: UiColors,
    cx: &Context<Workspace>,
) -> gpui::Stateful<gpui::Div> {
    let glyph = match agent {
        true => Icon::Bot,
        false => Icon::Terminal,
    };
    div()
        .id(id)
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(6.))
        .cursor_pointer()
        .child(icon(glyph, px(12.), hsla(ui.text_dim)))
        .child(row_name(label, ui.text))
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            cx.stop_propagation();
            this.go_to_bar_tab(tab, window, cx);
        }))
}

/// A right-aligned column cell `width` wide.
pub(super) fn cell(text: impl Into<SharedString>, width: f32) -> gpui::Div {
    div()
        .w(px(width))
        .flex_none()
        .flex()
        .justify_end()
        .child(text.into())
}
