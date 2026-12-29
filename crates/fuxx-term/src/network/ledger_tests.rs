use std::net::{IpAddr, SocketAddr};
use std::time::{Duration, Instant};

use crate::resources::Owner;

use super::super::{Flow, Traffic};
use super::*;

const A: &str = "203.0.113.7";
const B: &str = "198.51.100.3";
const C: &str = "192.0.2.1";

fn ip(s: &str) -> IpAddr {
    s.parse().expect("an address")
}

fn flow(pid: u32, local_port: u16, remote: &str, sent: u64, received: u64) -> Flow {
    Flow {
        pid,
        local: SocketAddr::new(ip("192.168.0.5"), local_port),
        remote: SocketAddr::new(ip(remote), 443),
        sent,
        received,
    }
}

/// pid 10 is tab 1's, 20 tab 2's, 1 fuxx's; anything else nobody's.
fn owner_of(pid: u32) -> Option<Owner<u32>> {
    match pid {
        10 => Some(Owner::Tab(1)),
        20 => Some(Owner::Tab(2)),
        1 => Some(Owner::Fuxx),
        _ => None,
    }
}

/// A ledger past its first read (which only sets where each connection stands).
fn primed() -> Ledger<u32> {
    primed_at(Instant::now())
}

const READ: Duration = Duration::from_secs(5);

fn primed_at(at: Instant) -> Ledger<u32> {
    let mut l = Ledger::default();
    l.note(&[], owner_of, at);
    l
}

fn traffic(sent: u64, received: u64) -> Traffic {
    Traffic { sent, received }
}

#[test]
fn growth_adds_read_to_read() {
    let t0 = Instant::now();
    let mut l = primed();
    l.note(&[flow(10, 50000, A, 100, 10)], owner_of, t0);
    l.note(
        &[flow(10, 50000, A, 150, 30)],
        owner_of,
        t0 + Duration::from_secs(5),
    );
    assert_eq!(l.owner(&Owner::Tab(1)), (traffic(150, 30), 1));
}

#[test]
fn a_closed_connection_keeps_its_totals() {
    let t0 = Instant::now();
    let mut l = primed();
    l.note(&[flow(10, 50000, A, 100, 10)], owner_of, t0);
    l.note(&[], owner_of, t0 + Duration::from_secs(5));
    assert_eq!(l.owner(&Owner::Tab(1)), (traffic(100, 10), 0));
    let hosts = l.hosts(&Owner::Tab(1));
    assert_eq!(hosts.len(), 1, "still listed");
    assert_eq!((hosts[0].traffic, hosts[0].now), (traffic(100, 10), 0));
}

#[test]
fn counts_going_down_start_over() {
    let t0 = Instant::now();
    let mut l = primed();
    l.note(&[flow(10, 50000, A, 100, 10)], owner_of, t0);
    l.note(
        &[flow(10, 50000, A, 40, 5)],
        owner_of,
        t0 + Duration::from_secs(5),
    );
    assert_eq!(l.owner(&Owner::Tab(1)).0, traffic(140, 15));
}

#[test]
fn a_new_connection_adds_all_it_has() {
    let t0 = Instant::now();
    let mut l = primed();
    l.note(&[flow(10, 50000, A, 100, 10)], owner_of, t0);
    let read2 = [flow(10, 50000, A, 100, 10), flow(10, 50001, A, 7, 3)];
    l.note(&read2, owner_of, t0 + Duration::from_secs(5));
    assert_eq!(l.owner(&Owner::Tab(1)), (traffic(107, 13), 2));
}

#[test]
fn hosts_by_sent_then_address() {
    let t0 = Instant::now();
    let mut l = primed();
    let read = [
        flow(10, 50000, A, 5, 0),
        flow(10, 50001, B, 9, 0),
        flow(10, 50002, C, 5, 0),
    ];
    l.note(&read, owner_of, t0);
    let order: Vec<IpAddr> = l.hosts(&Owner::Tab(1)).iter().map(|h| h.ip).collect();
    assert_eq!(order, [ip(B), ip(C), ip(A)]);
}

#[test]
fn a_quiet_host_leaves_after_recent() {
    let t0 = Instant::now();
    let mut l = primed();
    l.note(&[flow(10, 50000, A, 100, 10)], owner_of, t0);
    l.note(&[], owner_of, t0 + RECENT - Duration::from_secs(1));
    assert_eq!(l.hosts(&Owner::Tab(1)).len(), 1, "not yet");
    l.note(&[], owner_of, t0 + RECENT);
    assert!(l.hosts(&Owner::Tab(1)).is_empty(), "gone from the list");
    assert_eq!(
        l.owner(&Owner::Tab(1)).0,
        traffic(100, 10),
        "its bytes kept"
    );
    assert!(l.addresses().is_empty());
}

#[test]
fn active_means_moved_this_read() {
    let t0 = Instant::now();
    let mut l = primed();
    l.note(
        &[flow(10, 50000, A, 100, 10), flow(10, 50001, B, 1, 1)],
        owner_of,
        t0,
    );
    let read2 = [flow(10, 50000, A, 120, 10), flow(10, 50001, B, 1, 1)];
    l.note(&read2, owner_of, t0 + Duration::from_secs(5));
    let active: Vec<(IpAddr, bool)> = l
        .hosts(&Owner::Tab(1))
        .iter()
        .map(|h| (h.ip, h.active))
        .collect();
    assert_eq!(active, [(ip(A), true), (ip(B), false)]);
}

#[test]
fn a_pid_with_no_owner_is_not_counted() {
    let mut l = primed();
    l.note(&[flow(99, 50000, A, 100, 10)], owner_of, Instant::now());
    assert!(l.addresses().is_empty());
    assert_eq!(l.owner(&Owner::Fuxx), (Traffic::default(), 0));
}

/// A closed tab's hosts go, but what it moved stays in the total.
#[test]
fn a_closed_tab_stays_in_the_total() {
    let t0 = Instant::now();
    let mut l = primed_at(t0);
    let read = [flow(10, 50000, A, 100, 10), flow(20, 50001, B, 5, 7)];
    l.note(&read, owner_of, t0 + READ);
    l.close(|o| *o != Owner::Tab(2));
    assert_eq!(l.owner(&Owner::Tab(2)), (Traffic::default(), 0));
    assert!(l.hosts(&Owner::Tab(2)).is_empty());
    assert_eq!(l.addresses(), [ip(A)]);
    assert_eq!(l.closed(), traffic(5, 7));
    assert_eq!(l.total(), traffic(105, 17));
    assert_eq!(l.reads()[0].closed, traffic(5, 7), "its part of the bars");
    assert!(!l.reads()[0].moved.contains_key(&Owner::Tab(2)));
    assert_eq!(l.open(), 1);
}

/// The first read only sets where each connection stands: what it carried before fuxx was
/// reading isn't counted.
#[test]
fn the_first_read_is_a_baseline() {
    let t0 = Instant::now();
    let mut l = Ledger::default();
    l.note(&[flow(10, 50000, A, 5_000, 900)], owner_of, t0);
    assert_eq!(l.owner(&Owner::Tab(1)), (Traffic::default(), 1));
    l.note(
        &[flow(10, 50000, A, 5_100, 950)],
        owner_of,
        t0 + Duration::from_secs(5),
    );
    assert_eq!(l.owner(&Owner::Tab(1)).0, traffic(100, 50));
}

/// A connection whose pid had no owner for one read (the service between reads) isn't
/// counted twice when it has one again.
#[test]
fn a_connection_missed_for_a_read_is_not_counted_twice() {
    let t0 = Instant::now();
    let mut l = primed();
    l.note(&[flow(10, 50000, A, 100, 10)], owner_of, t0);
    l.note(
        &[flow(10, 50000, A, 120, 20)],
        |_| None,
        t0 + Duration::from_secs(5),
    );
    l.note(
        &[flow(10, 50000, A, 150, 30)],
        owner_of,
        t0 + Duration::from_secs(10),
    );
    assert_eq!(
        l.owner(&Owner::Tab(1)).0,
        traffic(130, 20),
        "100 + 30, not + 150"
    );
}

/// A socket two processes share (a parent's, kept by its child) is listed under each pid:
/// its bytes are counted once.
#[test]
fn a_shared_socket_is_counted_once() {
    let t0 = Instant::now();
    let mut l = primed();
    let shared = |pid, sent| flow(pid, 50000, A, sent, 0);
    let both = |pid| matches!(pid, 10 | 11).then_some(Owner::Tab(1));
    l.note(&[shared(10, 100), shared(11, 100)], both, t0);
    assert_eq!(l.owner(&Owner::Tab(1)).0.sent, 100);
}

proptest::proptest! {
    /// Whatever the reads say and whichever tabs close, a total never goes down, and the rows add up to it.
    #[test]
    fn a_total_never_goes_down(steps in proptest::collection::vec((0u32..3, 0u16..4, 0u64..1000, 0u64..1000, 0u8..5), 1..60)) {
        let t0 = Instant::now();
        let mut l = primed_at(t0);
        let mut last = Traffic::default();
        for (i, (who, port, sent, received, act)) in steps.into_iter().enumerate() {
            let now = t0 + READ * (i as u32 + 1);
            let pid = [1, 10, 20][who as usize];
            match act {
                0 => l.missed(now),
                1 => l.close(|o| *o != Owner::Tab(2)),
                _ => l.note(&[flow(pid, 50000 + port, A, sent, received)], owner_of, now),
            }
            let total = l.total();
            proptest::prop_assert!(total.sent >= last.sent && total.received >= last.received);
            let owners = [Owner::Fuxx, Owner::Tab(1), Owner::Tab(2)].map(|o| l.owner(&o).0.sent);
            proptest::prop_assert_eq!(owners.iter().sum::<u64>() + l.closed().sent, total.sent);
            last = total;
        }
    }
}
