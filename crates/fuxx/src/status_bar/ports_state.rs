//! The ports' state (M11bc): the rows as last read (they come with M11bb's resources read), the
//! popover's open state, and each Stop's progress: `Stopping…` until the port goes, `Force Stop`
//! offered `FORCE_AFTER` later if it hasn't. Pure: `Workspace` reads and signals
//! (`resources_watch`, `ports_popover`).

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{Bounds, Pixels};

use super::popover::Folds;
use super::ports_rows::{PortRow, StopOffer};

/// How long after Stop a port still listening offers Force Stop.
pub const FORCE_AFTER: Duration = Duration::from_secs(5);

/// The button a row shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowAction {
    Stop,
    Stopping,
    ForceStop,
    /// No Stop for this row (a root, an agent's helper).
    None,
}

/// A Stop sent: to which process (pid and start), when, and whether Force Stop followed.
#[derive(Clone, Copy, Debug)]
struct Stopping {
    pid: u32,
    started: u64,
    since: Instant,
    forced: bool,
}

#[derive(Default)]
pub struct Ports {
    /// None until the first read.
    rows: Option<Vec<PortRow>>,
    pub(crate) folds: Folds,
    open: bool,
    stopping: HashMap<u16, Stopping>,
    /// Where the chip was drawn: a press there isn't "outside" the popover.
    pub chip_at: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl Ports {
    pub(crate) fn rows(&self) -> Option<&[PortRow]> {
        self.rows.as_deref()
    }

    /// How many are listening.
    pub(crate) fn count(&self) -> Option<usize> {
        self.rows.as_ref().map(Vec::len)
    }

    /// A read: its rows, or none when it failed (the last ones stay).
    pub(crate) fn read(&mut self, rows: Option<Vec<PortRow>>) {
        if let Some(rows) = rows {
            self.take(rows);
        }
    }

    pub fn open(&self) -> bool {
        self.open
    }

    pub fn set_open(&mut self, open: bool) {
        self.open = open;
        self.folds.rest();
    }

    /// The status bar shown or not: off, the popover (drawn from it) closes.
    pub fn follow_bar(&mut self, bar_shown: bool) {
        if !bar_shown {
            self.open = false;
        }
    }

    /// A read's rows. A Stop whose port is gone, or held by another process now, is forgotten.
    pub(crate) fn take(&mut self, rows: Vec<PortRow>) {
        self.stopping.retain(|port, s| {
            (rows.iter()).any(|r| r.port == *port && r.pid == s.pid && r.started == s.started)
        });
        self.rows = Some(rows);
    }

    /// Stop was sent to `pid` (started `started`) on `port` at `now`.
    pub(crate) fn stopped(&mut self, port: u16, pid: u32, started: u64, now: Instant) {
        let s = Stopping {
            pid,
            started,
            since: now,
            forced: false,
        };
        self.stopping.insert(port, s);
    }

    /// Stop (or, `force`, Force Stop) clicked on `port`'s row for `pid` (started `started`):
    /// true when it's still the row shown with that button, and it's marked `Stopping…` at once
    /// (a second click sends nothing). False: nothing to send (a read since put another process
    /// on the port, or the button isn't that one).
    pub(crate) fn press(
        &mut self,
        port: u16,
        pid: u32,
        started: u64,
        force: bool,
        now: Instant,
    ) -> bool {
        let row = (self.rows.iter().flatten())
            .find(|r| r.port == port && r.pid == pid && r.started == started);
        let want = match force {
            true => RowAction::ForceStop,
            false => RowAction::Stop,
        };
        if row.is_none_or(|row| self.action(row, now) != want) {
            return false;
        }
        match force {
            true => self.forced(port),
            false => self.stopped(port, pid, started, now),
        }
        true
    }

    /// `press`'s signal didn't go (the process changed or `ps` failed): the button shows again.
    pub(crate) fn not_sent(&mut self, port: u16, force: bool) {
        match force {
            true => {
                if let Some(s) = self.stopping.get_mut(&port) {
                    s.forced = false;
                }
            }
            false => {
                self.stopping.remove(&port);
            }
        }
    }

    /// Force Stop was sent on `port`.
    pub(crate) fn forced(&mut self, port: u16) {
        if let Some(s) = self.stopping.get_mut(&port) {
            s.forced = true;
        }
    }

    /// The button `row` shows `now`.
    pub(crate) fn action(&self, row: &PortRow, now: Instant) -> RowAction {
        if row.stop != StopOffer::Yes {
            return RowAction::None;
        }
        let same = |s: &&Stopping| s.pid == row.pid && s.started == row.started;
        match self.stopping.get(&row.port).filter(same) {
            None => RowAction::Stop,
            Some(s) if !s.forced && now.duration_since(s.since) >= FORCE_AFTER => {
                RowAction::ForceStop
            }
            Some(_) => RowAction::Stopping,
        }
    }

    /// Show `rows`, with Stop sent at each `(port, when)` of `stopping` (the screenshots).
    #[cfg(feature = "ui-shots")]
    pub(crate) fn set_for_shots(&mut self, rows: Vec<PortRow>, stopping: Vec<(u16, Instant)>) {
        for (port, since) in stopping {
            if let Some(r) = rows.iter().find(|r| r.port == port) {
                self.stopped(port, r.pid, r.started, since);
            }
        }
        self.rows = Some(rows);
    }
}

#[cfg(test)]
#[path = "ports_state_tests.rs"]
mod tests;
