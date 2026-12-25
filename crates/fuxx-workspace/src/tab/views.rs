//! The tab views the shell holds, one per tab that has been drawn, and the closed ones a kind keeps alive until it
//! lets them go. Must not: decide which tabs exist (the layout does) or make a view (the registry's kinds do).

use std::collections::HashMap;

use fuxx_base::ids::TabId;
use gpui::App;

use super::{Close, TabHandle};

#[derive(Default)]
pub struct TabViews {
    views: HashMap<TabId, Box<dyn TabHandle>>,
    /// Closed (by `close` or `sweep`, which run without the app) and not yet asked what closing leaves (`settle`).
    closing: Vec<Box<dyn TabHandle>>,
    kept: Vec<Box<dyn TabHandle>>,
}

impl TabViews {
    pub fn insert(&mut self, tab: TabId, view: Box<dyn TabHandle>) {
        self.views.insert(tab, view);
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

    /// Tab `tab`'s view goes (its kind is asked what that leaves at the next `settle`).
    pub fn close(&mut self, tab: TabId) {
        self.closing.extend(self.views.remove(&tab));
    }

    /// Every view whose tab `keep` no longer wants goes, as `close`.
    pub fn sweep(&mut self, keep: impl Fn(TabId) -> bool) {
        let gone: Vec<TabId> = self.views.keys().copied().filter(|&t| !keep(t)).collect();
        for tab in gone {
            self.close(tab);
        }
    }

    /// Asks each closed view's kind what closing it leaves: dropped, or kept alive until released (`release_kept`).
    pub fn settle(&mut self, cx: &mut App) {
        for view in std::mem::take(&mut self.closing) {
            if view.close(cx) == Close::KeepAlive {
                self.kept.push(view);
            }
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
