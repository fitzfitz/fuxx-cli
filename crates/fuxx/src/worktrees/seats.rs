//! The tabs that work in a folder on this Mac, of every window, and what each tells of where it works; `place` puts them
//! in the worktrees.
//!
//! Must not: judge which worktree a tab is in (`place`), or draw.

use std::path::{Path, PathBuf};
use std::time::Instant;

use fuxx_agent::providers;
use fuxx_base::paths::home;
use fuxx_term::status::Status;
use fuxx_workspace::model::TabId;
use gpui::{App, Entity, SharedString, WindowHandle};

use super::steps::{Turn, turns};
use super::worked::turns_or_kept;
use crate::right_sidebar::Follow;
use crate::tab_facts::TabFacts;
use crate::workspace::Workspace;
use crate::workspace_sessions::every_workspace;

/// A tab that works in a folder: an agent's, or a terminal on this Mac.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Seat {
    /// None: this window's.
    pub window: Option<WindowHandle<Workspace>>,
    pub tab: TabId,
    /// Its agent's provider; none: a terminal with no agent in it.
    pub agent: Option<&'static str>,
    pub title: SharedString,
    pub status: Status,
    pub since: Option<Instant>,
    /// Its agent's process, or its shell's.
    pub pid: Option<u32>,
    /// Where it is; none: a shell that hasn't said (`settle`).
    pub folder: Option<PathBuf>,
    /// The folder it started in.
    pub start: Option<PathBuf>,
    /// Where its agent's steps worked, the latest turn first: read for a pass (`seats_everywhere`), let go once placed.
    pub turns: Vec<Turn>,
}

/// What a tab's own kind doesn't say of it.
pub(crate) struct Who {
    pub agent: Option<&'static str>,
    pub pid: Option<u32>,
    pub start: Option<PathBuf>,
    pub reported: Option<PathBuf>,
}

impl Seat {
    /// Tab `tab`'s seat, from its facts and what `who` tells of terminal `sN` (none: an agent's tab); none for a tab
    /// that works in no folder (a file, a page).
    pub(crate) fn of(
        tab: TabId,
        facts: TabFacts,
        who: impl FnOnce(Option<u64>) -> Who,
    ) -> Option<Self> {
        let (who, folder) = match facts.follow {
            Follow::Keep => return None,
            Follow::Terminal(id) => (who(Some(id)), None),
            Follow::Folder(folder) => (who(None), Some(folder)),
        };
        Some(Self {
            window: None,
            tab,
            agent: who.agent,
            title: facts.title,
            status: facts.worded,
            since: facts.since,
            pid: who.pid,
            folder: folder.or(who.reported),
            start: who.start,
            turns: Vec::new(),
        })
    }
}

/// Finds the folder of each shell that hasn't said: its process's (`cwd`), else where it started. Off the UI thread.
pub(crate) fn settle(seats: &mut [Seat], cwd: &dyn Fn(u32) -> Option<PathBuf>) {
    for seat in seats.iter_mut().filter(|s| s.folder.is_none()) {
        seat.folder = seat.pid.and_then(cwd).or_else(|| seat.start.clone());
    }
}

/// The seats of every window, `own`'s first and with no window named. Outside any update of a workspace: it reads them
/// all.
pub(crate) fn seats_everywhere(own: &Entity<Workspace>, cx: &App) -> Vec<Seat> {
    let home = home();
    let read = |ws: &Workspace, window| {
        let mut seats = ws.worktree_seats(window, cx);
        for seat in &mut seats {
            seat.turns = ws.agent_turns(seat.tab, home.as_deref(), cx);
        }
        seats
    };
    let mut seats = read(own.read(cx), None);
    for (handle, ws) in every_workspace(None, cx) {
        if !std::ptr::eq(ws, own.read(cx)) {
            seats.extend(read(ws, Some(handle)));
        }
    }
    seats
}

impl Workspace {
    /// This window's tabs that work in a folder on this Mac; `window` names it for another window.
    pub(crate) fn worktree_seats(
        &self,
        window: Option<WindowHandle<Workspace>>,
        cx: &App,
    ) -> Vec<Seat> {
        let tabs = self.model.tabs().map(|t| t.id);
        tabs.filter_map(|tab| {
            let facts = self.item_facts(tab)?;
            if let Follow::Terminal(id) = facts.follow
                && self.sessions.items()[self.index_of(id)?].ssh.is_some()
            {
                return None;
            }
            let seat = Seat::of(tab, facts, |terminal| match terminal {
                Some(id) => self.terminal_who(id, cx),
                None => self.agent_who(tab, cx),
            })?;
            Some(Seat { window, ..seat })
        })
        .collect()
    }

    /// `seats` as they are now: this window's read again, another window's as last seen; none: closed since.
    pub(crate) fn seats_now(&self, seats: &[Seat], cx: &App) -> Vec<Option<Seat>> {
        let own = self.worktree_seats(None, cx);
        let now = |seat: &Seat| match seat.window {
            Some(_) => Some(seat.clone()),
            None => own.iter().find(|s| s.tab == seat.tab).cloned(),
        };
        seats.iter().map(now).collect()
    }

    fn terminal_who(&self, id: u64, cx: &App) -> Who {
        let (reported, pid) = self.reported_folder(id, cx).unwrap_or_default();
        let agent = self.programs.agent(id).and_then(providers::by_name);
        let session = self.sessions.items().iter().find(|s| s.id == id);
        Who {
            agent: agent.map(|p| p.info().name),
            pid,
            start: session.and_then(|s| s.project.clone()),
            reported,
        }
    }

    /// Where the steps of agent tab `tab` worked, by its chat, or as kept with it (`worked`); none for a terminal.
    fn agent_turns(&self, tab: TabId, home: Option<&Path>, cx: &App) -> Vec<Turn> {
        let (turns, whole) = self.chat_turns(tab, home, cx).unwrap_or_default();
        let data = (self.model).data_of::<crate::agent_tab::tab_item::AgentData>(tab);
        turns_or_kept(turns, whole, data.and_then(|a| a.worked.as_deref()))
    }

    /// The same by its chat as it is now, and whether that is all of it; none without an agent's view.
    pub(super) fn chat_turns(
        &self,
        tab: TabId,
        home: Option<&Path>,
        cx: &App,
    ) -> Option<(Vec<Turn>, bool)> {
        let view = self.agents.slot(tab)?.view.read(cx);
        let chat = &view.conversation;
        let turns = turns(chat.items(), chat.live_from(), view.folder(), home);
        Some((turns, view.chat_whole()))
    }

    fn agent_who(&self, tab: TabId, cx: &App) -> Who {
        let data = self
            .model
            .data_of::<crate::agent_tab::tab_item::AgentData>(tab);
        let provider = data.and_then(|a| providers::by_name(&a.provider));
        let slot = self.agents.slot(tab);
        Who {
            agent: provider.map(|p| p.info().name),
            pid: slot.and_then(|s| s.view.read(cx).agent_pid()),
            start: None,
            reported: None,
        }
    }
}

#[cfg(test)]
#[path = "seats_tests.rs"]
pub(super) mod tests;
