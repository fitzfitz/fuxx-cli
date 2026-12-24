//! What fuxx and everything it started costs this Mac (M11bb): the status bar's total and the
//! resources popover's breakdown by owner (fuxx itself, or a tab) and process.
//!
//! `sample` reads one `ps` table and, for the app, its background service and every process
//! under them, the footprint and CPU time (`rusage`); `breakdown` groups a sample under the
//! roots (`tree`); `energy` reads Energy Impact from `top` (costly: only while the popover is
//! open). `sample` and `energy` block: call them off the UI thread.

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use crate::procs::{Proc, descendants, ps_table};

mod energy;
mod rusage;
mod tree;

pub use energy::{TOP_CAP, energy, parse_top};
pub use rusage::read_usage;
pub use tree::{breakdown, cpu_percent, memory_text, process_label};

/// One process's cost: its physical footprint (Activity Monitor's Memory) and the CPU time it
/// has used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Usage {
    /// Bytes.
    pub footprint: u64,
    pub cpu_ns: u64,
    /// When the process started (Mach units): another process on a reused pid has another.
    pub started: u64,
}

/// Whose a process is: fuxx's own (the app, the service, a helper) or a tab's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Owner<T> {
    Fuxx,
    Tab(T),
}

/// The processes a breakdown starts from: the app and its service (owned by fuxx), and each
/// tab's shell or agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Roots<T> {
    pub app: u32,
    pub service: Option<u32>,
    pub tabs: Vec<(u32, T)>,
}

/// fuxx's processes at one moment: the app, the service and everything under them, and what
/// each costs.
#[derive(Clone, Debug)]
pub struct Sample {
    pub at: Instant,
    pub procs: Vec<Proc>,
    pub usage: HashMap<u32, Usage>,
}

/// One process in the breakdown.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub pid: u32,
    pub name: String,
    pub footprint: u64,
    /// % of one core.
    pub cpu: f32,
}

/// What something costs: its footprint (bytes) and CPU (% of one core).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cost {
    pub footprint: u64,
    pub cpu: f32,
}

/// One owner's cost and its processes, largest first.
#[derive(Clone, Debug, PartialEq)]
pub struct OwnerCost<T> {
    pub owner: Owner<T>,
    pub cost: Cost,
    pub rows: Vec<Row>,
}

/// The whole cost and each owner's; largest first.
#[derive(Clone, Debug, PartialEq)]
pub struct Breakdown<T> {
    pub total: Cost,
    pub owners: Vec<OwnerCost<T>>,
}

/// fuxx's processes now: one `ps` table, kept to the app's and the service's trees, then each
/// one's usage. None when `ps` fails.
pub fn sample(app: u32, service: Option<u32>) -> Option<Sample> {
    let table = ps_table()?;
    let mut ours: HashSet<u32> = std::iter::once(app).chain(service).collect();
    for root in [Some(app), service].into_iter().flatten() {
        ours.extend(descendants(&table, root));
    }
    let procs: Vec<Proc> = table
        .into_iter()
        .filter(|p| ours.contains(&p.pid))
        .collect();
    let usage = procs
        .iter()
        .filter_map(|p| Some((p.pid, read_usage(p.pid)?)))
        .collect();
    Some(Sample {
        at: Instant::now(),
        procs,
        usage,
    })
}

#[cfg(test)]
mod tests;
