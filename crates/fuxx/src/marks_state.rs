//! The status marks as the window keeps them (Arch 3d): their shared clock, the views drawn, the pops' numbers, and which
//! finishes you haven't seen. Must not: decide what moves (`fuxx_ui::marks`) or draw a mark (`mark_view`).

use std::cell::{Ref, RefCell};
use std::collections::{HashMap, HashSet};

use fuxx_workspace::model::TabId;
use gpui::Entity;

use fuxx_ui::marks::mark_view::{MarkClock, MarkView};

/// By (place, session id; a closed group's header: its key's hash).
pub(crate) type MarkViews = HashMap<(&'static str, u64), Entity<MarkView>>;

pub(crate) struct Marks {
    /// Advanced by the ticker, which notifies only it (M11p: `mark_view`).
    clock: Entity<MarkClock>,
    /// The marks drawn as their own views. Pruned in `sync`.
    views: RefCell<MarkViews>,
    /// Whether the 100 ms ticker is running (only while a mark on screen moves).
    ticking: bool,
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

    pub(crate) fn clock(&self) -> &Entity<MarkClock> {
        &self.clock
    }

    pub(crate) fn views(&self) -> Ref<'_, MarkViews> {
        self.views.borrow()
    }

    /// Made while drawing, so from a shared borrow.
    pub(crate) fn keep_view(&self, key: (&'static str, u64), view: Entity<MarkView>) {
        self.views.borrow_mut().insert(key, view);
    }

    pub(crate) fn retain_views(&mut self, keep: impl Fn(&'static str, u64) -> bool) {
        let views = self.views.get_mut();
        views.retain(|(place, key), _| keep(place, *key));
    }

    pub(crate) fn ticking(&self) -> bool {
        self.ticking
    }

    /// Whether the ticker runs on, as told.
    pub(crate) fn set_ticking(&mut self, on: bool) -> bool {
        self.ticking = on;
        on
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
