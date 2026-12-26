//! The status marks as the window keeps them (Arch 3d): their shared clock, the views drawn, the pops' numbers, and which
//! finishes you haven't seen. Must not: decide what moves (`fuxx_ui::marks`) or draw a mark (`mark_view`).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use fuxx_workspace::model::TabId;
use gpui::Entity;

use crate::mark_view::{MarkClock, MarkView};

pub(crate) struct Marks {
    /// Advanced by the ticker, which notifies only it (M11p: `mark_view`).
    pub(crate) clock: Entity<MarkClock>,
    /// The marks drawn as their own views, by (place, session id; a closed group's header: its key's hash). Pruned in
    /// `sync`.
    pub(crate) views: RefCell<HashMap<(&'static str, u64), Entity<MarkView>>>,
    /// Whether the 100 ms ticker is running (only while a mark on screen moves).
    pub(crate) ticking: bool,
    /// The last Done pop's number.
    pops: u64,
    /// Tabs that finished while you weren't looking (the 2026-11-24 chores): their bar draws the "done, not seen" dot
    /// until they are opened.
    unseen: HashSet<TabId>,
}

impl Marks {
    pub(crate) fn new(clock: Entity<MarkClock>) -> Self {
        Self {
            clock,
            views: RefCell::default(),
            ticking: false,
            pops: 0,
            unseen: HashSet::new(),
        }
    }

    pub(crate) fn next_pop(&mut self) -> u64 {
        self.pops += 1;
        self.pops
    }

    pub(crate) fn unseen(&self, tab: TabId) -> bool {
        self.unseen.contains(&tab)
    }

    pub(crate) fn set_unseen(&mut self, tab: TabId, unseen: bool) {
        if unseen {
            self.unseen.insert(tab);
        } else {
            self.unseen.remove(&tab);
        }
    }
}
