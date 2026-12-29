//! The Resources view's two gauges (M11bo): the whole Mac's CPU and memory in cells, each workspace's part in its colour,
//! fuxx's and the other apps' after them; a click sorts the rows by one. Must not: draw rows.

use std::time::Instant;

use fuxx_term::resources::{Breakdown, Cost, cpu_text, memory_text};
use fuxx_ui::theme::UiColors;
use fuxx_workspace::model::{TabId, WorkspaceId};
use fuxx_workspace::status::{Gauge, memory_step};
use gpui::{AnyElement, App, ClickEvent, Context, Window, div, prelude::*, px};

use super::groups::Group;
use super::popover::{Head, Part, Sort, Spot, Whose, cells, gauge_box};
use super::resources_rows::{TabLine, Tree};
use crate::workspace::Workspace;

impl Workspace {
    pub(super) fn resources_gauges(
        &self,
        b: &Breakdown<TabId>,
        tree: &Tree,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> AnyElement {
        let sort = self.resources.sort;
        let owners = self.gauge_owners(tree);
        let part = |amount: fn(&Cost) -> f64| {
            let mut parts: Vec<Part> = (owners.iter())
                .map(|(whose, cost)| Part {
                    color: self.owner_color(*whose, &ui),
                    value: amount(cost),
                    name: self.owner_name(*whose),
                })
                .collect();
            let pointed = self.resources.shades.pointed();
            let pointed = owners.iter().position(|(whose, _)| Some(*whose) == pointed);
            let pointed = pointed.filter(|at| parts[*at].value > 0.0);
            parts.push(Part {
                color: ui.spaces.other,
                value: b.other_apps().map_or(0.0, |other| amount(&other)),
                name: "Other apps".into(),
            });
            (parts, pointed)
        };
        let cores = b.cores();
        let rising = self.resources.seen.rising(Instant::now());
        let hot = |sort: Sort| self.hot(Spot::Sort(sort)).is_some();
        let cpu = Gauge {
            cells: cores as usize,
            step: 100.0,
        };
        let (parts, pointed) = part(|c| f64::from(c.cpu));
        let head = Head {
            id: "gauge-cpu",
            icon: None,
            name: "CPU",
            beside: format!("{:.1} of {cores} cores", b.total.cpu / 100.0),
            figure: cpu_text(b.total.cpu, cores),
            on: sort == Sort::First,
            hot: hot(Sort::First),
        };
        let meter = cells(&cpu, &parts, pointed, rising, &ui);
        let cpu = gauge_box(head, meter, ui, sort_by(Sort::First, cx));
        let (parts, pointed) = part(|c| c.footprint as f64);
        let head = Head {
            id: "gauge-memory",
            icon: None,
            name: "Memory",
            beside: (b.mac).map_or(String::new(), |mac| {
                format!("of {:.0} GB", mac.memory_total as f64 / f64::from(1 << 30))
            }),
            figure: memory_text(b.total.footprint),
            on: sort == Sort::Second,
            hot: hot(Sort::Second),
        };
        let meter = cells(&memory_gauge(b), &parts, pointed, rising, &ui);
        let memory = gauge_box(head, meter, ui, sort_by(Sort::Second, cx));
        gauges(cpu, memory)
    }

    /// Whose the gauges' parts are, in an order no read and no sorting changes: those with a colour, the rest as in the
    /// sidebar, then fuxx.
    fn gauge_owners(&self, tree: &Tree) -> Vec<(Whose, Cost)> {
        let mut spaces: Vec<&Group<TabLine>> = tree.groups.all().collect();
        spaces.sort_by_key(|s| self.gauge_place(s.id));
        let spaces = spaces.into_iter().map(|s| (Whose::Space(s.id), s.sum));
        spaces.chain([(Whose::Fuxx, tree.fuxx.cost)]).collect()
    }

    /// Where `ws`'s part stands in a gauge.
    pub(super) fn gauge_place(&self, ws: WorkspaceId) -> (usize, Option<usize>) {
        let color = self.resources.shades.of(ws).unwrap_or(usize::MAX);
        let all = self.model.workspaces();
        (color, all.iter().position(|w| w.id == ws))
    }
}

/// The two gauges side by side.
pub(super) fn gauges(first: impl IntoElement, second: impl IntoElement) -> AnyElement {
    div()
        .flex_none()
        .flex()
        .gap(px(4.0))
        .px(px(6.0))
        .pb(px(6.0))
        .child(first)
        .child(second)
        .into_any_element()
}

pub(super) fn memory_gauge(b: &Breakdown<TabId>) -> Gauge {
    let total = b.mac.map_or(0, |mac| mac.memory_total);
    let step = memory_step(total);
    Gauge {
        cells: total.div_ceil(step) as usize,
        step: step as f64,
    }
}

fn sort_by(
    sort: Sort,
    cx: &Context<Workspace>,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    cx.listener(move |this: &mut Workspace, _: &ClickEvent, _, cx| {
        this.resources.sort_by(sort);
        cx.notify();
    })
}
