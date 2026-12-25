//! The resources' state (M11bb): the last sample and its breakdown, when the next read is due
//! (every `RESOURCES_REFRESH` while the window is seen), the popover's Energy column (`top`,
//! only while it's open, every `RESOURCES_REFRESH`; `ENERGY_RETRY` after a failure), and the background service's shell
//! pids (asked once per session the app doesn't know). Pure: `Workspace` runs the reads
//! (`resources_watch`).

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use fuxx_term::resources::{Breakdown, Roots, Sample, breakdown};

use super::resources_rows::OpenKey;

/// The breakdown's tab key.
pub type TabKey = fuxx_workspace::model::TabId;

/// How often fuxx's processes are read while the window is seen.
pub const RESOURCES_REFRESH: Duration = Duration::from_secs(5);
/// The wait after a failed (or slow) `top`.
pub const ENERGY_RETRY: Duration = Duration::from_secs(30);
/// Past this since the last read (the window was hidden), a read is only the base the next CPU
/// % is worked from: a long average isn't what's running now.
const STALE: Duration = Duration::from_secs(10);
/// The read after such a base: soon, so the numbers come back quickly.
const AFTER_BASE: Duration = Duration::from_secs(1);
/// A row moves above the one before it only once it's this much bigger (no jumping on noise).
const STEADY: f64 = 1.1;

/// The Energy column.
#[derive(Clone, Debug, PartialEq)]
pub enum EnergyShown {
    /// Not read yet since the popover opened.
    Pending,
    Failed,
    /// Energy Impact by pid.
    Ready(HashMap<u32, f32>),
}

#[derive(Debug)]
pub struct Resources {
    shown: Option<Breakdown<TabKey>>,
    last: Option<Sample>,
    next: Option<Instant>,
    asking: bool,
    open: bool,
    energy: EnergyShown,
    energy_next: Option<Instant>,
    energy_asking: bool,
    service_pids: HashMap<u64, u32>,
    asked: HashSet<u64>,
    /// The popover's rows you opened or closed (`resources_rows::pop_rows`).
    pub toggled: HashSet<OpenKey>,
    /// The popover's workspaces in the order last shown (`resources_rows::workspace_order`).
    pub ws_order: Vec<fuxx_workspace::model::WorkspaceId>,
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

impl Default for Resources {
    fn default() -> Self {
        Resources {
            shown: None,
            last: None,
            next: None,
            asking: false,
            open: false,
            energy: EnergyShown::Pending,
            energy_next: None,
            energy_asking: false,
            service_pids: HashMap::new(),
            asked: HashSet::new(),
            toggled: HashSet::new(),
            sleepy: HashSet::new(),
            ws_order: Vec::new(),
            gauge_at: Default::default(),
            frozen: false,
            ticking: false,
            network: Default::default(),
        }
    }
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

    pub fn energy(&self) -> &EnergyShown {
        &self.energy
    }

    pub fn open(&self) -> bool {
        self.open
    }

    /// The popover opens or closes; closing forgets the energy read (it's read afresh next time).
    pub fn set_open(&mut self, open: bool) {
        self.open = open;
        if !open {
            self.energy = EnergyShown::Pending;
            self.energy_next = None;
        }
    }

    /// Whether the reads run: the window seen and the status bar (which shows them) on
    /// (`agent_catalog::reads_wanted`), not frozen. The bar off closes the popover too, so its
    /// `top` stops and it doesn't come back with the bar.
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

    /// A read answered `sample` (none: `ps` failed) at `now`, grouped under `roots`; the order
    /// shown moves only past `STEADY`. One `STALE` after the last is only kept as a base (what
    /// was shown stays), and the next read comes `AFTER_BASE` later.
    pub fn take(&mut self, sample: Option<Sample>, roots: &Roots<TabKey>, now: Instant) {
        self.asking = false;
        self.next = Some(now + RESOURCES_REFRESH);
        let Some(sample) = sample else {
            return;
        };
        let stale = |last: &Sample| sample.at.saturating_duration_since(last.at) > STALE;
        if self.last.as_ref().is_some_and(stale) {
            self.last = Some(sample);
            self.next = Some(now + AFTER_BASE);
            return;
        }
        let mut b = breakdown(&sample, self.last.as_ref(), roots);
        if let Some(prev) = &self.shown {
            let owners: Vec<_> = prev.owners.iter().map(|o| o.owner).collect();
            steady(&owners, &mut b.owners, |o| o.owner, |o| o.cost.footprint);
            for o in &mut b.owners {
                if let Some(was) = prev.owners.iter().find(|p| p.owner == o.owner) {
                    let pids: Vec<u32> = was.rows.iter().map(|r| r.pid).collect();
                    steady(&pids, &mut o.rows, |r| r.pid, |r| r.footprint);
                }
            }
        }
        self.shown = Some(b);
        self.last = Some(sample);
    }

    /// Whether `top` is due `now`: the popover open, none running, not frozen, the wait over.
    pub fn energy_due(&self, now: Instant) -> bool {
        self.open
            && !self.frozen
            && !self.energy_asking
            && self.energy_next.is_none_or(|next| now >= next)
    }

    /// A `top` starts.
    pub fn ask_energy(&mut self) {
        self.energy_asking = true;
    }

    /// `top` answered `found` (none: it failed) at `now`. Closed meanwhile: dropped. Read: the
    /// next after `RESOURCES_REFRESH` (each run costs ~0.9 s of system CPU); failed: after
    /// `ENERGY_RETRY`.
    pub fn take_energy(&mut self, found: Option<HashMap<u32, f32>>, now: Instant) {
        self.energy_asking = false;
        if !self.open {
            return;
        }
        self.energy_next = Some(match found.is_some() {
            true => now + RESOURCES_REFRESH,
            false => now + ENERGY_RETRY,
        });
        self.energy = found.map_or(EnergyShown::Failed, EnergyShown::Ready);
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

    /// Show `b` with `energy` (the screenshots; nothing is read there).
    #[cfg(feature = "ui-shots")]
    pub fn set_for_shots(&mut self, b: Breakdown<TabKey>, energy: EnergyShown) {
        self.shown = Some(b);
        self.energy = energy;
    }
}

/// Of `ids`, those with no pid in `pids` and not in `asked`.
pub fn unknown_sessions(asked: &HashSet<u64>, ids: &[u64], pids: &HashMap<u64, u32>) -> Vec<u64> {
    ids.iter()
        .copied()
        .filter(|id| !pids.contains_key(id) && !asked.contains(id))
        .collect()
}

/// `items` (largest first) put back in `prev`'s order where sizes are close: known keys in
/// their old order, new ones after (largest first), then an item moves above the one before
/// it only while it's `STEADY` times bigger.
pub fn steady<T, K: PartialEq>(
    prev: &[K],
    items: &mut [T],
    key: impl Fn(&T) -> K,
    size: impl Fn(&T) -> u64,
) {
    let place = |t: &T| prev.iter().position(|k| *k == key(t)).unwrap_or(usize::MAX);
    // Stable: new items keep their largest-first order among themselves.
    items.sort_by_key(|t| place(t));
    for i in 1..items.len() {
        let mut j = i;
        while j > 0 && size(&items[j]) as f64 > size(&items[j - 1]) as f64 * STEADY {
            items.swap(j, j - 1);
            j -= 1;
        }
    }
}

#[cfg(test)]
#[path = "resources_state_tests.rs"]
mod tests;
