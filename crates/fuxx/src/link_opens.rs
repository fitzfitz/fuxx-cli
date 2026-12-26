//! Where links open next (Arch 3d): each workspace's pane the last one went to, and the tab pill flashing. Must not: open
//! a link or pick its place (`link_route`).

use std::collections::HashMap;
use std::time::{Duration, Instant};

use fuxx_workspace::model::{PaneId, TabId, WorkspaceId};

use crate::link_route::FLASH_MS;

#[derive(Default)]
pub(crate) struct LinkOpens {
    /// The next link goes to the same pane (batch 3, chore 6).
    panes: HashMap<WorkspaceId, PaneId>,
    /// The pill that flashed last, its animation's number and when it began.
    flash: Option<(TabId, u64, Instant)>,
    flashes: u64,
}

impl LinkOpens {
    /// The last link's pane in `ws` (it may have closed since).
    pub(crate) fn pane_in(&self, ws: WorkspaceId) -> Option<PaneId> {
        self.panes.get(&ws).copied()
    }

    pub(crate) fn opened(&mut self, ws: WorkspaceId, pane: PaneId) {
        self.panes.insert(ws, pane);
    }

    /// `tab`'s pill flashes from `now`; a flash under way gives way to it.
    pub(crate) fn flash(&mut self, tab: TabId, now: Instant) {
        self.flashes += 1;
        self.flash = Some((tab, self.flashes, now));
    }

    /// The tab whose pill flashes at `now`, and its animation's number.
    pub(crate) fn flashing(&self, now: Instant) -> Option<(TabId, u64)> {
        let (tab, seq, at) = self.flash?;
        let on = now.saturating_duration_since(at) < Duration::from_millis(FLASH_MS);
        on.then_some((tab, seq))
    }

    /// The tab that flashed last, over or not.
    #[cfg(feature = "ui-shots")]
    pub(crate) fn flashed(&self) -> Option<TabId> {
        self.flash.map(|(tab, ..)| tab)
    }
}

#[cfg(test)]
#[path = "link_opens_tests.rs"]
mod tests;
