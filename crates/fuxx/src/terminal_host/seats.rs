//! The terminals' views in their tabs (Arch 3c): a session has its view before its tab is there, so the workspace seats
//! it (`seat_terminals`, on every path that changes sessions or their views) and lets it go in the same step as its
//! session (`remove_session`): dropping a view's last handle is what ends a local shell. Must not: move the keyboard (a
//! session connected again by its timer must not take it from the box you type in).

use fuxx_workspace::tab::{TabData, TabHandle, TabViews};

use crate::workspace::{Session, Workspace};
use fuxx_terminal_ui::layout::{TerminalLayout, terminal_in};
use fuxx_workspace::model::{Model, TabId};

/// Every terminal tab of `model` holds the view `view_of` gives for its session (one it has none for keeps what it has).
fn seat(
    views: &mut TabViews,
    model: &Model,
    view_of: impl Fn(&dyn TabData) -> Option<Box<dyn TabHandle>>,
) {
    let seats: Vec<(TabId, Box<dyn TabHandle>)> = model
        .tabs()
        .filter_map(|t| Some((t.id, view_of(t.data.as_ref())?)))
        .collect();
    for (tab, view) in seats {
        views.seat(tab, view);
    }
}

impl Workspace {
    /// Every terminal tab shows its session's view, replaced where that changed.
    pub(crate) fn seat_terminals(&mut self) {
        let sessions = self.sessions.items();
        seat(&mut self.tab_views, &self.model, |data| {
            let id = terminal_in(data)?;
            let session = sessions.iter().find(|s| s.id == id)?;
            Some(Box::new(session.view.clone()))
        });
    }

    /// Session `index` goes: its tab (the pane's next tab shows, or the pane's neighbour takes its space, and the focus
    /// if it had it, or the workspace goes and the next one gets the focus), that tab's view and the session, in one
    /// step. The caller drops what comes back: its view's last handle, so a local shell ends and a background service's
    /// session is detached.
    pub(crate) fn remove_session(&mut self, index: usize) -> Option<Session> {
        let id = self.sessions.items().get(index)?.id;
        if let Some(tab) = self.model.terminal_tab(id) {
            self.model.close_tab(tab);
            self.tab_views.close(tab);
        }
        self.sessions.remove(index)
    }
}
