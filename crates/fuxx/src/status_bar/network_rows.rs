//! The Network view's rows (M11bo), worked out from the ledger: each workspace with its tabs, largest first by what it is
//! sorted by, the quiet ones apart (`groups`), what closed tabs moved, fuxx itself; and a tab's hosts by name. Together the
//! rows are the gauges' totals. Pure. Must not: draw, look a name up, or name a tab.

use std::net::IpAddr;

use fuxx_term::network::Traffic;
use fuxx_term::resources::Owner;
use fuxx_workspace::model::{Model, TabId};

use super::groups::{Group, Groups, Line, Rule};
use super::network_bars::stirred;
use super::network_state::NetworkState;
use super::popover::Sort;

/// With no connection now, a tab under this in all is quiet, and so is a workspace under that.
const QUIET_TAB: u64 = 1024 * 1024;
const QUIET_SPACE: u64 = 5 * QUIET_TAB;

/// What a row sent and received, and its connections open now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct NetLine {
    pub traffic: Traffic,
    pub now: u32,
}

impl NetLine {
    fn plus(self, other: Self) -> Self {
        Self {
            traffic: self.traffic.plus(other.traffic),
            now: self.now + other.now,
        }
    }

    fn quiet(&self, under: u64) -> bool {
        self.now == 0 && self.traffic.sent.saturating_add(self.traffic.received) < under
    }
}

/// A host of a tab: every address of one name together.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct HostRow {
    pub name: String,
    pub addresses: Vec<IpAddr>,
    pub line: NetLine,
}

impl HostRow {
    /// Whether it is connected, in words.
    pub fn standing(&self) -> String {
        match self.line.now {
            0 => "closed".into(),
            n => format!("{n} open"),
        }
    }
}

/// A tab's row, and its hosts, largest first.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct NetTab {
    pub id: TabId,
    pub line: NetLine,
    pub hosts: Vec<HostRow>,
}

impl Line for NetTab {
    type Sum = NetLine;

    fn id(&self) -> TabId {
        self.id
    }

    fn sum(&self) -> NetLine {
        self.line
    }

    fn add(a: NetLine, b: NetLine) -> NetLine {
        a.plus(b)
    }
}

/// fuxx itself.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct NetOwn {
    pub line: NetLine,
    pub hosts: Vec<HostRow>,
}

/// All the rows there are.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct NetTree {
    pub groups: Groups<NetTab>,
    /// What no row has: the tabs that closed, one closed since the last read too.
    pub closed: Traffic,
    pub fuxx: NetOwn,
}

/// The rows of `net` over `model`'s tabs, in the places they had where they are close.
pub(crate) fn net_tree(net: &NetworkState, model: &Model) -> NetTree {
    let line = |owner: &Owner<TabId>| {
        let (traffic, now) = net.ledger.owner(owner);
        NetLine { traffic, now }
    };
    let tab = |id: TabId| {
        let owner = Owner::Tab(id);
        NetTab {
            id,
            line: line(&owner),
            hosts: hosts(net, &owner),
        }
    };
    // Shown, and moved something in the last minute: it stays, or short connections would make it hop.
    let stays = |tab: &NetTab| !net.places.was_quiet(tab.id) && stirred(net, &Owner::Tab(tab.id));
    let rule = Rule {
        weight: &|line: &NetLine| picked(net.sort, line.traffic) as f64,
        quiet_tab: &|tab: &NetTab, _| tab.line.quiet(QUIET_TAB) && !stays(tab),
        quiet_space: &|space: &Group<NetTab>| {
            space.sum.quiet(QUIET_SPACE) && !space.tabs.iter().any(stays)
        },
    };
    let groups = Groups::new(model, &net.places, &rule, tab);
    let fuxx = NetOwn {
        line: line(&Owner::Fuxx),
        hosts: hosts(net, &Owner::Fuxx),
    };
    let rows = (groups.all().map(|g| g.sum.traffic)).fold(fuxx.line.traffic, Traffic::plus);
    NetTree {
        groups,
        closed: rest(net.ledger.total(), rows),
        fuxx,
    }
}

/// `owner`'s hosts, largest first by what is sorted by.
fn hosts(net: &NetworkState, owner: &Owner<TabId>) -> Vec<HostRow> {
    let mut rows: Vec<HostRow> = Vec::new();
    for h in net.ledger.hosts(owner) {
        let name = net.label(h.ip);
        let line = NetLine {
            traffic: h.traffic,
            now: h.now,
        };
        match rows.iter_mut().find(|r| r.name == name) {
            Some(row) => {
                row.addresses.push(h.ip);
                row.line = row.line.plus(line);
            }
            None => rows.push(HostRow {
                name,
                addresses: vec![h.ip],
                line,
            }),
        }
    }
    rows.sort_by_key(|r| std::cmp::Reverse(picked(net.sort, r.line.traffic)));
    rows
}

/// What a tab says under its name: where it is connected to now.
pub(crate) fn second(hosts: &[HostRow]) -> String {
    let now = hosts.iter().filter(|h| h.line.now > 0);
    let now: Vec<&str> = now.map(|h| &*h.name).collect();
    match now.is_empty() {
        true => "No connection now".into(),
        false => now.join(", "),
    }
}

/// The direction `sort` is about.
pub(crate) fn picked(sort: Sort, traffic: Traffic) -> u64 {
    match sort {
        Sort::First => traffic.sent,
        Sort::Second => traffic.received,
    }
}

fn rest(all: Traffic, part: Traffic) -> Traffic {
    Traffic {
        sent: all.sent.saturating_sub(part.sent),
        received: all.received.saturating_sub(part.received),
    }
}

#[cfg(test)]
#[path = "network_rows_tests.rs"]
pub(super) mod tests;
