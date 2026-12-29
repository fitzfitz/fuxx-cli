//! What fuxx and everything it started costs this Mac (M11bb): the status bar's total and the
//! resources popover's breakdown by owner (fuxx itself, or a tab) and process.
//!
//! `sample` reads one `ps` table and, for the app, its background service and every process
//! under them, the footprint and CPU time (`rusage`), and what the whole Mac uses (`mac`);
//! `breakdown` groups a sample under the roots (`tree`), its CPU worked out against the sample before (`spent`).
//! `sample` blocks: call it off the UI thread.

mod mac;
mod programs;
mod rusage;
mod sample;
mod spent;
mod tree;

pub use mac::{MacRead, MacUse, cpu_text, mac_use, read_mac};
pub use programs::{Program, fuxx_programs, program_label, programs};
pub use rusage::read_usage;
pub use sample::{Sample, sample};
pub use tree::{breakdown, memory_text, process_label};

/// One process's cost: its physical footprint (Activity Monitor's Memory) and the CPU time it
/// has used.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    /// Bytes.
    pub footprint: u64,
    pub cpu_ns: u64,
    /// What its children that ended (and theirs) had used, once it collected them.
    pub children_ns: u64,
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

/// One process in the breakdown.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub pid: u32,
    pub name: String,
    pub footprint: u64,
    /// % of one core, `ended` in it.
    pub cpu: f32,
    /// Of that, what programs it ran used that have ended.
    pub ended: f32,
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
    /// What the whole Mac uses; none without two reads of it.
    pub mac: Option<MacUse>,
}

impl<T> Breakdown<T> {
    /// What isn't fuxx's: the Mac's less fuxx's, never below zero.
    pub fn other_apps(&self) -> Option<Cost> {
        let mac = self.mac?;
        Some(Cost {
            footprint: mac.memory_used.saturating_sub(self.total.footprint),
            cpu: (mac.cpu - self.total.cpu).max(0.0),
        })
    }

    /// The Mac's cores.
    pub fn cores(&self) -> u32 {
        match self.mac {
            Some(mac) => mac.cores,
            None => std::thread::available_parallelism().map_or(1, |n| n.get() as u32),
        }
    }
}

#[cfg(test)]
mod tests;
