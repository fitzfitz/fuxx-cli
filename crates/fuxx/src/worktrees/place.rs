//! Who is in each worktree: by the tab's own folder (the deepest worktree that holds it), by an agent's lock on a
//! worktree, whose process is found under the tab's, by where an agent's own steps worked (`steps`), and by where a
//! program the tab started runs.
//!
//! Must not: read a lock's words itself (`Provider::worktree_lock`), read a tab (`seats`), or draw.

use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use fuxx_agent::providers::{self, WorktreeLock};
use fuxx_git::worktrees::{Listed, Lock};
use fuxx_term::procs::{Proc, descendants};
use fuxx_term::status::{Status, urgency};

use super::seats::Seat;
use super::steps::Place;

/// Who is in a worktree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Held {
    Free,
    /// These seats, the most urgent first.
    Fuxx(Vec<usize>),
    /// A process that runs and is no tab's.
    Outside,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Placement {
    pub held: Held,
    /// Those of its seats that are there by their agent's steps alone: neither their folder, nor a lock, nor a program.
    pub stepped: Vec<usize>,
    pub lock: Lock,
}

impl Placement {
    pub(crate) fn free() -> Self {
        Self {
            held: Held::Free,
            stepped: Vec::new(),
            lock: Lock::None,
        }
    }

    /// Its seats that are still there, the one that speaks for it first: an agent before a terminal, the more urgent
    /// before the less. `live`: every seat as it is now; none: closed since.
    pub(crate) fn seats(&self, live: &[Option<Seat>]) -> Vec<usize> {
        let Held::Fuxx(seats) = &self.held else {
            return Vec::new();
        };
        let seat = |n: &usize| live.get(*n).and_then(Option::as_ref);
        let mut seats: Vec<usize> = seats.clone();
        seats.retain(|n| seat(n).is_some());
        seats.sort_by_key(|n| Reverse(seat(n).map(|s| (s.agent.is_some(), urgency(s.status)))));
        seats
    }

    /// Whether a tab is in a delete's way: one whose agent worked there and is done isn't. `status`: a seat's; none:
    /// closed since.
    pub(crate) fn busy(&self, status: impl Fn(usize) -> Option<Status>) -> bool {
        let Held::Fuxx(seats) = &self.held else {
            return false;
        };
        seats
            .iter()
            .any(|n| status(*n).is_some_and(|status| !self.stepped.contains(n) || at_work(status)))
    }
}

/// In the middle of something: it works, or waits for you.
fn at_work(status: Status) -> bool {
    matches!(status, Status::Working | Status::Waiting)
}

/// What the Mac says of processes and folders.
pub(crate) struct Mac<'a> {
    /// One `ps_table`: empty when `ps` failed.
    pub table: &'a [Proc],
    /// Asks the kernel.
    pub alive: &'a dyn Fn(u32) -> bool,
    /// Follows links on the disk.
    pub real: &'a dyn Fn(&Path) -> PathBuf,
    /// The folder a process is in.
    pub cwd: &'a dyn Fn(u32) -> Option<PathBuf>,
}

/// Who is in each of `listed`, and what its lock is worth. Off the UI thread.
pub(crate) fn place(listed: &[Listed], seats: &[Seat], mac: &Mac) -> Vec<Placement> {
    let locks: Vec<Option<WorktreeLock>> = listed
        .iter()
        .map(|l| read_lock(l.lock.as_deref()?))
        .collect();
    let tops: Vec<PathBuf> = listed.iter().map(|l| (mac.real)(&l.path)).collect();
    let map = Map {
        listed,
        tops: &tops,
        mac,
    };
    let mut inside: Vec<Vec<usize>> = vec![Vec::new(); listed.len()];
    let mut stepped = inside.clone();
    for (n, seat) in seats.iter().enumerate() {
        let (firm, by_steps) = map.of(seat, &locks);
        for &i in &firm {
            inside[i].push(n);
        }
        for &i in by_steps.difference(&firm) {
            inside[i].push(n);
            stepped[i].push(n);
        }
    }
    let each = listed
        .iter()
        .zip(locks)
        .zip(inside.into_iter().zip(stepped));
    each.map(|((l, lock), (mut inside, stepped))| {
        let lock = match (&l.lock, lock) {
            (None, _) => Lock::None,
            (Some(reason), None) => Lock::Unknown(reason.clone()),
            (Some(_), Some(by))
                if (mac.alive)(by.pid) || mac.table.iter().any(|p| p.pid == by.pid) =>
            {
                Lock::Live
            }
            (Some(_), Some(_)) => Lock::Gone,
        };
        inside.sort_by_key(|&n| Reverse(urgency(seats[n].status)));
        let held = match (inside.is_empty(), &lock) {
            (false, _) => Held::Fuxx(inside),
            (true, Lock::Live) => Held::Outside,
            (true, _) => Held::Free,
        };
        Placement {
            held,
            stepped,
            lock,
        }
    })
    .collect()
}

/// The worktrees by their folders, to find a seat's in.
struct Map<'a> {
    listed: &'a [Listed],
    /// Each of `listed`'s folder as the disk has it.
    tops: &'a [PathBuf],
    mac: &'a Mac<'a>,
}

impl Map<'_> {
    /// The worktrees `seat` is in by its folder, a lock or a program of its; and those its agent's steps worked in.
    fn of(
        &self,
        seat: &Seat,
        locks: &[Option<WorktreeLock>],
    ) -> (BTreeSet<usize>, BTreeSet<usize>) {
        let below = seat.pid.map(|pid| descendants(self.mac.table, pid));
        let below = below.unwrap_or_default();
        let mut firm = BTreeSet::new();
        let mut moved = false;
        for (i, lock) in locks.iter().enumerate() {
            let held = |l: &&WorktreeLock| seat.pid == Some(l.pid) || below.contains(&l.pid);
            if let Some(lock) = lock.as_ref().filter(held) {
                firm.insert(i);
                moved |= lock.moved;
            }
        }
        let by_steps = self.worked(seat);
        let own = seat.folder.as_deref().and_then(|f| self.at(f));
        // An agent whose steps are elsewhere has left the main folder; another worktree never, its process being there.
        let left = |own: usize| {
            moved || (self.listed[own].main && !by_steps.is_empty() && !by_steps.contains(&own))
        };
        firm.extend(own.filter(|&own| !left(own)));
        // The main folder is where an agent's helpers stand, whatever it does.
        let programs = below.iter().filter(|pid| Some(**pid) != seat.pid);
        let running = programs.filter_map(|&pid| self.at(&(self.mac.cwd)(pid)?));
        firm.extend(running.filter(|&i| !self.listed[i].main && Some(i) != own));
        (firm, by_steps)
    }

    /// The deepest worktree that holds `folder`.
    fn at(&self, folder: &Path) -> Option<usize> {
        let folder = (self.mac.real)(folder);
        let holding = self.tops.iter().enumerate();
        let holding = holding.filter(|(_, top)| folder.starts_with(top));
        let deepest = holding.max_by_key(|(_, top)| top.components().count());
        deepest.map(|(i, _)| i)
    }

    /// Where the latest turn that worked in the project did; while one runs, where the one before it did too.
    fn worked(&self, seat: &Seat) -> BTreeSet<usize> {
        let hit = |place: &Place| {
            let i = self.at(&place.path)?;
            (place.sure || !self.listed[i].main).then_some(i)
        };
        let turns = seat.turns.iter().map(|turn| turn.iter().filter_map(hit));
        let turns = turns
            .map(BTreeSet::from_iter)
            .filter(|hits| !hits.is_empty());
        turns
            .take(if at_work(seat.status) { 2 } else { 1 })
            .flatten()
            .collect()
    }
}

/// The first agent that knows `reason` for its own.
fn read_lock(reason: &str) -> Option<WorktreeLock> {
    providers::all()
        .iter()
        .find_map(|p| p.worktree_lock(reason))
}

#[cfg(test)]
#[path = "place_tests.rs"]
mod tests;
