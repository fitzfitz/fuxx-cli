use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use fuxx_term::procs::Proc;
use fuxx_term::resources::{Owner, Roots, Sample, Usage};

use super::*;
use fuxx_workspace::model::TabId;

const MB: u64 = 1024 * 1024;

fn proc(pid: u32, ppid: u32) -> Proc {
    Proc {
        pid,
        ppid,
        pgid: pid,
        tpgid: 0,
        stat: "S".into(),
        args: format!("p{pid}"),
    }
}

/// The app (1) with tabs 10 and 20 under it, `a_mb` and `b_mb` MB.
fn sample(a_mb: u64, b_mb: u64, at: Instant) -> (Sample, Roots<TabKey>) {
    let procs = vec![proc(1, 0), proc(10, 1), proc(20, 1)];
    let usage = HashMap::from([
        (
            1,
            Usage {
                footprint: 0,
                cpu_ns: 0,
                started: 1,
            },
        ),
        (
            10,
            Usage {
                footprint: a_mb * MB,
                cpu_ns: 0,
                started: 1,
            },
        ),
        (
            20,
            Usage {
                footprint: b_mb * MB,
                cpu_ns: 0,
                started: 1,
            },
        ),
    ]);
    let roots = Roots {
        app: 1,
        service: None,
        tabs: vec![(10, TabId(1)), (20, TabId(2))],
    };
    (Sample { at, procs, usage }, roots)
}

fn order(r: &Resources) -> Vec<Owner<TabKey>> {
    r.shown()
        .unwrap()
        .owners
        .iter()
        .map(|o| o.owner)
        .filter(|o| *o != Owner::Fuxx)
        .collect()
}

#[test]
fn due_every_five_seconds() {
    let t0 = Instant::now();
    let mut r = Resources::default();
    assert!(r.due(t0));
    r.ask();
    assert!(!r.due(t0), "one read at a time");
    let (s, roots) = sample(1, 1, t0);
    r.take(Some(s), &roots, t0);
    assert!(!r.due(t0 + Duration::from_secs(4)));
    assert!(r.due(t0 + RESOURCES_REFRESH));
}

#[test]
fn a_failed_read_waits_too() {
    let t0 = Instant::now();
    let mut r = Resources::default();
    r.ask();
    r.take(
        None,
        &Roots {
            app: 1,
            service: None,
            tabs: vec![],
        },
        t0,
    );
    assert!(r.shown().is_none());
    assert!(!r.due(t0 + Duration::from_secs(1)));
    assert!(r.due(t0 + RESOURCES_REFRESH));
}

#[test]
fn energy_only_while_open() {
    let t0 = Instant::now();
    let mut r = Resources::default();
    assert!(!r.energy_due(t0));
    r.set_open(true);
    assert!(r.energy_due(t0));
    assert_eq!(*r.energy(), EnergyShown::Pending);
}

#[test]
fn energy_failed_waits_thirty_seconds() {
    let t0 = Instant::now();
    let mut r = Resources::default();
    r.set_open(true);
    r.ask_energy();
    assert!(!r.energy_due(t0), "one top at a time");
    r.take_energy(None, t0);
    assert_eq!(*r.energy(), EnergyShown::Failed);
    assert!(!r.energy_due(t0 + Duration::from_secs(29)));
    assert!(r.energy_due(t0 + ENERGY_RETRY));
}

#[test]
fn energy_read_every_five_seconds() {
    let t0 = Instant::now();
    let mut r = Resources::default();
    r.set_open(true);
    r.ask_energy();
    r.take_energy(Some(HashMap::from([(1, 2.5)])), t0);
    assert_eq!(*r.energy(), EnergyShown::Ready(HashMap::from([(1, 2.5)])));
    assert!(
        !r.energy_due(t0 + Duration::from_secs(4)),
        "not back to back"
    );
    assert!(r.energy_due(t0 + RESOURCES_REFRESH));
}

#[test]
fn energy_answer_after_close_is_dropped() {
    let t0 = Instant::now();
    let mut r = Resources::default();
    r.set_open(true);
    r.ask_energy();
    r.set_open(false);
    r.take_energy(Some(HashMap::from([(1, 2.5)])), t0);
    assert_eq!(*r.energy(), EnergyShown::Pending);
    assert!(!r.energy_due(t0));
}

#[test]
fn relist_once_per_unknown_session() {
    let mut asked = HashSet::new();
    let pids = HashMap::from([(1, 100)]);
    assert_eq!(unknown_sessions(&asked, &[1, 2, 3], &pids), vec![2, 3]);
    asked.extend([2, 3]);
    assert_eq!(unknown_sessions(&asked, &[1, 2, 3, 4], &pids), vec![4]);
}

#[test]
fn relist_marks_what_it_asks() {
    let mut r = Resources::default();
    assert_eq!(r.relist(&[7]), vec![7]);
    assert_eq!(r.relist(&[7]), Vec::<u64>::new());
    r.set_service_pids([(7, 700)]);
    assert_eq!(r.service_pid(7), Some(700));
}

#[test]
fn order_holds_within_ten_percent() {
    let t0 = Instant::now();
    let mut r = Resources::default();
    let (s, roots) = sample(100, 95, t0);
    r.take(Some(s), &roots, t0);
    let (a, b) = (Owner::Tab(TabId(1)), Owner::Tab(TabId(2)));
    assert_eq!(order(&r), vec![a, b]);
    let (s, roots) = sample(100, 105, t0);
    r.take(Some(s), &roots, t0);
    assert_eq!(order(&r), vec![a, b], "105 isn't 10% past 100");
    let (s, roots) = sample(100, 111, t0);
    r.take(Some(s), &roots, t0);
    assert_eq!(order(&r), vec![b, a]);
}

#[test]
fn steady_keeps_rows_too() {
    let prev = [1u32, 2];
    let mut items = vec![(2u32, 105u64), (1, 100)];
    steady(&prev, &mut items, |i| i.0, |i| i.1);
    assert_eq!(items, vec![(1, 100), (2, 105)]);
    let mut items = vec![(3u32, 50u64), (2, 120), (1, 100)];
    steady(&prev, &mut items, |i| i.0, |i| i.1);
    assert_eq!(items, vec![(2, 120), (1, 100), (3, 50)]);
}

#[test]
fn bar_off_stops_reads_and_closes_popover() {
    let mut r = Resources::default();
    r.set_open(true);
    assert!(r.wanted(true, true));
    assert!(r.open(), "the bar on keeps it open");
    assert!(!r.wanted(false, true), "the window hidden");
    assert!(r.open(), "hiding the window doesn't close it");
    assert!(!r.wanted(true, false), "the status bar off");
    assert!(!r.open(), "no bar, no popover (and no top)");
    r.frozen = true;
    assert!(!r.wanted(true, true), "the screenshots read nothing");
}

/// A Stop that sent nothing (M11bc): the list is read again at once, not 5 s later.
#[test]
fn read_now_makes_a_read_due() {
    let t0 = Instant::now();
    let mut r = Resources::default();
    let (s, roots) = sample(100, 50, t0);
    r.ask();
    r.take(Some(s), &roots, t0);
    assert!(!r.due(t0), "the next read is 5 s away");
    r.read_now();
    assert!(r.due(t0));
}

#[test]
fn a_failed_relist_is_asked_again() {
    let mut r = Resources::default();
    assert_eq!(r.relist(&[7, 8]), vec![7, 8]);
    r.relist_failed(&[7, 8]);
    assert_eq!(r.relist(&[7, 8]), vec![7, 8], "the next read asks again");
    assert_eq!(r.relist(&[7, 8]), Vec::<u64>::new());
}

#[test]
fn a_read_after_a_long_gap_is_only_a_baseline() {
    let t0 = Instant::now();
    let mut r = Resources::default();
    let cpu = |r: &Resources| r.shown().unwrap().total.cpu;
    let with_cpu = |at: Instant, ns: u64| {
        let (mut s, roots) = sample(100, 50, at);
        s.usage.get_mut(&10).unwrap().cpu_ns = ns;
        (s, roots)
    };
    let (s, roots) = with_cpu(t0, 0);
    r.take(Some(s), &roots, t0);
    // The window hidden a minute: tab 10 busy 30 s of it, then idle once shown again.
    let t1 = t0 + Duration::from_secs(60);
    let (s, roots) = with_cpu(t1, 30_000_000_000);
    r.take(Some(s), &roots, t1);
    assert_eq!(cpu(&r), 0.0, "no minute-long average shown");
    assert!(r.due(t1 + Duration::from_secs(1)), "the next read soon");
    let t2 = t1 + Duration::from_secs(1);
    let (s, roots) = with_cpu(t2, 30_000_000_000);
    r.take(Some(s), &roots, t2);
    assert_eq!(cpu(&r), 0.0, "idle over the last second");
}
