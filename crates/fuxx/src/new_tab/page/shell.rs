//! The New Tab page in the workspace: ⌘T opens it (one per pane), its picks and Escape, and what it is told while it is
//! open. Must not: draw it (the view does), or make its workspace (`own_workspace.rs`).

use std::collections::HashSet;
use std::path::PathBuf;

use fuxx_text::row_map::FileMode;
use fuxx_workspace::model::{PaneId, TabId};
use fuxx_workspace::tab::downcast;
use gpui::{App, Context, Entity, Window, prelude::*};

use super::tab_item::{NewTabData, Origin};
use super::{NewTabPage, NewTabPageEvent, place};
use crate::new_tab::agents::preset_commands;
use crate::new_tab::model::AgentRow;
use crate::workspace::Workspace;

impl Workspace {
    /// ⌘T in `pane`: its New Tab page, with what the shown tab is already chosen. On the page itself it is Enter.
    pub(crate) fn open_new_tab_page(
        &mut self,
        pane: PaneId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let origin = self.origin_of(pane);
        self.show_new_tab_page(pane, origin, window, cx);
    }

    /// `pane`'s New Tab page, starting from `origin`. Shown already and starting there: the same key again, so Enter.
    pub(crate) fn show_new_tab_page(
        &mut self,
        pane: PaneId,
        origin: Origin,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shown = self.model.pane(pane).map(|p| p.active);
        if let Some(page) = place::page_in(&self.model, pane) {
            let from = self.model.data_of::<NewTabData>(page).map(|d| &d.origin);
            if Some(page) == shown && from == Some(&origin) {
                self.confirm_new_tab_page(page, cx);
                return;
            }
            place::retarget(&mut self.model, page, origin.clone());
            if let Some(view) = self.new_tab_page(page).cloned() {
                let last = self.last_rows(&origin, cx);
                view.update(cx, |view, cx| view.retarget(origin, last, cx));
            }
            self.select_tab(page, window, cx);
            return;
        }
        if self
            .model
            .add_tab(pane, NewTabData::new(origin).boxed())
            .is_none()
        {
            return;
        }
        self.sync();
        self.make_missing_views(window, cx);
        self.activate(window, cx);
        cx.notify();
    }

    /// Enter on New Tab page `page`.
    pub(super) fn confirm_new_tab_page(&mut self, page: TabId, cx: &mut Context<Self>) {
        if let Some(view) = self.new_tab_page(page).cloned() {
            view.update(cx, |view, cx| view.confirm(cx));
        }
    }

    /// New Tab page `tab`'s view, starting from `origin`.
    pub(crate) fn make_new_tab_page(
        &mut self,
        tab: TabId,
        origin: &Origin,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<NewTabPage> {
        let (agents, commands) = (self.agents_for(origin, cx), preset_commands(cx));
        let view = cx.new(|cx| NewTabPage::new(origin.clone(), agents, commands, window, cx));
        let (tabs, last) = (self.tab_entries(), self.last_rows(origin, cx));
        view.update(cx, |view, cx| view.set_known(tabs, last, cx));
        cx.subscribe_in(&view, window, move |this, _, event, window, cx| {
            this.on_new_tab_page_event(tab, event, window, cx)
        })
        .detach();
        if origin.local {
            self.look_for_agents(cx);
        }
        self.load_history(cx);
        view
    }

    /// Agents run only on this Mac: none in a workspace on another host.
    fn agents_for(&self, origin: &Origin, cx: &App) -> Vec<AgentRow> {
        match origin.local {
            true => self.agent_rows(cx),
            false => Vec::new(),
        }
    }

    fn on_new_tab_page_event(
        &mut self,
        page: TabId,
        event: &NewTabPageEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            NewTabPageEvent::Pick(choice) => {
                if let Some((_, pane)) = self.model.locate(page) {
                    self.run_new_tab_choice(pane, choice.clone(), Some(page), window, cx);
                }
            }
            NewTabPageEvent::Back => {
                if place::back(&mut self.model, page) {
                    self.sync();
                    self.save();
                    self.activate(window, cx);
                    cx.notify();
                }
            }
            NewTabPageEvent::Looked => self.tell_new_tab_page(page, cx),
        }
    }

    /// Every open New Tab page is told (Settings changed, the browser's history was read).
    pub(crate) fn tell_new_tab_pages(&mut self, cx: &mut Context<Self>) {
        let tabs: Vec<TabId> = self.model.tabs().map(|t| t.id).collect();
        for tab in tabs {
            self.tell_new_tab_page(tab, cx);
        }
    }

    /// New Tab page `page` is told the agents, what is open, and what you did last, now.
    pub(crate) fn tell_new_tab_page(&mut self, page: TabId, cx: &mut Context<Self>) {
        let origin = self.model.data_of::<NewTabData>(page);
        let origin = origin.map(|data| data.origin.clone());
        if let (Some(origin), Some(view)) = (origin, self.new_tab_page(page).cloned()) {
            let (agents, commands) = (self.agents_for(&origin, cx), preset_commands(cx));
            let (tabs, last) = (self.tab_entries(), self.last_rows(&origin, cx));
            view.update(cx, |view, cx| {
                view.set_agents(agents, commands);
                view.set_known(tabs, last, cx);
            });
            if origin.local {
                self.look_for_agents(cx);
            }
        }
    }

    /// What was picked on `page` opened as tab `opened`: it takes the page's place (`fresh`), or it was open before and
    /// only the page goes. None: it didn't open, and the page takes picks again.
    pub(crate) fn take_page_place(
        &mut self,
        page: TabId,
        opened: Option<TabId>,
        fresh: bool,
        cx: &mut Context<Self>,
    ) {
        match opened {
            None => place::give_back(&mut self.model, page),
            Some(opened) => {
                if place::take(&mut self.model, page, opened, fresh) {
                    self.sync();
                    self.save();
                }
            }
        }
        cx.notify();
    }

    /// Open file `path` (⌘K's pick): in the place of the New Tab page the focused pane shows, if it shows one.
    pub(crate) fn open_picked_file(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let page = self.model.focused_tab();
        let page = page.filter(|&t| self.model.data_of::<NewTabData>(t).is_some());
        let before: HashSet<TabId> = self.model.tabs().map(|t| t.id).collect();
        self.open_file_tab(path, FileMode::Plain, window, cx);
        let opened = self.model.focused_tab().filter(|&t| Some(t) != page);
        if let (Some(page), Some(opened)) = (page, opened) {
            self.take_page_place(page, Some(opened), !before.contains(&opened), cx);
        }
    }

    /// New Tab page `tab`'s view, if it has one.
    pub(crate) fn new_tab_page(&self, tab: TabId) -> Option<&Entity<NewTabPage>> {
        downcast::<NewTabPage>(self.item_view(tab)?)
    }

    /// Every open New Tab page's view.
    pub(crate) fn new_tab_pages(&self) -> Vec<Entity<NewTabPage>> {
        let tabs = self.model.tabs();
        tabs.filter_map(|t| self.new_tab_page(t.id).cloned())
            .collect()
    }
}
