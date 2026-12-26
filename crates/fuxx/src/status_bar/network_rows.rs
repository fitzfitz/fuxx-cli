//! The Network view's rows (M11bd), on the resources popover's own tree (`resources_rows::walk`):
//! fuxx, each workspace and its tabs in the same order and opened the same way, each with its
//! connections now and what it sent and received; an opened row's hosts under it (largest sent
//! first, named when they have a name); the foot line. Pure.

use std::net::IpAddr;

use fuxx_term::network::Traffic;
use fuxx_term::resources::{Breakdown, Owner};
use gpui::SharedString;

use super::resources_rows::{Node, walk};
use super::resources_state::Resources;
use fuxx_workspace::model::{Model, TabId, WorkspaceId};

/// What a row sent and received, and its connections open now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct NetLine {
    pub traffic: Traffic,
    pub now: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum NetRow {
    Fuxx {
        line: NetLine,
        open: bool,
    },
    Workspace {
        id: WorkspaceId,
        name: SharedString,
        line: NetLine,
        open: bool,
    },
    Tab {
        id: TabId,
        name: SharedString,
        agent: bool,
        line: NetLine,
        open: bool,
    },
    Host {
        label: String,
        ip: IpAddr,
        line: NetLine,
        /// It moved in the last read (drawn in the text colour; quiet ones dim).
        active: bool,
    },
    /// "Counted every 5 s while fuxx's window is shown: …"
    Foot,
    /// The web pages' line (a browser tab is open).
    Web,
}

/// The Network view's rows from `state`'s ledger, over the tree `walk` gives for `b` and
/// `model`. `Web` before `Foot` while a browser tab is open; `Foot` always last.
pub(crate) fn net_rows(
    b: &Breakdown<TabId>,
    model: &Model,
    ws_name: impl Fn(WorkspaceId) -> SharedString,
    tab_name: impl Fn(TabId) -> SharedString,
    state: &Resources,
    browsers: bool,
) -> Vec<NetRow> {
    let net = &state.network;
    let line = |owner: Owner<TabId>| {
        let (traffic, now) = net.ledger.owner(&owner);
        NetLine { traffic, now }
    };
    let hosts = |owner: Owner<TabId>| {
        let hosts = net.ledger.hosts(&owner).into_iter();
        hosts.map(|h| NetRow::Host {
            label: net.label(h.ip),
            ip: h.ip,
            line: NetLine {
                traffic: h.traffic,
                now: h.now,
            },
            active: h.active,
        })
    };
    let mut rows = Vec::new();
    for node in walk(b, model, state) {
        match node {
            Node::Fuxx { open } => {
                rows.push(NetRow::Fuxx {
                    line: line(Owner::Fuxx),
                    open,
                });
                if open {
                    rows.extend(hosts(Owner::Fuxx));
                }
            }
            Node::Workspace { id, tabs, open } => rows.push(NetRow::Workspace {
                id,
                name: ws_name(id),
                line: tabs
                    .iter()
                    .map(|t| line(Owner::Tab(*t)))
                    .fold(NetLine::default(), sum),
                open,
            }),
            Node::Tab { id, agent, open } => {
                rows.push(NetRow::Tab {
                    id,
                    name: tab_name(id),
                    agent,
                    line: line(Owner::Tab(id)),
                    open,
                });
                if open {
                    rows.extend(hosts(Owner::Tab(id)));
                }
            }
        }
    }
    if browsers {
        rows.push(NetRow::Web);
    }
    rows.push(NetRow::Foot);
    rows
}

/// `a` and `b` together.
fn sum(a: NetLine, b: NetLine) -> NetLine {
    NetLine {
        traffic: Traffic {
            sent: a.traffic.sent.saturating_add(b.traffic.sent),
            received: a.traffic.received.saturating_add(b.traffic.received),
        },
        now: a.now + b.now,
    }
}

#[cfg(test)]
#[path = "network_rows_tests.rs"]
mod tests;
