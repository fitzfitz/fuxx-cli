use std::collections::HashSet;
use std::net::{IpAddr, SocketAddr};
use std::time::Instant;

use fuxx_term::network::{Flow, Traffic};
use fuxx_term::resources::Owner;
use gpui::SharedString;

use super::*;
use crate::status_bar::Resources;
use crate::status_bar::resources_rows::tests::{Fixture, fixture};
use crate::status_bar::resources_rows::{OpenKey, PopRow, pop_rows};
use fuxx_workspace::model::{TabId, WorkspaceId};

const A: &str = "203.0.113.7";
const B: &str = "198.51.100.3";

fn ip(s: &str) -> IpAddr {
    s.parse().expect("an address")
}

fn flow(pid: u32, port: u16, remote: &str, sent: u64, received: u64) -> Flow {
    Flow {
        pid,
        local: SocketAddr::new(ip("192.168.0.5"), port),
        remote: SocketAddr::new(ip(remote), 443),
        sent,
        received,
    }
}

/// The fixture's tree, with traffic: agent tab `b` (pids 20, 21) to A (900 sent) and B (100),
/// terminal tab `c` (pid 30) to A (50), fuxx (pid 1) to B (10); B named.
fn state(f: &Fixture, toggled: &[OpenKey]) -> Resources {
    let (_, b, c) = f.tabs;
    let owner_of = move |pid: u32| match pid {
        20 | 21 => Some(Owner::Tab(b)),
        30 => Some(Owner::Tab(c)),
        1 => Some(Owner::Fuxx),
        _ => None,
    };
    let flows = [
        flow(20, 50000, A, 900, 90),
        flow(21, 50001, B, 100, 10),
        flow(30, 50002, A, 50, 5),
        flow(1, 50003, B, 10, 1),
    ];
    let mut state = Resources::default();
    state.toggled = toggled.iter().copied().collect::<HashSet<_>>();
    let net = &mut state.network;
    let now = Instant::now();
    // The first read only sets where connections stand; these opened after it.
    net.take(Some(Vec::new()), owner_of, |_| true, now);
    net.take(Some(flows.to_vec()), owner_of, |_| true, now);
    net.named(vec![(ip(B), Some(Some("b.example".into())))]);
    state
}

fn rows(f: &Fixture, state: &Resources, browsers: bool) -> Vec<NetRow> {
    let ws_name = |w: WorkspaceId| SharedString::from(format!("ws{}", w.0));
    let tab_name = |t: TabId| SharedString::from(format!("tab{}", t.0));
    net_rows(&f.breakdown, &f.model, ws_name, tab_name, state, browsers)
}

fn traffic(sent: u64, received: u64) -> Traffic {
    Traffic { sent, received }
}

#[test]
fn network_rows_follow_the_resources_order() {
    let f = fixture();
    let s = state(&f, &[]);
    let ws_name = |w: WorkspaceId| SharedString::from(format!("ws{}", w.0));
    let tab_name = |t: TabId| SharedString::from(format!("tab{}", t.0));
    let pop = pop_rows(&f.breakdown, &f.model, ws_name, tab_name, &s, false);
    let pop_tabs: Vec<TabId> = (pop.iter())
        .filter_map(|r| match r {
            PopRow::Tab { id, .. } => Some(*id),
            _ => None,
        })
        .collect();
    let net_tabs: Vec<TabId> = (rows(&f, &s, false).iter())
        .filter_map(|r| match r {
            NetRow::Tab { id, .. } => Some(*id),
            _ => None,
        })
        .collect();
    assert_eq!(net_tabs, pop_tabs);
}

#[test]
fn workspace_sums_its_tabs() {
    let f = fixture();
    let got = rows(&f, &state(&f, &[]), false);
    let line = |want: WorkspaceId| {
        got.iter().find_map(|r| match r {
            NetRow::Workspace { id, line, .. } if *id == want => Some(*line),
            _ => None,
        })
    };
    let one = NetLine {
        traffic: traffic(1000, 100),
        now: 2,
    };
    assert_eq!(line(f.ws.0), Some(one), "tab a (nothing) + tab b");
    assert_eq!(line(f.ws.1).map(|l| l.traffic), Some(traffic(50, 5)));
}

#[test]
fn opened_tab_lists_its_hosts() {
    let f = fixture();
    let got = rows(&f, &state(&f, &[OpenKey::Tab(f.tabs.1)]), false);
    let at = (got.iter())
        .position(|r| matches!(r, NetRow::Tab { id, .. } if *id == f.tabs.1))
        .expect("tab b");
    let hosts: Vec<(String, u64)> = got[at + 1..]
        .iter()
        .map_while(|r| match r {
            NetRow::Host { label, line, .. } => Some((label.clone(), line.traffic.sent)),
            _ => None,
        })
        .collect();
    assert_eq!(
        hosts,
        [(A.to_string(), 900), ("b.example".to_string(), 100)],
        "largest sent first; a named host by its name"
    );
}

#[test]
fn fuxx_row_opens_to_its_hosts() {
    let f = fixture();
    let got = rows(&f, &state(&f, &[OpenKey::Fuxx]), false);
    assert!(matches!(got[0], NetRow::Fuxx { open: true, .. }));
    assert!(matches!(&got[1], NetRow::Host { label, .. } if label == "b.example"));
}

#[test]
fn foot_last_web_line_with_a_browser() {
    let f = fixture();
    let s = state(&f, &[]);
    let plain = rows(&f, &s, false);
    assert_eq!(plain.last(), Some(&NetRow::Foot));
    assert!(!plain.contains(&NetRow::Web));
    let with = rows(&f, &s, true);
    assert_eq!(&with[with.len() - 2..], [NetRow::Web, NetRow::Foot]);
}
