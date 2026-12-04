//! What the account rows show (Task 3): each account's last known status, and whether a probe is reading it now. One
//! probe per account at a time; while it runs the row keeps what it knew. Must not: run the probes.

use crate::accounts::{AccountId, Status};
use std::collections::{HashMap, HashSet};

/// An account's status as its row shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Shown {
    NotChecked,
    /// The first probe runs.
    Checking,
    Known(Status),
}

#[derive(Debug, Default)]
pub(crate) struct Statuses {
    known: HashMap<(String, AccountId), Status>,
    running: HashSet<(String, AccountId)>,
}

impl Statuses {
    /// A probe of `agent`'s account `id` begins; false when one already runs.
    pub(crate) fn begin(&mut self, agent: &str, id: &AccountId) -> bool {
        self.running.insert((agent.to_string(), id.clone()))
    }

    /// Its probe read `status`.
    pub(crate) fn finish(&mut self, agent: &str, id: &AccountId, status: Status) {
        let key = (agent.to_string(), id.clone());
        self.running.remove(&key);
        self.known.insert(key, status);
    }

    pub(crate) fn shown(&self, agent: &str, id: &AccountId) -> Shown {
        let key = (agent.to_string(), id.clone());
        match self.known.get(&key) {
            Some(status) => Shown::Known(status.clone()),
            None if self.running.contains(&key) => Shown::Checking,
            None => Shown::NotChecked,
        }
    }
}
