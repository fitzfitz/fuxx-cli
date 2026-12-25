//! The Storage page's state (M11be): the places, what's measured of them, the measure under way
//! (one job at a time: a new one drops the old one's late results), and which rows are open (by
//! the place's name, so an opened row stays open when a new measure finds the places in another
//! order).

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
    /// The open rows' ids (`Places::id`).
    pub open: HashSet<String>,
    /// What the last Clean of the downloaded updates freed, or why it failed.
    pub freed: Option<u64>,
    pub clean_problem: Option<String>,
}

impl Places {
    /// A row's lasting id: an agent's name, a project's folder (none: no such row).
    pub(crate) fn id(&self, key: PlaceKey) -> Option<String> {
        match key {
            PlaceKey::Fuxx(place) => Some(format!("fuxx:{}", place.label())),
            PlaceKey::Agent(ix) => self.agents.get(ix).map(|a| format!("agent:{}", a.name)),
            PlaceKey::Project(ix) => self
                .projects
                .get(ix)
                .map(|p| format!("project:{}", p.root.display())),
        }
    }
}

impl StorageState {
    /// A new measure of `places`: its id; what was measured before (and what the last Clean
    /// said) is dropped.
    pub(crate) fn start(&mut self, places: Places) -> u64 {
        self.job += 1;
        self.measuring = true;
        self.freed = None;
        self.clean_problem = None;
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

    /// Settings closed: a measure under way stops, and is measured again on the next open.
    pub(crate) fn stopped(&mut self) {
        if self.measuring {
            self.measuring = false;
            self.measured_at = None;
        }
    }

    /// The page needs a measure: never measured, or the last one was stopped before its end.
    pub(crate) fn needs_measure(&self) -> bool {
        self.job == 0 || (!self.measuring && self.measured_at.is_none())
    }

    fn id(&self, key: PlaceKey) -> Option<String> {
        self.places.as_ref()?.id(key)
    }

    /// Whether a row is open.
    pub(crate) fn is_open(&self, key: PlaceKey) -> bool {
        self.id(key).is_some_and(|id| self.open.contains(&id))
    }

    /// Opens or closes a row.
    pub(crate) fn toggle(&mut self, key: PlaceKey) {
        if let Some(id) = self.id(key)
            && !self.open.remove(&id)
        {
            self.open.insert(id);
        }
    }
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
