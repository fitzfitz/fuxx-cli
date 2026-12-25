//! The tab views the shell holds, one per tab that has been drawn, and the closed ones a kind keeps alive until it
//! lets them go. Must not: decide which tabs exist (the layout does) or make a view (the registry's kinds do).

use std::collections::HashMap;

use fuxx_base::ids::TabId;

use super::{Close, TabHandle};

#[derive(Default)]
pub struct TabViews {
    views: HashMap<TabId, Box<dyn TabHandle>>,
    /// Closed views their kind keeps alive until it lets them go (`release_kept`).
    kept: Vec<Box<dyn TabHandle>>,
}

impl TabViews {
    pub fn insert(&mut self, tab: TabId, view: Box<dyn TabHandle>) {
        self.views.insert(tab, view);
    }

    /// Tab `tab` shows `view`, one its host already had (a seated kind); the one it showed goes, as `close`. False:
    /// it shows that very view already.
    pub fn seat(&mut self, tab: TabId, view: Box<dyn TabHandle>) -> bool {
        if self
            .get(tab)
            .is_some_and(|now| now.entity_id() == view.entity_id())
        {
            return false;
        }
        self.close(tab);
        self.insert(tab, view);
        true
    }

    /// Every view goes, as `close` (the layout is replaced: its tab ids may come again for other tabs).
    pub fn clear(&mut self) {
        self.sweep(|_| false);
    }

    pub fn get(&self, tab: TabId) -> Option<&dyn TabHandle> {
        self.views.get(&tab).map(AsRef::as_ref)
    }

    pub fn contains(&self, tab: TabId) -> bool {
        self.views.contains_key(&tab)
    }

    pub fn iter(&self) -> impl Iterator<Item = (TabId, &dyn TabHandle)> {
        self.views.iter().map(|(&tab, view)| (tab, view.as_ref()))
    }

    /// Tab `tab`'s view goes: dropped now, or kept alive if its kind says so (`TabItem::CLOSE`).
    pub fn close(&mut self, tab: TabId) {
        if let Some(view) = self.views.remove(&tab)
            && view.on_close() == Close::KeepAlive
        {
            self.kept.push(view);
        }
    }

    /// Every view whose tab `keep` no longer wants goes, as `close`.
    pub fn sweep(&mut self, keep: impl Fn(TabId) -> bool) {
        let gone: Vec<TabId> = self.views.keys().copied().filter(|&t| !keep(t)).collect();
        for tab in gone {
            self.close(tab);
        }
    }

    /// The kept-alive views of `kind`, handed back to it to let go.
    pub fn release_kept(&mut self, kind: &str) -> Vec<Box<dyn TabHandle>> {
        let (released, kept) = std::mem::take(&mut self.kept)
            .into_iter()
            .partition(|v| v.kind() == kind);
        self.kept = kept;
        released
    }
}
