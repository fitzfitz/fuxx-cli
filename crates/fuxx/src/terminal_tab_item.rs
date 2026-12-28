//! The terminal tab on the tab registry (Arch 3c): how its view takes its place on screen, and what the chrome shows and
//! does for it (its name, its mark, its close and rename), from its session. Its host seats its view
//! (`workspace_seats`), since a session runs before its tab is there; its data and layout rules are
//! `terminal_layout`'s. Must not: run a session.

use std::time::Instant;

use fuxx_term::status::Status;
use fuxx_workspace::tab::{Kind, TabData, TabItem, TabRegistry};
use gpui::{App, Context, SharedString, Window};

use crate::palette_items::Focused;
use crate::right_sidebar::Follow;
use crate::session_words::extra_title;
use crate::tab_bar::TabIcon;
use crate::tab_facts::TabFacts;
use crate::terminal_view::TerminalView;
use crate::workspace::Workspace;
use fuxx_terminal_ui::layout::{KIND, reads, terminal_in};
use fuxx_workspace::model::TabId;

impl TabItem for TerminalView {
    const KIND: &'static str = KIND;

    /// Shown, so an adopted session fetches its screen now (once; reopening, M10a). Panes in a split take less padding.
    fn placed(&mut self, split: bool, _: &mut Context<Self>) -> bool {
        self.attach();
        self.set_split(split)
    }
}

pub(crate) fn register(registry: &mut TabRegistry<Workspace>) {
    registry.register(
        Kind::seated(KIND, reads, facts)
            .closes_with(Workspace::close_terminal_tab)
            .renames_with(Workspace::rename_terminal_tab)
            .asks_while(Workspace::terminal_busy),
    );
}

/// What a terminal's session says the chrome shows.
pub(crate) struct TerminalLook {
    /// Its name (`Workspace::terminal_label`).
    pub label: SharedString,
    /// The program's own title (OSC; for the tooltip).
    pub title: Option<SharedString>,
    pub status: Status,
    pub since: Instant,
}

/// What the chrome shows for terminal `sN` (`id`); `look`: as its session says. None (never, while tabs and sessions are
/// in step): an idle "Terminal".
pub(crate) fn terminal_facts(id: u64, look: Option<TerminalLook>) -> TabFacts {
    let base = TabFacts {
        follow: Follow::Terminal(id),
        says_busy: false,
        click_renames: true,
        ..TabFacts::idle("Terminal".into(), TabIcon::Terminal, Focused::Terminal)
    };
    let Some(look) = look else {
        return base;
    };
    TabFacts {
        note: extra_title(&look.label, look.title.as_deref()).map(str::to_string),
        title: look.label,
        status: look.status,
        worded: look.status,
        since: Some(look.since),
        mark: Some(("tab", id)),
        ..base
    }
}

fn facts(workspace: &Workspace, _: TabId, data: &dyn TabData) -> TabFacts {
    let id = terminal_in(data).unwrap_or_default();
    let session = workspace.sessions.items().iter().find(|s| s.id == id);
    let look = session.map(|s| TerminalLook {
        label: workspace.terminal_label(id),
        title: s.title.clone(),
        status: s.standing.status,
        since: s.standing.since,
    });
    terminal_facts(id, look)
}

impl Workspace {
    /// Close terminal tab `tab`: its session ends. (Asking first is the chrome's: `asks_while`.)
    fn close_terminal_tab(
        &mut self,
        tab: TabId,
        _ask: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(index) = self.terminal_of(tab).and_then(|id| self.index_of(id)) {
            self.close_at(index, window, cx);
        }
    }

    fn rename_terminal_tab(&mut self, tab: TabId, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.terminal_of(tab) {
            self.start_tab_rename(id, window, cx);
        }
    }

    /// Terminal tab `tab` has an agent working or waiting in it.
    fn terminal_busy(&self, tab: TabId, _: &App) -> bool {
        self.terminal_of(tab)
            .and_then(|id| self.index_of(id))
            .is_some_and(|i| {
                matches!(
                    self.sessions.items()[i].standing.status,
                    Status::Working | Status::Waiting
                )
            })
    }
}

#[cfg(test)]
#[path = "terminal_tab_item_tests.rs"]
mod tests;
