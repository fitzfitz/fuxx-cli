//! What waits under the conversation: your messages the process isn't there for yet, and other tabs' calls waiting for
//! this tab to be free (M11bf), each with × to take it back and, below, why it waits. Must not: send anything.

use gpui::{AnyElement, Context, Div, ElementId, SharedString, div, prelude::*, px, relative};

use super::called::said_in;
use super::{AREA_X, AgentTab, AgentTabEvent, BODY, Colors, cancel};
use fuxx_calls::words;
use fuxx_ui::theme::hsla;
use fuxx_ui::theme::tokens::{chat, text};

/// Why another tab's call waits.
const CALLS_WAIT: &str = "Waiting for this turn to end";
const TURN_DOWN_TIP: &str = "Turn this message down";
/// All that waits, at most this tall (it scrolls past it).
const AREA_MAX: f32 = 240.;
/// How much of a waiting message its bubble shows: enough to tell it by, and little to lay out.
const GLIMPSE_LINES: usize = 4;
const GLIMPSE_CHARS: usize = 400;

impl AgentTab {
    pub(super) fn pending(&self, c: &Colors, cx: &mut Context<Self>) -> Option<AnyElement> {
        let calls = self.waiting_calls();
        if self.queued.is_empty() && calls.is_empty() {
            return None;
        }
        let why = |words: String| {
            div()
                .text_size(px(text::META))
                .text_color(hsla(c.dim))
                .child(SharedString::from(words))
        };
        let held: Vec<AnyElement> = (self.queued.iter().enumerate())
            .map(|(i, (said, _, _))| {
                let from = words::marked(said).map(|(from, _)| from);
                let take_back = cross(("queued-cancel", i).into(), cancel::CANCEL_TIP, c)
                    .on_click(cx.listener(move |this, _, _, cx| this.cancel_held(i, cx)));
                bubble(from, said_in(said), take_back, c).into_any_element()
            })
            .collect();
        let waiting: Vec<AnyElement> = calls
            .iter()
            .map(|call| {
                let id = call.id;
                let turn_down = cross(("call-cancel", id.0).into(), TURN_DOWN_TIP, c).on_click(
                    cx.listener(move |_, _, _, cx| cx.emit(AgentTabEvent::CallDismissed(id))),
                );
                bubble(Some(&call.from), &call.message, turn_down, c).into_any_element()
            })
            .collect();
        let held_why = (!held.is_empty()).then(|| why(self.waits_for(cx)));
        let calls_why = (!waiting.is_empty()).then(|| why(CALLS_WAIT.into()));
        Some(
            self.marked("pending", div())
                .id("agent-pending")
                .flex_none()
                .max_h(px(AREA_MAX))
                .overflow_y_scroll()
                .w_full()
                .px(px(AREA_X))
                .pb(px(10.))
                .flex()
                .flex_col()
                .items_end()
                .gap(px(6.))
                .text_size(px(BODY))
                .children(held)
                .children(held_why)
                .children(waiting)
                .children(calls_why)
                .into_any_element(),
        )
    }
}

/// × left of a waiting bubble.
fn cross(id: ElementId, tip: &'static str, c: &Colors) -> gpui::Stateful<Div> {
    let (dim, ink, hover) = (c.dim, c.text, c.card_hover);
    div()
        .id(id)
        .flex_none()
        .size(px(24.))
        .rounded(px(chat::R_CHIP))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .text_size(px(14.))
        .text_color(hsla(dim))
        .hover(move |s| s.bg(hsla(hover)).text_color(hsla(ink)))
        .tooltip(move |_, cx| cx.new(|_| fuxx_ui::components::tip::Tip(tip.into())).into())
        .child("\u{d7}")
}

/// The start of `said`, with "…" when there is more.
fn glimpse(said: &str) -> String {
    let lines = said.match_indices('\n').nth(GLIMPSE_LINES - 1);
    let chars = said.char_indices().nth(GLIMPSE_CHARS);
    let end = [lines.map(|(at, _)| at), chars.map(|(at, _)| at)];
    match end.into_iter().flatten().min() {
        Some(at) => format!("{}\u{2026}", said[..at].trim_end()),
        None => said.to_string(),
    }
}

/// Spec B-B: your bubble, quieter (the box's outer fill), waiting to go; × left of it takes it back before it is ever
/// written (batch 3, wave 3). `from`: the tab it is from, over its words.
fn bubble(from: Option<&str>, said: &str, cross: gpui::Stateful<Div>, c: &Colors) -> Div {
    div()
        .flex_none()
        .max_w(relative(0.78))
        .flex()
        .flex_row()
        .items_end()
        .gap(px(6.))
        .child(cross)
        .child(
            div()
                .min_w_0()
                .px(px(14.))
                .py(px(9.))
                .rounded(px(chat::R_BUBBLE))
                .rounded_br(px(chat::R_TAIL))
                .bg(hsla(c.queued_fill))
                .border_1()
                .border_color(hsla(c.you_edge))
                .text_color(hsla(c.queued_text))
                .flex()
                .flex_col()
                .gap(px(6.))
                .children(from.map(|from| from_chip(from, c)))
                .child(SharedString::from(glimpse(said))),
        )
}

/// A chip on top of a message's bubble: where it is from or for.
pub(super) fn bubble_chip(id: ElementId, words: String, c: &Colors) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .self_start()
        .h(px(18.))
        .px(px(6.))
        .flex()
        .items_center()
        .rounded(px(chat::R_CHIP))
        .bg(hsla(c.chip_fill))
        .text_size(px(12.))
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(hsla(c.you_dim))
        .child(SharedString::from(words))
}

/// "From fix-retry-logic" on another tab's call.
pub(super) fn from_chip(from: &str, c: &Colors) -> gpui::Stateful<Div> {
    bubble_chip("from-tab".into(), format!("From {from}"), c)
}

#[cfg(test)]
#[path = "pending_tests.rs"]
mod tests;
