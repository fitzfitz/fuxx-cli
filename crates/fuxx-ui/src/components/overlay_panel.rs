//! The look shared by the panels that open at the top of the window (the command palette, the
//! host picker, the address box and the Help panel): one surface, edge, shadow and radius, and
//! one filter box with its placeholder. The box's own focus edge is the `NameInput`'s.

use gpui::{
    AnyElement, BoxShadow, Div, Entity, IntoElement, ParentElement, Styled, div, prelude::*, px,
};

use crate::components::name_input::NameInput;
use crate::components::over_page;
use crate::components::panel_edge::{Edge, cast};
use crate::theme::UiColors;
use crate::theme::hsla;
use crate::theme::tokens::text;

/// The panel itself: `width` wide (less in a narrow window), raised above the window. Children
/// are the filter box (`filter_box`), then the rest.
pub fn shell(ui: &UiColors, width: f32) -> Div {
    shell_rounded(ui, width, 10.0)
}

/// `shell` with corners of `radius`.
pub fn shell_rounded(ui: &UiColors, width: f32, radius: f32) -> Div {
    let edge = Edge {
        radius,
        ..Edge::plain(ui)
    };
    shell_edged(ui, width, edge)
}

/// `shell` that ends in `edge`.
pub fn shell_edged(ui: &UiColors, width: f32, edge: Edge) -> Div {
    div()
        .child(over_page::surface(px(edge.radius), px(1.0)))
        .flex()
        .flex_col()
        .w(px(width))
        .max_w_full()
        .p(px(6.0))
        .gap(px(6.0))
        .rounded(px(edge.radius))
        .bg(hsla(ui.panel))
        .border_1()
        .border_color(edge.rim)
        .shadow(edge.lift)
        .text_size(px(text::NAME))
        .text_color(hsla(ui.text))
}

/// The shadow of what stands high above the window: the Settings panel, a dropdown's list.
pub fn raised(ui: UiColors) -> BoxShadow {
    cast(&ui, 0.45, 24.0, 64.0, 0.0)
}

/// The filter box, a little in from the panel's edge, with `placeholder` laid over it while it
/// is `empty` (the caret stays at its start, as in any macOS field).
pub fn filter_box(
    ui: &UiColors,
    input: &Entity<NameInput>,
    empty: bool,
    placeholder: &'static str,
) -> AnyElement {
    div()
        .relative()
        .flex()
        .m(px(2.0))
        .text_size(px(text::NAME))
        .child(input.clone())
        .when(empty, |field| {
            field.child(
                div()
                    .absolute()
                    // Inside the box's 1 px border and padding (`input`, chore 29), and clear of
                    // the caret at the start (its width and 1 pt: it never covers the first
                    // letter).
                    .top(px(1.0 + crate::theme::tokens::input::PAD_Y))
                    .left(px(1.0
                        + crate::theme::tokens::input::PAD_X
                        + crate::components::cursor_look::PLACEHOLDER_IN))
                    .text_color(hsla(ui.text_dim))
                    .child(placeholder),
            )
        })
        .into_any_element()
}
