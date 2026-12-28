//! The panel's buttons: those under an open row, broken onto lines by its width, and the shapes the question's share.
//!
//! Must not: decide what a click does (`actions`, `delete_run`).

use fuxx_ui::components::panel_kit::TEXT;
use fuxx_ui::icons::{Icon, glyph_sized};
use fuxx_ui::theme::{UiColors, hsla};
use gpui::{ClickEvent, Context, Div, Stateful, div, prelude::*, px};

use super::rows::Row;
use crate::workspace::Workspace;

pub(super) const BUTTON: f32 = 26.0;
pub(super) const BUTTON_GAP: f32 = 6.0;

/// A button under an open row, always as wide, so where the lines break is known before they are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Offer {
    Agent,
    Terminal,
    Delete,
}

impl Offer {
    fn width(self) -> f32 {
        match self {
            Offer::Agent => 104.0,
            Offer::Terminal => 92.0,
            Offer::Delete => 88.0,
        }
    }
}

/// `row`'s buttons, those that don't fit in `room` on the next line.
pub(super) fn offers(row: &Row, room: f32) -> Vec<Vec<Offer>> {
    let mut lines: Vec<Vec<Offer>> = Vec::new();
    if row.deleting {
        return lines;
    }
    let delete = row.may_be_asked().then_some(Offer::Delete);
    let mut left = 0.0;
    for offer in [Offer::Agent, Offer::Terminal].into_iter().chain(delete) {
        let takes = BUTTON_GAP + offer.width();
        match lines.last_mut() {
            Some(line) if takes <= left => {
                line.push(offer);
                left -= takes;
            }
            _ => {
                lines.push(vec![offer]);
                left = room - offer.width();
            }
        }
    }
    lines
}

/// `row`'s button for `offer`.
pub(super) fn offer_button(
    offer: Offer,
    row: &Row,
    ui: &UiColors,
    cx: &Context<Workspace>,
) -> Stateful<Div> {
    let at = row.path.clone();
    let button = match offer {
        Offer::Agent => button("worktree-agent", Icon::AddToChat, "New agent", ui).on_click(
            cx.listener(move |this, _: &ClickEvent, _, cx| this.agent_in_worktree(at.clone(), cx)),
        ),
        Offer::Terminal => button("worktree-terminal", Icon::Terminal, "Terminal", ui).on_click(
            cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.terminal_in_worktree(at.clone(), window, cx)
            }),
        ),
        Offer::Delete => button("worktree-ask", Icon::Trash, "Delete\u{2026}", ui)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.ask_delete(&at, cx))),
    };
    button.w(px(offer.width())).justify_center()
}

/// A bordered button with its icon.
fn button(id: &'static str, icon: Icon, label: &'static str, ui: &UiColors) -> Stateful<Div> {
    plain_button(id, ui)
        .child(glyph_sized(icon, ui.text, 13.0))
        .child(label)
}

/// A bordered button, still empty.
pub(super) fn plain_button(id: &'static str, ui: &UiColors) -> Stateful<Div> {
    let edge = ui.text_dim;
    button_shape(id)
        .border_color(hsla(ui.panel_border))
        .bg(hsla(ui.panel))
        .text_color(hsla(ui.text))
        .hover(move |s| s.border_color(hsla(edge)))
}

/// The panel's buttons without their colours, `BUTTON` tall.
pub(super) fn button_shape(id: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.0))
        .h(px(BUTTON))
        .px(px(10.0))
        .rounded(px(8.0))
        .border_1()
        .text_size(px(TEXT))
        .cursor_pointer()
}
