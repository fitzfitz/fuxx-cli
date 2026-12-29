//! The Network view's two gauges (M11bo): what was sent and received since fuxx opened, how fast now, and the last two
//! minutes in bars, each workspace's part in its colour, fuxx's and the closed tabs' after them; a click sorts the rows by
//! one. Must not: draw rows.

use std::time::Instant;

use fuxx_term::network::{bytes_text, rate_text};
use fuxx_ui::icons::Icon;
use fuxx_ui::theme::UiColors;
use gpui::{AnyElement, ClickEvent, Context};

use super::network_bars::gauge_bars;
use super::network_rows::{NetTree, picked};
use super::popover::{Head, Series, Sort, Spot, Whose, bars, gauge_box};
use super::resources_gauges::gauges;
use crate::workspace::Workspace;

impl Workspace {
    /// The number of the bars' glide to the last read, while it lasts.
    pub(super) fn bars_glide(&self) -> Option<u64> {
        let read = self.resources.network.ledger.read_at();
        self.resources.seen.gliding(read, Instant::now())
    }

    pub(super) fn network_gauges(
        &self,
        tree: &NetTree,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> AnyElement {
        let glide = self.bars_glide();
        let gauge = |sort: Sort, id: &'static str, icon: Icon, name: &'static str| {
            let net = &self.resources.network;
            let last = net.ledger.reads().back();
            let rate = last.map_or(0.0, |r| r.per_sec(picked(sort, r.total())));
            let head = Head {
                id,
                icon: Some(icon),
                name,
                beside: rate_text(rate),
                figure: bytes_text(picked(sort, net.ledger.total())),
                on: net.sort == sort,
                hot: self.hot(Spot::Sort(sort)).is_some(),
            };
            let mut parts = gauge_bars(net, tree, sort);
            parts.sort_by_key(|(whose, _)| match whose {
                Some(Whose::Space(ws)) => (0, Some(self.gauge_place(*ws))),
                Some(Whose::Fuxx) => (1, None),
                None => (2, None),
            });
            let pointed = self.resources.shades.pointed();
            let pointed = (parts.iter())
                .position(|(whose, v)| whose.is_some() && *whose == pointed && v.moved());
            let parts: Vec<Series> = (parts.into_iter())
                .map(|(whose, bars)| Series {
                    color: whose.map_or(ui.spaces.other, |w| self.owner_color(w, &ui)),
                    now: bars.now,
                    before: bars.before,
                })
                .collect();
            let click = cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.resources.network.sort_by(sort);
                cx.notify();
            });
            gauge_box(head, bars(&parts, pointed, glide, &ui), ui, click)
        };
        gauges(
            gauge(Sort::First, "gauge-sent", Icon::ChangeUp, "Sent"),
            gauge(Sort::Second, "gauge-received", Icon::ChangeDown, "Received"),
        )
    }
}
