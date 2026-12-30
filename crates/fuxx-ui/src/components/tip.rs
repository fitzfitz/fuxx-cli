//! A tooltip: its view (`Tip`), its box, and when it wraps. Must not: know what it is about.

use gpui::{Context, Div, SharedString, Window, div, prelude::*, px};

use crate::components::over_page;
use crate::theme::tokens::text;
use crate::theme::{ActiveTheme, UiColors, hsla};

/// The tooltip's view.
pub struct Tip(pub SharedString);

/// ui-shots only: the text of the tooltip drawn last, for the scenes to read.
#[cfg(feature = "ui-shots")]
pub static SHOWN_TIP: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// The widest a tooltip gets (chore 2026-12-08: a long one spread across the screen); its
/// side padding.
pub const TIP_MAX: f32 = 420.0;
const TIP_PAD_X: f32 = 8.0;
const TIP_CORNER: f32 = 6.0;

/// Whether a tooltip whose widest line is `widest` pt wide wraps at `TIP_MAX`: when it, its
/// padding and its 1 pt edges wouldn't fit.
pub fn tip_wraps(widest: f32) -> bool {
    widest + 2.0 * TIP_PAD_X + 2.0 > TIP_MAX
}

impl Render for Tip {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(feature = "ui-shots")]
        if let Ok(mut shown) = SHOWN_TIP.lock() {
            *shown = Some(self.0.to_string());
        }
        let ui = cx.theme().ui();
        // GPUI lays a tooltip out at its least width, so wrapping text would break at every
        // word: one line (its own lines) while it fits, else wrapped at `TIP_MAX`.
        let style = window.text_style();
        let size = px(text::META);
        let widest = self
            .0
            .lines()
            .map(|line| {
                let run = style.to_run(line.len());
                let shaped = window.text_system().shape_line(
                    SharedString::from(line.to_string()),
                    size,
                    &[run],
                    None,
                );
                f32::from(shaped.width)
            })
            .fold(0.0, f32::max);
        let tip = tip_box(self.0.clone(), &ui);
        if tip_wraps(widest) {
            tip.whitespace_normal().w(px(TIP_MAX))
        } else {
            tip
        }
    }
}

/// A tooltip's box with `text` (also drawn in place, as the Changes bar's tooltips above
/// their buttons are, M11v).
pub fn tip_box(text: SharedString, ui: &UiColors) -> Div {
    div()
        .px(px(TIP_PAD_X))
        .py(px(4.0))
        .rounded(px(TIP_CORNER))
        .bg(hsla(ui.panel))
        .border_1()
        .border_color(hsla(ui.panel_border))
        .text_size(px(text::META))
        .text_color(hsla(ui.text))
        .whitespace_nowrap()
        .child(over_page::surface(px(TIP_CORNER), px(1.0)))
        .child(text)
}

#[cfg(test)]
#[path = "tip_tests.rs"]
mod tests;
