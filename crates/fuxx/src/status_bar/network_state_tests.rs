use std::net::{IpAddr, SocketAddr};
use std::time::Instant;

use fuxx_term::network::Flow;
use fuxx_term::resources::Owner;

use super::*;
use fuxx_workspace::model::TabId;

const TAB: TabId = TabId(1);

fn ip(s: &str) -> IpAddr {
    s.parse().expect("an address")
}

fn flow(local_port: u16, remote: &str) -> Flow {
    Flow {
        pid: 10,
        local: SocketAddr::new(ip("192.168.0.5"), local_port),
        remote: SocketAddr::new(ip(remote), 443),
        sent: 1,
        received: 1,
    }
}

fn tab_owns(pid: u32) -> Option<Owner<TabId>> {
    (pid == 10).then_some(Owner::Tab(TAB))
}

#[test]
fn view_starts_on_resources() {
    assert_eq!(NetworkState::default().view, View::Resources);
}

#[test]
fn names_asked_once_at_most_four() {
    let mut n = NetworkState::default();
    let flows: Vec<Flow> = (1..=6)
        .map(|i| flow(50000 + i, &format!("203.0.113.{i}")))
        .collect();
    n.take(Some(flows), tab_owns, |_| true, Instant::now());
    let first = n.next_asks();
    assert_eq!(first.len(), NAMES_PER_READ);
    assert_eq!(n.next_asks().len(), 2, "the rest, next read");
    assert!(n.next_asks().is_empty(), "each asked once");
    n.named(vec![(first[0], Some(None))]);
    assert!(
        !n.next_asks().contains(&first[0]),
        "an answer, even none, is kept"
    );
}

/// A lookup that failed (timed out) is asked again with the next read.
#[test]
fn a_failed_lookup_is_asked_again() {
    let mut n = NetworkState::default();
    let flows = vec![flow(50000, "203.0.113.7")];
    n.take(Some(flows), tab_owns, |_| true, Instant::now());
    let asked = n.next_asks();
    n.named(vec![(asked[0], None)]);
    assert_eq!(n.next_asks(), asked, "asked again");
}

/// A host no longer listed (its tab closed) takes its name with it.
#[test]
fn names_follow_the_listed_hosts() {
    let mut n = NetworkState::default();
    let now = Instant::now();
    let flows = vec![flow(50000, "203.0.113.7")];
    n.take(Some(flows), tab_owns, |_| true, now);
    let asked = n.next_asks();
    n.named(vec![(asked[0], Some(Some("a.example".into())))]);
    n.take(Some(Vec::new()), tab_owns, |o| *o == Owner::Fuxx, now);
    assert!(n.names.is_empty(), "{:?}", n.names);
}

#[test]
fn label_is_the_name_else_the_address() {
    let mut n = NetworkState::default();
    let a = ip("203.0.113.7");
    assert_eq!(n.label(a), "203.0.113.7", "before the answer");
    n.named(vec![(a, Some(Some("sm-in-f95.1e100.net".into())))]);
    assert_eq!(n.label(a), "sm-in-f95.1e100.net");
    let b = ip("198.51.100.3");
    n.named(vec![(b, Some(None))]);
    assert_eq!(n.label(b), "198.51.100.3", "no name: the address");
}

#[test]
fn failed_read_keeps_the_ledger() {
    let mut n = NetworkState::default();
    let now = Instant::now();
    n.take(
        Some(vec![flow(50000, "203.0.113.7")]),
        tab_owns,
        |_| true,
        now,
    );
    let before = n.ledger.owner(&Owner::Tab(TAB));
    n.take(None, tab_owns, |_| true, now);
    assert_eq!(
        n.ledger.owner(&Owner::Tab(TAB)),
        before,
        "a failed read keeps the totals"
    );
    n.take(None, tab_owns, |o| *o == Owner::Fuxx, now);
    assert_eq!(
        n.ledger.owner(&Owner::Tab(TAB)),
        Default::default(),
        "a tab that's gone is dropped, even when the read failed"
    );
}
