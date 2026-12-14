//! Settings › General › Usage ping's "Show what's sent" button.

use gpui::{Div, InteractiveElement, Stateful, StatefulInteractiveElement, Styled};

use crate::terminal_view::hsla;
use crate::theme::UiColors;

/// Opens the sheet with the next ping's exact body (`notice::show_what_is_sent`).
pub fn show_button(ui: UiColors) -> Stateful<Div> {
    crate::preferences::row_button("usage-ping-show", "Show what's sent", ui)
        .text_color(hsla(ui.text))
        .hover(|s| s.bg(hsla(ui.row_hover)))
        .cursor_pointer()
        .on_click(|_, _, cx| super::notice::show_what_is_sent(cx))
}
