//! One read of fuxx's processes: which run, what each has used, and the Mac's own counters. `sample` blocks (one `ps`,
//! then kernel calls): call it off the UI thread. Must not: work anything out (`tree`, `spent`).

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use super::rusage::{Untold, ask_usage, process_clock, read_usage};
use super::{MacRead, Usage, read_mac};
use crate::procs::{Proc, descendants, ps_table};

/// fuxx's processes at one moment: the app, the service and everything under them, and what
/// each costs.
#[derive(Clone, Debug)]
pub struct Sample {
    pub at: Instant,
    /// The same moment on the clock processes' starts are told in (`Usage::started`), taken before the `ps`.
    pub mark: u64,
    pub procs: Vec<Proc>,
    pub usage: HashMap<u32, Usage>,
    /// Processes of the sample before that are out of fuxx's tree now but still run.
    pub elsewhere: HashSet<u32>,
    /// Processes in the tree that run but that macOS won't tell the usage of (another user's: `top`, `sudo` and what it runs).
    pub refused: HashSet<u32>,
    /// The Mac's own counters; none when the kernel didn't say.
    pub mac: Option<MacRead>,
}

impl Sample {
    /// `procs` and what each uses, at `at` (`mark` on the processes' clock); nothing known of the Mac.
    pub fn new(at: Instant, mark: u64, procs: Vec<Proc>, usage: HashMap<u32, Usage>) -> Self {
        Self {
            at,
            mark,
            procs,
            usage,
            elsewhere: HashSet::new(),
            refused: HashSet::new(),
            mac: None,
        }
    }

    /// Its processes and their starts, for the next `sample`.
    pub fn known(&self) -> HashMap<u32, u64> {
        self.usage.iter().map(|(p, u)| (*p, u.started)).collect()
    }
}

/// fuxx's processes now: one `ps` table, kept to the app's and the service's trees, then each
/// one's usage. `known`: the sample before's processes (`Sample::known`; none yet: empty). None when `ps` fails.
pub fn sample(app: u32, service: Option<u32>, known: &HashMap<u32, u64>) -> Option<Sample> {
    let mark = process_clock();
    let table = ps_table()?;
    let mut ours: HashSet<u32> = std::iter::once(app).chain(service).collect();
    for root in [Some(app), service].into_iter().flatten() {
        ours.extend(descendants(&table, root));
    }
    let procs: Vec<Proc> = table
        .into_iter()
        .filter(|p| ours.contains(&p.pid))
        .collect();
    let mut usage = HashMap::new();
    let mut refused = HashSet::new();
    for p in &procs {
        match ask_usage(p.pid) {
            Ok(u) => drop(usage.insert(p.pid, u)),
            Err(Untold::Refused) => drop(refused.insert(p.pid)),
            // The `ps` of `ps_table` itself, for one.
            Err(Untold::Gone) => {}
        }
    }
    let elsewhere = (known.iter())
        .filter(|(pid, _)| !usage.contains_key(pid))
        .filter(|(pid, started)| read_usage(**pid).is_some_and(|u| u.started == **started))
        .map(|(pid, _)| *pid)
        .collect();
    Some(Sample {
        elsewhere,
        refused,
        mac: read_mac(),
        ..Sample::new(Instant::now(), mark, procs, usage)
    })
}
