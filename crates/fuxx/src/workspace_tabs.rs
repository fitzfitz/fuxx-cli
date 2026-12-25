//! The workspace's side of the tab registry (Arch 3b): every registry tab gets its view at the first frame that has
//! the window (`make_missing_views`), the chrome asks each tab's kind what it shows (`item_facts`), and a registry tab
//! closes, renames and says it is at work as its kind does (`close_kind_tab`, `rename_item_tab`, `item_busy`), else
//! closes plainly (`close_item_tab`). Must not: name a tab kind; each kind registers itself.

use std::rc::Rc;

use fuxx_workspace::tab::{Kind, TabHandle, TabHost, TabRegistry};
use gpui::{App, Context, Global, Window};

use crate::layout_model::{PaneId, TabId, TabKind};
use crate::tab_facts::TabFacts;
use crate::workspace::Workspace;

impl TabHost for Workspace {
    type Facts = TabFacts;
}

/// Every tab kind, registered once per app (the first workspace's start) and shared.
struct Kinds(Rc<TabRegistry<Workspace>>);

impl Global for Kinds {}

impl Default for Kinds {
    fn default() -> Self {
        let mut registry = TabRegistry::default();
        crate::file_tab::tab_item::register(&mut registry);
        crate::browser_tab_item::register(&mut registry);
        crate::agent_tab::tab_item::register(&mut registry);
        Self(Rc::new(registry))
    }
}

/// The tab kinds, for a workspace to hold.
pub(crate) fn registry(cx: &mut App) -> Rc<TabRegistry<Workspace>> {
    cx.default_global::<Kinds>().0.clone()
}

impl Workspace {
    /// Every registry tab of the model has its view (a restored one, one dragged in, one just opened), made by its
    /// kind; views closed since are settled. A new view for the focused tab takes the keyboard. Render-safe.
    pub(crate) fn make_missing_views(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let missing: Vec<(TabId, Box<dyn fuxx_workspace::tab::TabData>)> = self
            .model
            .workspaces()
            .iter()
            .flat_map(|w| &w.panes)
            .flat_map(|p| &p.tabs)
            .filter(|t| !self.tab_views.contains(t.id))
            .filter_map(|t| match &t.kind {
                TabKind::Item(data) => Some((t.id, data.clone())),
                _ => None,
            })
            .collect();
        let focused = self.model.focused_tab();
        let mut focus_it = false;
        for (tab, data) in missing {
            let Some(make) = self.tab_kinds.kind(data.kind()).map(|k| k.make_view) else {
                continue;
            };
            let view = make(self, tab, data.as_ref(), window, cx);
            self.tab_views.insert(tab, view);
            focus_it |= Some(tab) == focused;
        }
        self.tab_views.settle(cx);
        if focus_it {
            self.focus_active(window, cx);
        }
    }

    /// Registry tab `tab`'s view, if it has one.
    pub(crate) fn item_view(&self, tab: TabId) -> Option<&dyn TabHandle> {
        self.tab_views.get(tab)
    }

    /// The registry tab pane `pane` shows, if it shows one with a view.
    pub(crate) fn pane_item_view(&self, pane: PaneId) -> Option<&dyn TabHandle> {
        self.item_view(self.model.pane(pane)?.active)
    }

    /// The registry tab the focused pane shows, if it shows one with a view.
    pub(crate) fn focused_item_view(&self) -> Option<&dyn TabHandle> {
        self.item_view(self.model.focused_tab()?)
    }

    /// What the chrome shows for registry tab `tab`, as its kind answers now.
    pub(crate) fn item_facts(&self, tab: TabId) -> Option<TabFacts> {
        let TabKind::Item(data) = &self.model.tab(tab)?.kind else {
            return None;
        };
        self.tab_kinds.facts(self, tab, data.as_ref())
    }

    /// Registry tab `tab`'s kind, as registered (none: a terminal, or a tab gone).
    fn kind_of(&self, tab: TabId) -> Option<&Kind<Workspace>> {
        let TabKind::Item(data) = &self.model.tab(tab)?.kind else {
            return None;
        };
        self.tab_kinds.kind(data.kind())
    }

    /// Close registry tab `tab` as its kind closes its tabs (`ask`: it may ask first), else plainly (`close_item_tab`).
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

    /// Whether closing registry tab `tab` may end work (its kind can be at work): Close Tab asks first then.
    pub(crate) fn item_asks_to_close(&self, tab: TabId) -> bool {
        self.kind_of(tab).is_some_and(|k| k.busy.is_some())
    }

    /// Whether registry tab `tab` is at work now, so closing it would end that.
    pub(crate) fn item_busy(&self, tab: TabId, cx: &App) -> bool {
        self.kind_of(tab)
            .and_then(|k| k.busy)
            .is_some_and(|busy| busy(self, tab, cx))
    }

    /// Whether registry tab `tab` has a name to change.
    pub(crate) fn item_renames(&self, tab: TabId) -> bool {
        self.kind_of(tab).is_some_and(|k| k.rename.is_some())
    }

    /// Start renaming registry tab `tab` as its kind does; false: it has no name to change.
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

    /// Close registry tab `tab` (its ×, ⌘W, its menu, a missing file's Close): its view goes (`sync`), and the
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
        self.sync();
        // What closing leaves is settled now (a browser's view is kept until the next frame's
        // `update_pages` takes its page out of the window).
        self.tab_views.settle(cx);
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
