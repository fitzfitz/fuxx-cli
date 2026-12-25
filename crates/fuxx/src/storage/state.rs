//! The Storage page's state (M11be): the places, what's measured of them, the measure under way
//! (one job at a time: a new one drops the old one's late results), and which rows are open.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Instant;

use fuxx_base::disk::Part;

use super::places::{AgentPlaces, FuxxPlace, Project};

/// A measured row: one of fuxx's places, an agent (its index in `Places::agents`), a project.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum PlaceKey {
    Fuxx(FuxxPlace),
    Agent(usize),
    Project(usize),
}

/// Everything the page measures.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Places {
    pub fuxx: Vec<(FuxxPlace, Vec<PathBuf>)>,
    pub agents: Vec<AgentPlaces>,
    pub projects: Vec<Project>,
}

/// One place measured: its size, its parts (largest first), and a project's worktrees' changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Measured {
    pub key: PlaceKey,
    pub bytes: u64,
    pub parts: Vec<Part>,
    pub changes: Vec<Option<bool>>,
}

#[derive(Debug, Default)]
pub(crate) struct StorageState {
    /// The current measure's id (each `start` takes a new one).
    pub job: u64,
    pub measuring: bool,
    pub measured_at: Option<Instant>,
    pub places: Option<Places>,
    pub sizes: HashMap<PlaceKey, Measured>,
    pub open: HashSet<PlaceKey>,
    /// What the last Clean of the downloaded updates freed.
    pub freed: Option<u64>,
}

impl StorageState {
    /// A new measure of `places`: its id; what was measured before is dropped.
    pub(crate) fn start(&mut self, places: Places) -> u64 {
        self.job += 1;
        self.measuring = true;
        self.places = Some(places);
        self.sizes.clear();
        self.job
    }

    /// The places measure `job` found (dropped unless it's the current one).
    pub(crate) fn placed(&mut self, job: u64, places: Places) {
        if job == self.job {
            self.places = Some(places);
        }
    }

    /// A result of measure `job` (dropped unless it's the current one).
    pub(crate) fn take(&mut self, job: u64, m: Measured) {
        if job == self.job {
            self.sizes.insert(m.key, m);
        }
    }

    /// Measure `job` ended at `now` (an older job's end changes nothing).
    pub(crate) fn done(&mut self, job: u64, now: Instant) {
        if job == self.job {
            self.measuring = false;
            self.measured_at = Some(now);
        }
    }

    /// Opens or closes a row.
    pub(crate) fn toggle(&mut self, key: PlaceKey) {
        if !self.open.remove(&key) {
            self.open.insert(key);
        }
    }
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
