//! A popover's frame over the status bar: its header, its gauges, the list that scrolls under them and the foot line, at
//! most 60% of the window's height. Must not: know what is in it.

use alacritty_terminal::vte::ansi::Rgb;
use fuxx_ui::components::popup::{self, Placement};
use fuxx_ui::theme::tokens::text;
use fuxx_ui::theme::{UiColors, hsla, mix};
use gpui::{
    Anchor, AnyElement, Div, FontWeight, ScrollHandle, Stateful, div, point, prelude::*, px,
};

use crate::status_bar::TEXT;

const WIDTH: f32 = 440.0;
pub(crate) const HEADER: f32 = 38.0;
const RADIUS: f32 = 14.0;
/// The most of the window's height it takes.
const MOST: f32 = 0.6;

pub(in crate::status_bar) struct Frame {
    pub id: &'static str,
    /// Its title (or views), and what stands at the header's end.
    pub title: AnyElement,
    pub beside: Option<String>,
    pub gauges: Option<AnyElement>,
    pub list: Vec<AnyElement>,
    pub foot: Option<AnyElement>,
}

/// `scroll`: how far its list is scrolled.
pub(in crate::status_bar) fn frame(
    f: Frame,
    scroll: &ScrollHandle,
    ui: UiColors,
    window_h: f32,
) -> Stateful<Div> {
    let rule = hsla(lift(&ui, 0.07));
    let beside = f.beside.map(|words| {
        div()
            .flex_none()
            .text_size(px(text::META))
            .text_color(hsla(ui.text_dim))
            .child(words)
    });
    let header = div()
        .flex_none()
        .flex()
        .items_center()
        .justify_between()
        .h(px(HEADER))
        .px(px(16.0))
        .font_weight(FontWeight::SEMIBOLD)
        .child(f.title)
        .children(beside.map(|b| b.font_weight(FontWeight::NORMAL)));
    let list = div()
        .id("rows")
        .min_h_0()
        .flex()
        .flex_col()
        .px(px(6.0))
        .pt(px(2.0))
        .pb(px(8.0))
        .border_t_1()
        .border_color(rule)
        .overflow_y_scroll()
        .track_scroll(scroll)
        .children(f.list);
    let foot = f.foot.map(|foot| {
        div()
            .flex_none()
            .px(px(16.0))
            .py(px(8.0))
            .border_t_1()
            .border_color(rule)
            .text_size(px(text::META))
            .text_color(hsla(ui.text_dim))
            .child(foot)
    });
    fuxx_ui::components::overlay_panel::shell(&ui, WIDTH)
        .id(f.id)
        .occlude()
        .p_0()
        .gap_0()
        .rounded(px(RADIUS))
        .max_h(px(window_h * MOST))
        .text_size(px(TEXT))
        .font_features(fuxx_ui::components::figures::tabular())
        .child(header)
        .children(f.gauges)
        .child(list)
        .children(foot)
}

/// The panel lifted by `part` of the text's colour: a row under the pointer, a tile, a chosen gauge.
pub(in crate::status_bar) fn lift(ui: &UiColors, part: f32) -> Rgb {
    mix(ui.panel, ui.text, part)
}

/// `panel` drawn under its item's element, `anchor` (its bottom left or right) 4 pt above that element's same corner, kept
/// 8 pt inside the window. The element is as tall as the bottom row, so it opens where the footer's menus do.
pub(in crate::status_bar) fn above_bar(panel: impl IntoElement, anchor: Anchor) -> AnyElement {
    // A point at the element's top left or top right corner: the anchored panel's own corner
    // goes there.
    let corner = div().absolute().top_0();
    let corner = match anchor {
        Anchor::BottomRight | Anchor::TopRight => corner.right_0(),
        _ => corner.left_0(),
    };
    corner
        .child(popup::placed(
            Placement::here()
                .anchor(anchor)
                .offset(point(px(0.), px(-4.)))
                .snap(px(8.))
                .over(),
            panel,
        ))
        .into_any_element()
}

/// What stands in place of the rows when there is nothing to list: a picture, what is so, and what would change it.
pub(in crate::status_bar) fn empty(
    art: AnyElement,
    title: &'static str,
    line: Option<&'static str>,
    ui: UiColors,
) -> Div {
    let line = line.map(|line| {
        div()
            .mt(px(3.0))
            .max_w(px(280.0))
            .text_center()
            .text_color(hsla(ui.text_dim))
            .child(line)
    });
    div()
        .flex()
        .flex_col()
        .items_center()
        .pt(px(28.0))
        .pb(px(24.0))
        .child(art)
        .child(
            div()
                .mt(px(16.0))
                .text_size(px(13.0))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .children(line)
}

/// A line of dim words in place of the rows.
pub(in crate::status_bar) fn note(words: &'static str, ui: UiColors) -> AnyElement {
    div()
        .px(px(10.0))
        .py(px(8.0))
        .text_color(hsla(ui.text_dim))
        .child(words)
        .into_any_element()
}
