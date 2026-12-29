//! What each of the last reads moved (M11bo, pure): `READS` of them, the oldest first, each split
//! by owner, with a closed owner's part under `closed`; and a rate in words. The first read only
//! says where counting starts, so it has no bar, and neither has the first one after a gap: what
//! moved while nothing was read would show as a spike that never was. A read that failed leaves
//! the bars as they are, and the next good one covers its time too.
//!
//! Must not: run anything, hold totals (`Ledger` does), or read a clock (`now` is handed in).

use std::collections::{HashMap, VecDeque};
use std::hash::Hash;
use std::time::{Duration, Instant};

use super::{Traffic, bytes_text};
use crate::resources::Owner;

/// How many reads are kept: two minutes of them.
pub const READS: usize = 24;

/// Longer than this since the last read or try, and the bars start over (a read comes every 5 s).
const GAP: Duration = Duration::from_secs(10);

/// One read: what each owner moved in the `secs` since the last good one.
#[derive(Clone, Debug)]
pub struct Read<T> {
    pub secs: f32,
    /// Only the owners that moved something.
    pub moved: HashMap<Owner<T>, Traffic>,
    /// What owners closed since then moved.
    pub closed: Traffic,
}

impl<T> Read<T> {
    /// What everyone moved, the closed ones too.
    pub fn total(&self) -> Traffic {
        (self.moved.values()).fold(self.closed, |all, one| all.plus(*one))
    }

    /// `bytes` of this read as bytes a second.
    pub fn per_sec(&self, bytes: u64) -> f64 {
        match self.secs > 0.0 {
            true => bytes as f64 / f64::from(self.secs),
            false => 0.0,
        }
    }
}

/// The last `READS` reads.
#[derive(Debug)]
pub(super) struct History<T> {
    pub(super) reads: VecDeque<Read<T>>,
    /// The last good read: the next one counts from it (none: the next one is a base).
    pub(super) good: Option<Instant>,
    /// The last read or try.
    tried: Option<Instant>,
}

impl<T> Default for History<T> {
    fn default() -> Self {
        Self {
            reads: VecDeque::new(),
            good: None,
            tried: None,
        }
    }
}

impl<T: Eq + Hash> History<T> {
    /// A read at `now` in which each owner `moved` this much.
    pub(super) fn note(&mut self, moved: HashMap<Owner<T>, Traffic>, now: Instant) {
        self.missed(now);
        if let Some(last) = self.good.replace(now) {
            if self.reads.len() == READS {
                self.reads.pop_front();
            }
            self.reads.push_back(Read {
                secs: now.saturating_duration_since(last).as_secs_f32(),
                moved,
                closed: Traffic::default(),
            });
        }
    }

    /// A try at `now` that failed: no bar, and no gap either.
    pub(super) fn missed(&mut self, now: Instant) {
        let tried = self.tried.replace(now);
        if tried.is_some_and(|at| now.saturating_duration_since(at) > GAP) {
            self.reads.clear();
            self.good = None;
        }
    }

    /// The owners `keep` doesn't keep have closed: their parts of the bars stay, under `closed`.
    pub(super) fn close(&mut self, keep: impl Fn(&Owner<T>) -> bool) {
        for read in &mut self.reads {
            for (_, moved) in read.moved.extract_if(|owner, _| !keep(owner)) {
                read.closed = read.closed.plus(moved);
            }
        }
    }
}

/// A rate in words: `2.1 MB/s`, `340 KB/s`, and `nothing now` under 1 KB a second.
pub fn rate_text(bytes_per_sec: f64) -> String {
    match bytes_per_sec < 1024.0 {
        true => "nothing now".into(),
        false => format!("{}/s", bytes_text(bytes_per_sec as u64)),
    }
}

#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
