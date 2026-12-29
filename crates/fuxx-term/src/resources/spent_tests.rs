use std::collections::HashMap;
use std::time::Instant;

use proptest::prelude::*;

use super::super::{Sample, Usage};
use super::*;
use crate::procs::Proc;

const S: u64 = 1_000_000_000;

/// One process of a made-up sample: pid, parent, own and children's seconds, start.
#[derive(Clone, Copy)]
struct P(u32, u32, u64, u64, u64);

fn sample(mark: u64, all: &[P], zombies: &[u32]) -> Sample {
    let procs = all
        .iter()
        .map(|p| Proc {
            pid: p.0,
            ppid: p.1,
            pgid: p.0,
            tpgid: 0,
            stat: if zombies.contains(&p.0) { "Z" } else { "S" }.into(),
            args: "x".into(),
        })
        .collect();
    let usage = all
        .iter()
        .map(|p| {
            let usage = Usage {
                footprint: 0,
                cpu_ns: p.2 * S,
                children_ns: p.3 * S,
                started: p.4,
            };
            (p.0, usage)
        })
        .collect();
    Sample::new(Instant::now(), mark, procs, usage)
}

/// Each process's seconds, own and ended, the ones with none left out.
fn secs(now: &Sample, before: &Sample) -> Vec<(u32, u64, u64)> {
    let mut all: Vec<_> = spent(now, before)
        .into_iter()
        .map(|(pid, s)| (pid, s.own / S, s.ended / S))
        .filter(|(_, own, ended)| own + ended > 0)
        .collect();
    all.sort();
    all
}

#[test]
fn a_running_one_counts_what_it_used_since() {
    let before = sample(100, &[P(1, 0, 5, 0, 10)], &[]);
    let now = sample(200, &[P(1, 0, 7, 0, 10)], &[]);
    assert_eq!(secs(&now, &before), [(1, 2, 0)]);
}

#[test]
fn a_new_process_counts_all_its_time() {
    let before = sample(100, &[P(1, 0, 0, 0, 10)], &[]);
    let now = sample(200, &[P(1, 0, 0, 0, 10), P(2, 1, 3, 1, 150)], &[]);
    assert_eq!(secs(&now, &before), [(2, 3, 1)]);
}

#[test]
fn an_old_process_new_to_fuxx_is_only_a_base() {
    let before = sample(100, &[P(1, 0, 0, 0, 10)], &[]);
    let service = P(9, 0, 4000, 9000, 50);
    let now = sample(200, &[P(1, 0, 0, 0, 10), service], &[]);
    assert_eq!(secs(&now, &before), []);
    let later = sample(300, &[P(1, 0, 0, 0, 10), P(9, 0, 4001, 9000, 50)], &[]);
    assert_eq!(secs(&later, &now), [(9, 1, 0)], "from then on it counts");
}

#[test]
fn an_ended_one_counts_through_its_parent() {
    let before = sample(100, &[P(1, 0, 0, 7, 10), P(2, 1, 2, 0, 50)], &[]);
    let now = sample(200, &[P(1, 0, 0, 12, 10)], &[]);
    assert_eq!(
        secs(&now, &before),
        [(1, 0, 3)],
        "2 of its 5 s were counted"
    );
}

#[test]
fn one_that_came_and_went_between_reads() {
    let before = sample(100, &[P(1, 0, 0, 0, 10)], &[]);
    let now = sample(200, &[P(1, 0, 0, 4, 10)], &[]);
    assert_eq!(secs(&now, &before), [(1, 0, 4)]);
}

#[test]
fn a_parent_that_ended_too() {
    // 3 (at 2 s) was collected by 2 (own 1 s, children 4 s), then 2 by 1.
    let before = sample(
        100,
        &[P(1, 0, 0, 0, 10), P(2, 1, 1, 4, 20), P(3, 2, 2, 0, 30)],
        &[],
    );
    // 3 ended at 5 s, 2 at 2 s: 2 + 4 + 5 = 11 s went to 1.
    let now = sample(200, &[P(1, 0, 0, 11, 10)], &[]);
    assert_eq!(secs(&now, &before), [(1, 0, 4)], "11 less 1 + 4 + 2");
}

#[test]
fn a_zombie_keeps_its_time() {
    let before = sample(100, &[P(1, 0, 0, 0, 10), P(2, 1, 2, 0, 50)], &[]);
    let dead = sample(200, &[P(1, 0, 0, 0, 10), P(2, 1, 5, 0, 50)], &[2]);
    assert_eq!(
        secs(&dead, &before),
        [(1, 0, 3)],
        "it has no row: its parent"
    );
    let collected = sample(300, &[P(1, 0, 0, 5, 10)], &[]);
    assert_eq!(secs(&collected, &dead), [], "all of it was counted");
}

#[test]
fn one_that_moved_away_takes_nothing_back() {
    let before = sample(100, &[P(1, 0, 0, 0, 10), P(2, 1, 60, 0, 50)], &[]);
    let mut now = sample(200, &[P(1, 0, 0, 5, 10)], &[]);
    now.elsewhere.insert(2);
    assert_eq!(secs(&now, &before), [(1, 0, 5)]);
}

/// `top` and `sudo` run as root: macOS says nothing of them while they run, then gives their parent all their time at once.
#[test]
fn a_refused_one_that_ends_is_no_spike() {
    let read = |mark: u64, all: &[P], refused: &[u32]| {
        let mut s = sample(mark, all, &[]);
        s.refused = refused.iter().copied().collect();
        s.usage.retain(|pid, _| !s.refused.contains(pid));
        s
    };
    let shell = |own, children| P(1, 0, own, children, 10);
    let before = read(100, &[shell(3, 5), P(2, 1, 0, 0, 0)], &[2]);
    let running = read(200, &[shell(3, 6), P(2, 1, 0, 0, 0)], &[2]);
    assert_eq!(secs(&running, &before), [(1, 0, 1)], "while it runs");
    let ended = read(300, &[shell(4, 606)], &[]);
    assert_eq!(
        secs(&ended, &running),
        [(1, 1, 0)],
        "its 600 s aren't this read's"
    );
    let later = read(400, &[shell(4, 608)], &[]);
    assert_eq!(secs(&later, &ended), [(1, 0, 2)], "from then on it counts");
}

#[test]
fn a_reused_pid_is_another_process() {
    let before = sample(100, &[P(1, 0, 0, 0, 10), P(2, 1, 9, 0, 50)], &[]);
    let now = sample(200, &[P(1, 0, 0, 10, 10), P(2, 1, 3, 0, 150)], &[]);
    assert_eq!(secs(&now, &before), [(1, 0, 1), (2, 3, 0)]);
}

#[test]
fn time_that_goes_back_counts_nothing() {
    let before = sample(100, &[P(1, 0, 9, 9, 10)], &[]);
    let now = sample(200, &[P(1, 0, 3, 3, 10)], &[]);
    assert_eq!(secs(&now, &before), []);
}

/// A made-up Mac: processes start, use CPU, end and are collected; `given` is what was handed out.
struct World {
    clock: u64,
    next: u32,
    /// pid → parent, own, children's, start, ended.
    all: HashMap<u32, (u32, u64, u64, u64, bool)>,
    given: u64,
}

impl World {
    fn sample(&mut self) -> Sample {
        self.clock += 1;
        let mark = self.clock;
        self.clock += 1;
        let all: Vec<P> = (self.all.iter())
            .map(|(pid, p)| P(*pid, p.0, p.1, p.2, p.3))
            .collect();
        let dead: Vec<u32> = (self.all.iter())
            .filter(|(_, p)| p.4)
            .map(|(pid, _)| *pid)
            .collect();
        sample(mark, &all, &dead)
    }

    fn step(&mut self, what: u8, which: prop::sample::Index) {
        let mut live: Vec<u32> = (self.all.iter())
            .filter(|(_, p)| !p.4)
            .map(|(pid, _)| *pid)
            .collect();
        live.sort();
        let pid = live[which.index(live.len())];
        let childless = !self.all.values().any(|p| p.0 == pid);
        match what {
            0 | 1 => {
                self.clock += 1;
                self.next += 1;
                (self.all).insert(self.next, (pid, 0, 0, self.clock, false));
            }
            2 | 3 => {
                self.all.get_mut(&pid).unwrap().1 += 3;
                self.given += 3;
            }
            4 if pid != 1 && childless => self.all.get_mut(&pid).unwrap().4 = true,
            _ => {
                let dead = (self.all.iter()).find(|(_, p)| p.4).map(|(pid, _)| *pid);
                if let Some((parent, own, children, ..)) = dead.and_then(|d| self.all.remove(&d)) {
                    self.all.get_mut(&parent).unwrap().2 += own + children;
                }
            }
        }
    }
}

proptest! {
    #[test]
    fn every_second_is_counted_once(
        reads in prop::collection::vec(
            prop::collection::vec((0u8..7, any::<prop::sample::Index>()), 0..12),
            1..8,
        )
    ) {
        let mut world = World { clock: 10, next: 1, all: HashMap::new(), given: 0 };
        world.all.insert(1, (0, 0, 0, 1, false));
        let mut before = world.sample();
        let mut counted = 0;
        for steps in reads {
            for (what, which) in steps {
                world.step(what, which);
            }
            let now = world.sample();
            counted += spent(&now, &before).values().map(|s| s.own + s.ended).sum::<u64>();
            prop_assert_eq!(counted, world.given * S);
            before = now;
        }
    }
}
