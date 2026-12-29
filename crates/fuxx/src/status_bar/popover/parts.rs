//! What a popover's rows are made of (M11bo): two figures, small buttons, a tab's picture on its square, words on one line.
//! Must not: know what a row is about.

use std::cell::Cell;
use std::rc::Rc;

use fuxx_ui::components::tip::Tip;
use fuxx_ui::theme::tokens::text;
use fuxx_ui::theme::{UiColors, hsla};
use gpui::{
    AnyElement, App, Bounds, Div, ElementId, FontWeight, Pixels, ScrollHandle, SharedString,
    Stateful, Window, canvas, div, prelude::*, px,
};

use super::frame::lift;
use super::state::Sort;

const TILE: f32 = 28.0;

/// The keyboard's cursor is on a row.
#[derive(Clone)]
pub(in crate::status_bar) struct Hot {
    pub scroll: ScrollHandle,
    /// The cursor has just come: the row is brought into view, once.
    pub follow: Rc<Cell<bool>>,
}

impl Hot {
    /// Laid over the row, it scrolls the list as far as the row needs.
    pub fn mark(self) -> impl IntoElement {
        let place = move |row: Bounds<Pixels>, window: &mut Window, _: &mut App| {
            if !self.follow.take() {
                return;
            }
            let (list, mut offset) = (self.scroll.bounds(), self.scroll.offset());
            let over = (list.top() - row.top()).max(px(0.0));
            let under = (row.bottom() - list.bottom()).max(px(0.0));
            if over > under || under > px(0.0) {
                offset.y += if over > px(0.0) { over } else { -under };
                self.scroll.set_offset(offset);
                window.request_animation_frame();
            }
        };
        canvas(place, |_, _, _, _| {})
            .absolute()
            .top_0()
            .left_0()
            .size_full()
    }
}

/// A row's two figures.
pub(in crate::status_bar) struct Figures {
    pub id: ElementId,
    pub text: [String; 2],
    pub widths: [f32; 2],
    /// The one the rows go by stands out.
    pub sort: Sort,
    /// Not in an open title, whose tabs speak for themselves.
    pub strong: bool,
    /// What the first says on hover.
    pub tip: Option<String>,
}

pub(in crate::status_bar) fn figures(f: Figures, ui: UiColors) -> AnyElement {
    let key = usize::from(f.sort == Sort::Second);
    let strong = f.strong;
    let figure = |(i, (words, width)): (usize, (String, f32))| {
        div()
            .id(i)
            .flex_none()
            .w(px(width))
            .flex()
            .justify_end()
            .whitespace_nowrap()
            .text_color(hsla(ui.text_dim))
            .when(i == key && strong, |d| {
                d.text_color(hsla(ui.text))
                    .font_weight(FontWeight::SEMIBOLD)
            })
            .child(words)
    };
    let all = f.text.into_iter().zip(f.widths).enumerate().map(figure);
    let mut all: Vec<Stateful<Div>> = all.collect();
    if let Some(tip) = f.tip.map(SharedString::from) {
        let first = all.remove(0);
        let first = first.tooltip(move |_, cx| cx.new(|_| Tip(tip.clone())).into());
        all.insert(0, first);
    }
    div()
        .id(f.id)
        .flex_none()
        .flex()
        .children(all)
        .into_any_element()
}

/// How a small button in a row looks.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::status_bar) enum Button {
    Bordered,
    Quiet,
    Danger,
}

pub(in crate::status_bar) fn button(
    id: impl Into<ElementId>,
    words: &'static str,
    look: Button,
    ui: UiColors,
) -> Stateful<Div> {
    let color = match look {
        Button::Bordered => ui.text,
        Button::Quiet => ui.text_dim,
        Button::Danger => ui.menu_danger,
    };
    let bordered = look == Button::Bordered;
    let hovered = if look == Button::Danger {
        color
    } else {
        ui.text
    };
    div()
        .id(id)
        .flex_none()
        .px(px(8.0))
        .rounded(px(7.0))
        .border_1()
        .border_color(gpui::transparent_black())
        .when(bordered, |d| {
            d.border_color(hsla(ui.panel_border)).bg(hsla(ui.panel))
        })
        .text_size(px(text::META))
        .text_color(hsla(color))
        .line_height(px(20.0))
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(move |s| s.bg(hsla(lift(&ui, 0.10))).text_color(hsla(hovered)))
        .child(words)
}

/// A tab's picture on its soft square.
pub(in crate::status_bar) fn tile(picture: AnyElement, ui: UiColors) -> AnyElement {
    div()
        .flex_none()
        .size(px(TILE))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.0))
        .bg(hsla(lift(&ui, 0.08)))
        .child(picture)
        .into_any_element()
}

/// Words on one line, cut short with `…` when they don't fit.
pub(in crate::status_bar) fn one_line(words: SharedString) -> Div {
    div()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .child(words)
}
