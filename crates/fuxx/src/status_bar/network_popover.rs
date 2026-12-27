//! The resources popover's Network view (M11bd): the header's `Resources   Network` switch, the
//! columns (`Now`, `Sent`, `Received`), and the rows (`network_rows::net_rows`) drawn like the
//! Resources view's (the same chevrons, the same opened rows, a tab's name going to it); a host
//! that moved in the last read in the text colour, a quiet one dim, its address on hover; the
//! foot line, its hover naming what isn't counted.

use gpui::{AnyElement, ClickEvent, Context, FontWeight, SharedString, div, prelude::*, px};

use super::network_rows::{NetLine, NetRow, net_rows};
use super::network_state::View;
use super::resources_popover::{
    CHEVRON, INDENT, cell, chevron, note, row_base, row_name, tab_link, tab_opener, toggle_row,
};
use super::resources_rows::{FOOT, OpenKey};
use crate::workspace::Workspace;
use fuxx_term::network::bytes_text;
use fuxx_term::resources::Breakdown;
use fuxx_ui::components::tip::Tip;
use fuxx_ui::theme::UiColors;
use fuxx_ui::theme::hsla;
use fuxx_workspace::model::TabId;

/// The Network view's columns' widths.
const NOW_W: f32 = 40.0;
const SENT_W: f32 = 64.0;
const RECEIVED_W: f32 = 64.0;
/// The foot line, and what its hover adds (the spec's words).
const NET_FOOT: &str =
    "Counted every 5 s while fuxx's window is shown: a connection shorter than that can be missed.";
const NET_FOOT_HOVER: &str =
    "Connections to this Mac itself (localhost, a local proxy) aren't counted.";

/// The Network view's column heads.
pub(super) fn network_columns() -> [gpui::Div; 3] {
    [
        cell("Now", NOW_W),
        cell("Sent", SENT_W),
        cell("Received", RECEIVED_W),
    ]
}

impl Workspace {
    /// The header's two words: the view shown in the text colour; a click shows the other.
    pub(super) fn view_switch(&self, ui: UiColors, cx: &mut Context<Self>) -> gpui::Div {
        let shown = self.resources.network.view;
        let word = |view: View, text: &'static str, ix: usize| {
            let at = self.resources.network.switch_at.clone();
            let chosen = shown == view;
            div()
                .id(("resources-view", ix))
                .relative()
                .cursor_pointer()
                .text_size(px(13.))
                .font_weight(match chosen {
                    true => FontWeight::MEDIUM,
                    false => FontWeight::NORMAL,
                })
                .text_color(hsla(if chosen { ui.text } else { ui.text_dim }))
                .hover(move |s| s.text_color(hsla(ui.text)))
                .child(text)
                // Where it is (the screenshots click it).
                .child(
                    gpui::canvas(
                        move |b, _, _| {
                            let mut all = at.get();
                            all[ix] = Some(b);
                            at.set(all);
                        },
                        |_, _, _, _| {},
                    )
                    // Pinned to its corner: in a box that isn't flex, an absolute child with no
                    // insets is laid out after the text, a line lower.
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.resources.network.view = view;
                    cx.notify();
                }))
        };
        let resources = word(View::Resources, "Resources", 0);
        let network = word(View::Network, "Network", 1);
        div()
            .flex_1()
            .flex()
            .items_center()
            .gap(px(14.))
            .child(resources)
            .child(network)
    }

    /// The Network view's rows over breakdown `b`'s tree.
    pub(super) fn network_rows(
        &self,
        b: &Breakdown<TabId>,
        browsers: bool,
        ui: UiColors,
        hover: alacritty_terminal::vte::ansi::Rgb,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let rows = net_rows(
            b,
            &self.model,
            |w| self.workspace_label(w),
            |t| self.bar_tab_name(t),
            &self.resources,
            browsers,
        );
        (rows.into_iter().enumerate())
            .map(|(ix, row)| network_row(ix, row, ui, hover, cx))
            .collect()
    }
}

/// One row of the Network view.
fn network_row(
    ix: usize,
    row: NetRow,
    ui: UiColors,
    hover: alacritty_terminal::vte::ansi::Rgb,
    cx: &Context<Workspace>,
) -> AnyElement {
    let base = row_base(("network-row", ix), hover);
    let numbers = |d: gpui::Stateful<gpui::Div>, line: &NetLine, dim: bool| {
        let color = if dim { ui.text_dim } else { ui.text };
        d.child(
            div()
                .flex()
                .text_color(hsla(color))
                .child(cell(line.now.to_string(), NOW_W))
                .child(cell(bytes_text(line.traffic.sent), SENT_W))
                .child(cell(bytes_text(line.traffic.received), RECEIVED_W)),
        )
        .into_any_element()
    };
    let parent = |d: gpui::Stateful<gpui::Div>, label: SharedString, open: bool, key| {
        d.cursor_pointer()
            .gap(px(6.))
            .child(chevron(open, ui))
            .child(row_name(label, ui.text).font_weight(FontWeight::MEDIUM))
            .on_click(toggle_row(key, cx))
    };
    match row {
        NetRow::Fuxx { line, open } => numbers(
            parent(base, "fuxx".into(), open, OpenKey::Fuxx),
            &line,
            false,
        ),
        NetRow::Workspace {
            id,
            name,
            line,
            open,
        } => numbers(
            parent(base, name, open, OpenKey::Workspace(id)),
            &line,
            false,
        ),
        NetRow::Tab {
            id,
            name,
            agent,
            line,
            open,
        } => {
            let d = base
                .pl(px(8. + INDENT))
                .gap(px(6.))
                .child(tab_opener(("network-open", ix), id, open, ui, cx))
                .child(tab_link(("network-tab", ix), id, agent, name, ui, cx));
            numbers(d, &line, false)
        }
        NetRow::Host {
            label,
            ip,
            line,
            active,
        } => {
            let address = ip.to_string();
            let tip: SharedString = match label == address {
                true => address.into(),
                false => format!("{address} \u{b7} {label}").into(),
            };
            let color = if active { ui.text } else { ui.text_dim };
            let d = base
                .pl(px(8. + 2. * INDENT + CHEVRON + 6.))
                .child(row_name(label.into(), color))
                .tooltip(move |_, cx| cx.new(|_| Tip(tip.clone())).into());
            numbers(d, &line, !active)
        }
        NetRow::Foot => div()
            .id("network-foot")
            .px(px(8.))
            .py(px(6.))
            .text_size(px(fuxx_ui::theme::tokens::text::META))
            .text_color(hsla(ui.text_dim))
            .child(NET_FOOT)
            .tooltip(|_, cx| cx.new(|_| Tip(NET_FOOT_HOVER.into())).into())
            .into_any_element(),
        NetRow::Web => note(FOOT, ui),
    }
}
