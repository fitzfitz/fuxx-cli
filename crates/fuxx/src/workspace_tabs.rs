//! The workspace's side of the tab registry (Arch 3b): every tab whose kind the registry makes gets its view at the first
//! frame that has the window (`make_missing_views`; a terminal's is seated, `workspace_seats`), the chrome asks each
//! tab's kind what it shows (`item_facts`), and a tab closes, renames, takes dropped paths and says it is at work as its
//! kind does (`close_kind_tab`, `rename_item_tab`, `drop_on_kind_tab`, `item_busy`), else closes plainly
//! (`close_item_tab`). Must not: name a tab kind; each kind registers itself.

use std::sync::OnceLock;

use fuxx_workspace::drag::PathDrop;
use fuxx_workspace::tab::{Kind, TabHandle, TabHost, TabRegistry};
use gpui::{App, Context, Window};

use crate::tab_facts::TabFacts;
use crate::workspace::Workspace;
use fuxx_workspace::model::{PaneId, TabId};

impl TabHost for Workspace {
    type Facts = TabFacts;
}

/// Every tab kind, registered once and shared by every workspace and the restore (one table: a kind the layout loads
/// is a kind the workspace can draw).
static KINDS: OnceLock<TabRegistry<Workspace>> = OnceLock::new();

/// The tab kinds.
pub(crate) fn kinds() -> &'static TabRegistry<Workspace> {
    KINDS.get_or_init(|| {
        let mut registry = TabRegistry::default();
        crate::terminal_tab_item::register(&mut registry);
        crate::file_tab::tab_item::register(&mut registry);
        crate::browser_tab_item::register(&mut registry);
        crate::agent_tab::tab_item::register(&mut registry);
        registry
    })
}

impl Workspace {
    /// Every tab the registry makes has its view (a restored one, one dragged in, one just opened), made by its
    /// kind. A new view for the focused tab takes the keyboard. Render-safe.
    pub(crate) fn make_missing_views(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let missing: Vec<(TabId, Box<dyn fuxx_workspace::tab::TabData>)> = self
            .model
            .tabs()
            .filter(|t| !self.tab_views.contains(t.id))
            .map(|t| (t.id, t.data.clone()))
            .collect();
        let focused = self.model.focused_tab();
        let mut focus_it = false;
        for (tab, data) in missing {
            let Some(make) = self.tab_kinds.kind(data.kind()).and_then(Kind::make_view) else {
                continue;
            };
            let view = make(self, tab, data.as_ref(), window, cx);
            self.tab_views.insert(tab, view);
            focus_it |= Some(tab) == focused;
        }
        if focus_it {
            self.focus_active(window, cx);
        }
    }

    /// Tab `tab`'s view, if it has one.
    pub(crate) fn item_view(&self, tab: TabId) -> Option<&dyn TabHandle> {
        self.tab_views.get(tab)
    }

    /// The view pane `pane` shows, if its tab has one.
    pub(crate) fn pane_item_view(&self, pane: PaneId) -> Option<&dyn TabHandle> {
        self.item_view(self.model.pane(pane)?.active)
    }

    /// The view the focused pane shows, if its tab has one.
    pub(crate) fn focused_item_view(&self) -> Option<&dyn TabHandle> {
        self.item_view(self.model.focused_tab()?)
    }

    /// What the chrome shows for tab `tab`, as its kind answers now.
    pub(crate) fn item_facts(&self, tab: TabId) -> Option<TabFacts> {
        let data = self.model.tab(tab)?.data.as_ref();
        self.tab_kinds.facts(self, tab, data)
    }

    /// Tab `tab`'s kind, as registered (none: a tab gone).
    fn kind_of(&self, tab: TabId) -> Option<&Kind<Workspace>> {
        self.tab_kinds.kind(self.model.tab(tab)?.data.kind())
    }

    /// Close tab `tab` as its kind closes its tabs (`ask`: it may ask first), else plainly (`close_item_tab`).
    pub(crate) fn close_kind_tab(
        &mut self,
        tab: TabId,
        ask: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.kind_of(tab).and_then(|k| k.close) {
            Some(close) => close(self, tab, ask, window, cx),
            None => self.close_item_tab(tab, window, cx),
        }
    }

    /// Whether closing tab `tab` may end work (its kind can be at work): Close Tab asks first then.
    pub(crate) fn item_asks_to_close(&self, tab: TabId) -> bool {
        self.kind_of(tab).is_some_and(|k| k.busy.is_some())
    }

    /// Whether tab `tab` is at work now, so closing it would end that.
    pub(crate) fn item_busy(&self, tab: TabId, cx: &App) -> bool {
        self.kind_of(tab)
            .and_then(|k| k.busy)
            .is_some_and(|busy| busy(self, tab, cx))
    }

    /// Whether tab `tab` has a name to change.
    pub(crate) fn item_renames(&self, tab: TabId) -> bool {
        self.kind_of(tab).is_some_and(|k| k.rename.is_some())
    }

    /// Start renaming tab `tab` as its kind does; false: it has no name to change.
    pub(crate) fn rename_item_tab(
        &mut self,
        tab: TabId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(rename) = self.kind_of(tab).and_then(|k| k.rename) else {
            return false;
        };
        rename(self, tab, window, cx);
        true
    }

    /// Paths dropped on tab `tab`'s pill: its kind takes them, if it does.
    pub(crate) fn drop_on_kind_tab(
        &mut self,
        tab: TabId,
        drop: PathDrop,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(take) = self.kind_of(tab).and_then(|k| k.takes_paths) {
            take(self, tab, drop, window, cx);
        }
    }

    /// Close tab `tab` (its ×, ⌘W, its menu, a missing file's Close): its view goes (`sync`), and the
    /// focused tab takes the keyboard as after any close; with nothing left, the window.
    pub(crate) fn close_item_tab(
        &mut self,
        tab: TabId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.model.close_tab(tab).is_none() {
            return;
        }
        if let Some(menu) = &self.pane_tab_menu
            && menu.tab == tab
        {
            self.pane_tab_menu = None;
        }
        // Its view goes now (a browser's is kept until the next frame's `update_pages` takes its page out of the
        // window).
        self.sync();
        self.save();
        if self.all_gone() {
            let conns = self.subscribers.clone();
            self.quit_after_flush(conns, None, window, cx);
            return;
        }
        self.activate(window, cx);
    }
}

#[cfg(test)]
#[path = "workspace_tabs_tests.rs"]
mod tests;
