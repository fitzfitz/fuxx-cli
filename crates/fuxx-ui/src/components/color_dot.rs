//! The dot of a colour you gave a tab or a workspace.

use gpui::{Div, div, prelude::*, px};

use crate::theme::tab_color::TabColor;
use crate::theme::{UiColors, hsla};

const COLOR_DOT: f32 = 8.0;

/// A tab colour's dot.
pub fn color_dot(color: TabColor, ui: UiColors) -> Div {
    div()
        .flex_none()
        .size(px(COLOR_DOT))
        .rounded_full()
        .bg(hsla(ui.tab(color)))
}
