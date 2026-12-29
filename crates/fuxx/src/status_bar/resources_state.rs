//! The resources' state (M11bb): the last sample and its breakdown, when the next read is due
//! (every `RESOURCES_REFRESH` while the window is seen), and the background service's shell
//! pids (asked once per session the app doesn't know). Pure: `Workspace` runs the reads
//! (`resources_watch`).

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use fuxx_term::resources::{
    Breakdown, Owner, OwnerCost, Program, Roots, Sample, breakdown, fuxx_programs, programs,
};

use super::keyboard::PopoverKeys;
use super::popover::{Entrance, Folds, Shades, Sort};
use super::resources_rows::Ranks;

/// The breakdown's tab key.
pub type TabKey = fuxx_workspace::model::TabId;

/// How often fuxx's processes are read while the window is seen.
pub const RESOURCES_REFRESH: Duration = Duration::from_secs(5);
/// Past this since the last read (the window was hidden), a read is only the base the next CPU
/// % is worked from: a long average isn't what's running now.
const STALE: Duration = Duration::from_secs(10);
/// The read after such a base: soon, so the numbers come back quickly.
const AFTER_BASE: Duration = Duration::from_secs(1);

#[derive(Debug, Default)]
pub struct Resources {
    shown: Option<Breakdown<TabKey>>,
    last: Option<Sample>,
    next: Option<Instant>,
    asking: bool,
    open: bool,
    service_pids: HashMap<u64, u32>,
    asked: HashSet<u64>,
    service: Option<u32>,
    /// Each owner's processes as programs, as of the last read with the popover open.
    pub(crate) programs: HashMap<Owner<TabKey>, Vec<Program>>,
    /// What is folded and opened, in both views.
    pub(crate) folds: Folds,
    /// CPU or memory (the Network view has its own).
    pub(crate) sort: Sort,
    /// Where the rows stood when last read (`resources_rows::tree`).
    pub(crate) ranks: Ranks,
    /// The workspaces' colours, in the ports popover too.
    pub(crate) shades: Shades,
    /// Since when the popover's view is on the screen.
    pub(crate) seen: Entrance,
    /// The keyboard while one of the bar's popovers is open.
    pub(crate) keys: PopoverKeys,
    /// The agent tabs Sleep is offered for (M11ba would let them sleep now), as of the last read.
    pub sleepy: HashSet<TabKey>,
    /// Where the gauge was drawn: a press there isn't "outside" the popover.
    pub gauge_at: std::rc::Rc<std::cell::Cell<Option<gpui::Bounds<gpui::Pixels>>>>,
    /// Nothing is read (the UI screenshots set what they show).
    pub frozen: bool,
    /// Whether the refresh runs (`Workspace::tick_resources`).
    pub ticking: bool,
    /// The Network view: which view shows, what each tab sent and received, hosts' names (M11bd).
    pub network: super::network_state::NetworkState,
}

impl Resources {
    /// The last breakdown (none before the first read).
    pub fn shown(&self) -> Option<&Breakdown<TabKey>> {
        self.shown.as_ref()
    }

    /// The last sample read.
    pub fn sample(&self) -> Option<&Sample> {
        self.last.as_ref()
    }

    pub fn open(&self) -> bool {
        self.open
    }

    /// The popover opens (its rows from the largest, nothing moving) or closes.
    pub fn set_open(&mut self, open: bool) {
        self.open = open;
        if open {
            self.ranks = Ranks::default();
            self.network.places = Default::default();
            self.folds.rest();
            self.group();
        }
    }

    /// Whether the reads run: the window seen and the status bar (which shows them) on
    /// (`agent_catalog::reads_wanted`), not frozen. The bar off closes the popover too, so it
    /// doesn't come back with the bar.
    pub fn wanted(&mut self, window_seen: bool, bar_shown: bool) -> bool {
        if !bar_shown && self.open {
            self.set_open(false);
        }
        crate::agent_catalog::reads_wanted(window_seen, bar_shown) && !self.frozen
    }

    /// Whether a read is due `now`: none running, not frozen, the wait over.
    pub fn due(&self, now: Instant) -> bool {
        !self.frozen && !self.asking && self.next.is_none_or(|next| now >= next)
    }

    /// The next read is due at once (a Stop that sent nothing: the list is read again).
    pub fn read_now(&mut self) {
        self.next = None;
    }

    /// A read starts.
    pub fn ask(&mut self) {
        self.asking = true;
    }

    /// A read answered `sample` (none: `ps` failed) at `now`, grouped under `roots`. The first, and one `STALE` after the last, is only kept as a
    /// base (what was shown stays), and the next read comes `AFTER_BASE` later.
    pub fn take(&mut self, sample: Option<Sample>, roots: &Roots<TabKey>, now: Instant) {
        self.asking = false;
        self.next = Some(now + RESOURCES_REFRESH);
        let Some(sample) = sample else {
            return;
        };
        let stale = |last: &Sample| sample.at.saturating_duration_since(last.at) > STALE;
        if self.last.as_ref().is_none_or(stale) {
            self.last = Some(sample);
            self.next = Some(now + AFTER_BASE);
            return;
        }
        self.shown = Some(breakdown(&sample, self.last.as_ref(), roots));
        self.last = Some(sample);
        self.service = roots.service;
        if self.open {
            self.group();
        }
    }

    /// What was read as programs, for the open popover's rows.
    fn group(&mut self) {
        let (Some(b), Some(sample)) = (&self.shown, &self.last) else {
            return;
        };
        let grouped = |o: &OwnerCost<TabKey>| match o.owner {
            Owner::Fuxx => fuxx_programs(&o.rows, &sample.procs, self.service),
            Owner::Tab(_) => programs(&o.rows, &sample.procs),
        };
        self.programs = b.owners.iter().map(|o| (o.owner, grouped(o))).collect();
    }

    /// Another sorting was chosen: its rows start from the largest.
    pub(crate) fn sort_by(&mut self, sort: Sort) {
        self.sort = sort;
        self.ranks = Ranks::default();
    }

    /// Of the service's sessions `ids`, those whose shell pid isn't known and wasn't asked for:
    /// they're asked for now (each once).
    pub fn relist(&mut self, ids: &[u64]) -> Vec<u64> {
        let unknown = unknown_sessions(&self.asked, ids, &self.service_pids);
        self.asked.extend(&unknown);
        unknown
    }

    /// Asking the service about `ids` failed: the next read asks again.
    pub fn relist_failed(&mut self, ids: &[u64]) {
        for id in ids {
            self.asked.remove(id);
        }
    }

    /// The service's answer: each session's shell pid.
    pub fn set_service_pids(&mut self, pids: impl IntoIterator<Item = (u64, u32)>) {
        self.service_pids.extend(pids);
    }

    /// Service session `id`'s shell pid, when known.
    pub fn service_pid(&self, id: u64) -> Option<u32> {
        self.service_pids.get(&id).copied()
    }

    /// How long the refresh sleeps from `now`: until the next read is due, at most
    /// `RESOURCES_REFRESH`; a second while anything runs or the popover is open.
    pub fn sleep(&self, now: Instant) -> Duration {
        if self.asking || self.open {
            return Duration::from_secs(1);
        }
        let wait = self
            .next
            .map_or(Duration::ZERO, |next| next.saturating_duration_since(now));
        wait.clamp(Duration::from_millis(250), RESOURCES_REFRESH)
    }

    /// Show `b` and its `programs` (the screenshots; nothing is read there).
    #[cfg(feature = "ui-shots")]
    pub fn set_for_shots(
        &mut self,
        b: Breakdown<TabKey>,
        programs: HashMap<Owner<TabKey>, Vec<Program>>,
    ) {
        self.shown = Some(b);
        self.programs = programs;
    }
}

/// Of `ids`, those with no pid in `pids` and not in `asked`.
pub fn unknown_sessions(asked: &HashSet<u64>, ids: &[u64], pids: &HashMap<u64, u32>) -> Vec<u64> {
    ids.iter()
        .copied()
        .filter(|id| !pids.contains_key(id) && !asked.contains(id))
        .collect()
}

#[cfg(test)]
#[path = "resources_state_tests.rs"]
mod tests;
