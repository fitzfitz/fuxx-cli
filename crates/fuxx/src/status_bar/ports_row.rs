//! A port's row in the ports popover (M11bo): its socket, the program, the tab that started it, Open, and Stop as far as it
//! has come. Must not: stop or open anything itself (`ports_popover` does).

use std::time::{Duration, Instant};

use alacritty_terminal::vte::ansi::Rgb;
use fuxx_term::resources::Owner;
use fuxx_ui::components::tip::Tip;
use fuxx_ui::theme::tokens::text;
use fuxx_ui::theme::{UiColors, hsla};
use fuxx_workspace::model::TabId;
use gpui::{
    Animation, AnimationExt, AnyElement, ClickEvent, Context, FontWeight, SharedString, div,
    prelude::*, px,
};

use super::popover::{Block, Button, Hot, Spot, button, lift, one_line};
use super::ports_rows::{PortRow, StopOffer};
use super::ports_state::RowAction;
use crate::workspace::Workspace;
use crate::workspace_agent::provider_look;

const ROW: f32 = 46.0;
const SOCKET: (f32, f32) = (56.0, 32.0);
/// The last button's place: `Part of Claude` fits, and every Open stands in one line.
const LAST: f32 = 104.0;
/// The pins' blink while it stops: from full to `FAINT` and back.
const BLINK: Duration = Duration::from_secs(2);
const FAINT: f32 = 0.25;

impl Workspace {
    pub(super) fn port_row(
        &self,
        row: &PortRow,
        color: Rgb,
        now: Instant,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> Block {
        let (port, owner) = (row.port, row.owner);
        let action = self.ports.action(row, now);
        let hot = self.hot(Spot::Port(port));
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .items_start()
            .line_height(px(16.0))
            .child(one_line(row.label.clone().into()).font_weight(FontWeight::MEDIUM))
            .child(self.port_from(port, owner, ui, cx));
        let url = format!("http://localhost:{port}");
        let open = button(
            ("ports-open", usize::from(port)),
            "Open",
            Button::Bordered,
            ui,
        )
        .tooltip(move |_, cx| cx.new(|_| Tip(url.clone().into())).into())
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            cx.stop_propagation();
            this.open_port_for(port, owner, window, cx);
        }));
        let last = div()
            .flex_none()
            .min_w(px(LAST))
            .flex()
            .justify_end()
            .children(self.port_end(row, action, ui, cx));
        let row = div()
            .id(("ports-row", usize::from(port)))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(12.0))
            .h(px(ROW))
            .px(px(8.0))
            .rounded(px(10.0))
            .hover(move |s| s.bg(hsla(lift(&ui, 0.04))))
            .relative()
            .when(hot.is_some(), |d| d.bg(hsla(lift(&ui, 0.04))))
            .children(hot.map(Hot::mark))
            .child(socket(port, color, action == RowAction::Stopping, ui))
            .child(words)
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(2.0))
                    .child(open)
                    .child(last),
            );
        Block::new(ROW, row)
    }

    /// Where a port is from: its tab with its picture, a click going there; words alone when there is none to go to.
    fn port_from(
        &self,
        port: u16,
        owner: Owner<TabId>,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> AnyElement {
        let line = div()
            .id(("ports-from", usize::from(port)))
            .max_w_full()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(5.0))
            .text_size(px(text::META))
            .text_color(hsla(ui.text_dim));
        let Owner::Tab(tab) = owner else {
            return line.child("fuxx's own").into_any_element();
        };
        if self.model.locate(tab).is_none() {
            return line.child("Its tab is closed").into_any_element();
        }
        line.child(self.bar_picture(Some(tab), 11.0, ui, cx))
            .child(one_line(self.bar_tab_name(tab)))
            .cursor_pointer()
            .hover(move |s| s.text_color(hsla(ui.text)).underline())
            .tooltip(|_, cx| cx.new(|_| Tip("Go to tab".into())).into())
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.go_to_bar_tab(tab, window, cx);
            }))
            .into_any_element()
    }

    /// What stands at a row's end: Stop as far as it has come, or whose helper it is.
    fn port_end(
        &self,
        row: &PortRow,
        action: RowAction,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        // The row clicked (its process, not whatever holds the port by the time it lands).
        let (port, pid, started) = (row.port, row.pid, row.started);
        let stop = |force: bool| {
            cx.listener(move |this: &mut Workspace, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.stop_port(port, pid, started, force, cx);
            })
        };
        let words = |words: SharedString| {
            div()
                .id(("ports-end", usize::from(port)))
                .px(px(9.0))
                .whitespace_nowrap()
                .text_size(px(text::META))
                .text_color(hsla(ui.text_dim))
                .child(words)
        };
        let id = |name: &'static str| (name, usize::from(port));
        Some(match (action, &row.stop) {
            (RowAction::Stop, _) => button(id("ports-stop"), "Stop", Button::Quiet, ui)
                .on_click(stop(false))
                .into_any_element(),
            (RowAction::ForceStop, _) => {
                button(id("ports-force"), "Force Stop", Button::Danger, ui)
                    .on_click(stop(true))
                    .into_any_element()
            }
            (RowAction::Stopping, _) => words("Stopping\u{2026}".into()).into_any_element(),
            (RowAction::None, StopOffer::Helper(agent)) => {
                words(format!("Part of {}", provider_look(agent).0).into())
                    .tooltip(|_, cx| {
                        cx.new(|_| Tip("Stopping it would break the agent".into()))
                            .into()
                    })
                    .into_any_element()
            }
            (RowAction::None, _) => return None,
        })
    }
}

/// The port's number over its four pins, in its workspace's `color`; `blinking` while it stops (Reduce Motion: still).
fn socket(port: u16, color: Rgb, blinking: bool, ui: UiColors) -> impl IntoElement {
    let pin = || {
        div()
            .w(px(3.0))
            .h(px(5.0))
            .rounded_b(px(1.5))
            .bg(hsla(color))
    };
    let pins = div().flex().gap(px(3.0)).children((0..4).map(|_| pin()));
    let pins = match blinking {
        false => pins.into_any_element(),
        true => pins
            .with_animation(
                ("ports-pins", usize::from(port)),
                Animation::new(BLINK).repeat(),
                |pins, t| pins.opacity(blink(t)),
            )
            .into_any_element(),
    };
    div()
        .flex_none()
        .w(px(SOCKET.0))
        .h(px(SOCKET.1))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(2.0))
        .rounded(px(8.0))
        .overflow_hidden()
        .bg(hsla(lift(&ui, 0.08)))
        .child(pins)
        .child(
            div()
                .text_size(px(12.5))
                .line_height(px(18.0))
                .font_weight(FontWeight::SEMIBOLD)
                .child(port.to_string()),
        )
}

/// The pins' strength at `t` (0 to 1) of a blink: full at both ends, `FAINT` in the middle.
fn blink(t: f32) -> f32 {
    let wave = (1.0 - (t * std::f32::consts::TAU).cos()) / 2.0;
    1.0 - (1.0 - FAINT) * wave
}

#[cfg(test)]
#[path = "ports_row_tests.rs"]
mod tests;
