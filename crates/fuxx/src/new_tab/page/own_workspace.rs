//! A workspace that starts on the New Tab page: ⌘N, a folder's or host's +, a folder or host picked. Must not: know what
//! the page looks like, or start a terminal.

use fuxx_workspace::model::{TabId, WorkspaceId, groups};
use gpui::{Context, Window};

use super::place;
use super::tab_item::{NewTabData, Origin, Whereabouts};
use crate::workspace::Workspace;

/// Where a terminal picked on a New Tab page is to land, as it was when it was picked: it opens later.
#[derive(Clone, Copy)]
pub(crate) struct PagePick {
    pub page: TabId,
    /// The page's workspace.
    workspace: Option<WorkspaceId>,
    /// The tab you came from.
    from: Option<TabId>,
}

impl Workspace {
    /// Where a new workspace starts from: the focused pane (`origin_of`), if there is one.
    pub(crate) fn origin_here(&self) -> Origin {
        match self.model.focused_pane() {
            Some(pane) => self.origin_of(pane),
            None => Origin::at(None, Whereabouts::default(), true),
        }
    }

    /// ⌘N: a workspace where you are, with the New Tab page in it. On that page itself it is Enter.
    pub(crate) fn new_workspace_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shown = self.model.focused_tab();
        if let Some(page) = shown.filter(|&tab| place::fills_workspace(&self.model, tab)) {
            self.confirm_new_tab_page(page, cx);
            return;
        }
        let origin = self.origin_here();
        self.open_workspace_page(origin, window, cx);
    }

    /// A workspace with the New Tab page in it, starting from `origin`: in its folder's (or host's) group from now on.
    /// Not while the saved sessions reopen: their layout takes this one's place.
    pub(crate) fn open_workspace_page(
        &mut self,
        origin: Origin,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.restoring {
            eprintln!("[fuxx] workspace: not opened, fuxx is reopening its sessions");
            return;
        }
        let host = origin.ssh.as_ref().map(|target| target.host.as_str());
        let key = groups::key(host, origin.project.as_deref());
        match (&origin.ssh, &origin.project) {
            (Some(target), _) => self.places.reached(target.clone()),
            (None, Some(project)) => self.note_recent_folder(project.clone(), cx),
            (None, None) => {}
        }
        let page = NewTabData::with_workspace(origin).boxed();
        if self.add_workspace(page, key).is_none() {
            return;
        }
        self.sync();
        // A worktree's folder goes under its project now, not at the next look.
        self.look_up_homes(cx);
        self.save();
        self.make_missing_views(window, cx);
        self.activate(window, cx);
        cx.notify();
    }

    /// Where what is picked on `page` now lands.
    pub(crate) fn page_picked(&self, page: TabId) -> PagePick {
        let data = self.model.data_of::<NewTabData>(page);
        PagePick {
            page,
            workspace: self.model.locate(page).map(|(ws, _)| ws),
            from: data.and_then(|data| data.origin.tab),
        }
    }

    /// The terminal picked on `to`'s page has opened (`session`): it takes the page's place; if it didn't open, the page
    /// stays. You closed the page's workspace meanwhile: the terminal ends too, and doesn't come up as one of its own.
    pub(crate) fn land_pick(
        &mut self,
        to: PagePick,
        session: Option<u64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let closed = (to.workspace).is_some_and(|ws| self.model.workspace(ws).is_none());
        let index = session.and_then(|id| self.index_of(id));
        if let (true, Some(index)) = (closed, index) {
            self.close_at(index, window, cx);
            if let Some(from) = to.from.filter(|&tab| self.model.locate(tab).is_some()) {
                self.select_tab(from, window, cx);
            }
            return;
        }
        let tab = session.and_then(|id| self.tab_of_terminal(id));
        self.take_page_place(to.page, tab, true, cx);
    }
}
