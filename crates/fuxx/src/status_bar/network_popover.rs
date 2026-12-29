//! The resources popover's Network view (M11bo): how many connections are open, and the rows, drawn like the Resources view's with the last minute's bars for cells and hosts for programs; the foot
//! line, its hover naming what isn't counted. Must not: work out what a row says (`network_rows`).

use alacritty_terminal::vte::ansi::Rgb;
use fuxx_term::network::{Traffic, bytes_text};
use fuxx_term::resources::Owner;
use fuxx_ui::components::tip::Tip;
use fuxx_ui::icons::{Icon, picture};
use fuxx_ui::theme::tokens::text;
use fuxx_ui::theme::{UiColors, hsla};
use fuxx_workspace::model::TabId;
use gpui::{AnyElement, Context, SharedString, div, prelude::*, px};

use super::groups::Group;
use super::groups_list::Look;
use super::network_bars::{owners, row_bars, row_scale};
use super::network_rows::{HostRow, NetLine, NetTab, NetTree, net_tree, second};
use super::owners::go_to;
use super::popover::{
    Block, Figures, Fold, Frame, Series, SmallRow, Sort, Spot, TabRow, empty, figures, fold,
    padded, small_bars, small_row, tab_block,
};
use super::resources_popover::toggle;
use crate::workspace::Workspace;

/// Sent's and Received's columns.
const WIDTHS: [f32; 2] = [62.0, 62.0];
/// The foot line, and what its hover adds.
const FOOT: &str = "Counted since fuxx opened, without web pages in browser tabs.";
const FOOT_HOVER: &str = "A connection shorter than 5 seconds can be missed, and connections to this Mac itself aren't counted.";

/// What the Network view draws every row with.
struct Lines<'a> {
    ws: &'a Workspace,
    ui: UiColors,
    /// The rows' one scale (`row_scale`).
    full: f64,
    glide: Option<u64>,
    cx: &'a Context<'a, Workspace>,
}

impl Lines<'_> {
    fn sort(&self) -> Sort {
        self.ws.resources.network.sort
    }

    /// The last minute of what `of` moved.
    fn bars(&self, of: &[Owner<TabId>], color: Rgb) -> Option<AnyElement> {
        let bars = row_bars(&self.ws.resources.network, of)?;
        let bars = Series {
            color,
            now: bars.now,
            before: bars.before,
        };
        Some(small_bars(&bars, self.full, self.glide).into_any_element())
    }

    fn traffic(&self, id: SharedString, traffic: Traffic, strong: bool) -> AnyElement {
        let f = Figures {
            id: id.into(),
            text: [bytes_text(traffic.sent), bytes_text(traffic.received)],
            widths: WIDTHS,
            sort: self.sort(),
            strong,
            tip: None,
        };
        figures(f, self.ui)
    }

    /// An opened tab's hosts, `of` whom.
    fn hosts(&self, of: &str, hosts: &[HostRow]) -> Vec<Block> {
        let row = |(i, h): (usize, &HostRow)| {
            let still = h.line.now == 0;
            let id = format!("host-sum-{of}-{i}").into();
            let r = SmallRow {
                id: SharedString::from(format!("host-{of}-{i}")).into(),
                name: h.name.clone().into(),
                beside: Some(h.standing().into()),
                meter: None,
                figures: self.traffic(id, h.line.traffic, !still),
                still,
                tip: addresses(h).into(),
            };
            small_row(r, self.ui)
        };
        padded(hosts.iter().enumerate().map(row).collect())
    }
}

impl Look<NetTab> for Lines<'_> {
    fn figures(&self, id: SharedString, line: &NetLine, strong: bool) -> AnyElement {
        self.traffic(id, line.traffic, strong)
    }

    fn meter(&self, group: &Group<NetTab>, color: Rgb) -> Option<AnyElement> {
        self.bars(&owners(group), color)
    }

    fn tab(&self, tab: &NetTab, color: Rgb) -> Block {
        let (id, ui, cx) = (tab.id, self.ui, self.cx);
        let key = Fold::Tab(id);
        let row = TabRow {
            id: format!("tab-{}", id.0).into(),
            tile: self.ws.bar_tile(Some(id), ui, cx),
            name: self.ws.bar_tab_name(id),
            second: second(&tab.hosts).into(),
            meter: self.bars(&[Owner::Tab(id)], color),
            button: None,
            figures: self.figures(format!("tab-sum-{}", id.0).into(), &tab.line, true),
            go: Some(go_to(id, cx)),
            hot: self.ws.hot(Spot::Fold(key)),
        };
        let folds = &self.ws.resources.folds;
        let inside = fold(key, folds, || self.hosts(&format!("{}", id.0), &tab.hosts));
        tab_block(row, folds.is_open(key), inside, ui, toggle(key, cx))
    }
}

impl Workspace {
    /// The Network view: `f`'s gauges, rows and foot.
    pub(super) fn network_view(&self, f: &mut Frame, ui: UiColors, cx: &Context<Self>) {
        let net = &self.resources.network;
        let tree = net_tree(net, &self.model);
        f.beside = Some(match net.ledger.open() {
            1 => "1 connection".into(),
            n => format!("{n} connections"),
        });
        f.gauges = Some(self.network_gauges(&tree, ui, cx));
        if net.nothing_yet() {
            f.list = vec![nothing(ui)];
            return;
        }
        f.list = self.network_list(&tree, ui, cx);
        let foot = div()
            .id("network-foot")
            .child(FOOT)
            .tooltip(|_, cx| cx.new(|_| Tip(FOOT_HOVER.into())).into());
        f.foot = Some(foot.into_any_element());
    }

    fn network_list(&self, tree: &NetTree, ui: UiColors, cx: &Context<Self>) -> Vec<AnyElement> {
        let look = Lines {
            ws: self,
            ui,
            full: row_scale(&self.resources.network, tree),
            glide: self.bars_glide(),
            cx,
        };
        let mut list = vec![heads(look.sort(), ui)];
        list.extend(self.group_blocks(&tree.groups, &look, ui, cx));
        if tree.closed != Traffic::default() {
            let end = look.traffic("closed-sum".into(), tree.closed, false);
            list.push(closed_line(end, ui));
        }
        let own = TabRow {
            id: "tab-fuxx".into(),
            tile: self.bar_tile(None, ui, cx),
            name: "fuxx".into(),
            second: second(&tree.fuxx.hosts).into(),
            meter: look.bars(&[Owner::Fuxx], ui.spaces.fuxx),
            button: None,
            figures: look.figures("tab-sum-fuxx".into(), &tree.fuxx.line, true),
            go: None,
            hot: self.hot(Spot::Fold(Fold::Fuxx)),
        };
        let hosts = || look.hosts("fuxx", &tree.fuxx.hosts);
        list.push(self.own_block(own, hosts, ui, cx));
        list.into_iter().map(|b| b.element).collect()
    }
}

/// The columns' heads; the one the rows go by stands out.
fn heads(sort: Sort, ui: UiColors) -> Block {
    const TALL: f32 = 18.0;
    let head = |(words, of): (&'static str, Sort)| {
        let ink = if of == sort { ui.text } else { ui.text_dim };
        div()
            .flex_none()
            .w(px(WIDTHS[0]))
            .flex()
            .justify_end()
            .text_color(hsla(ink))
            .child(words)
    };
    let row = div()
        .flex_none()
        .flex()
        .items_end()
        .justify_end()
        .h(px(TALL))
        .pr(px(10.0))
        .text_size(px(text::META))
        .children([("Sent", Sort::First), ("Received", Sort::Second)].map(head));
    Block::new(TALL, row)
}

/// What closed tabs moved, in one line.
fn closed_line(end: AnyElement, ui: UiColors) -> Block {
    const TALL: f32 = 32.0;
    let row = div()
        .flex_none()
        .flex()
        .items_center()
        .justify_between()
        .h(px(TALL))
        .pl(px(26.0))
        .pr(px(10.0))
        .text_color(hsla(ui.text_dim))
        .child("Closed tabs")
        .child(end);
    Block::new(TALL, row)
}

/// A host's addresses, a line each.
fn addresses(host: &HostRow) -> String {
    let lines: Vec<String> = host.addresses.iter().map(|ip| ip.to_string()).collect();
    lines.join("\n")
}

fn nothing(ui: UiColors) -> AnyElement {
    let size = (px(176.0), px(56.0));
    let art = picture(Icon::MacAndGlobe, size, hsla(ui.text_dim));
    empty(
        art.into_any_element(),
        "Nothing sent or received yet",
        Some(
            "When an agent or a program in a tab goes online, you see here where to and how much.",
        ),
        ui,
    )
    .into_any_element()
}
