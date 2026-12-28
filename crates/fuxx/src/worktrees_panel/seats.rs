//! Which tab works in which worktree: by the tab's own folder (the deepest worktree that holds it), and by an agent's
//! lock on a worktree, whose process is found under the tab's. A tab of any window counts.
//!
//! Must not: read a lock's words itself (`Provider::worktree_lock`), or draw.

use std::cmp::Reverse;
use std::path::{Path, PathBuf};
use std::time::Instant;

use fuxx_agent::providers::{self, WorktreeLock};
use fuxx_git::worktrees::{Listed, Lock};
use fuxx_term::procs::{Proc, descendants};
use fuxx_term::status::{Status, urgency};
use fuxx_workspace::model::TabId;
use gpui::{App, Entity, SharedString, WindowHandle};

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
        })
    }
}

/// Who is in a worktree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Held {
    Free,
    /// These seats, the most urgent first.
    Fuxx(Vec<usize>),
    /// A process that runs and is no tab's.
    Outside,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Placement {
    pub held: Held,
    pub lock: Lock,
}

/// Finds the folder of each shell that hasn't said: its process's (`cwd`), else where it started. Off the UI thread.
pub(crate) fn settle(seats: &mut [Seat], cwd: &dyn Fn(u32) -> Option<PathBuf>) {
    for seat in seats.iter_mut().filter(|s| s.folder.is_none()) {
        seat.folder = seat.pid.and_then(cwd).or_else(|| seat.start.clone());
    }
}

/// Who is in each of `listed`, and what its lock is worth. Off the UI thread: `real` follows links on the disk, `table` is
/// one `ps_table` (empty when `ps` failed) and `alive` asks the kernel.
pub(crate) fn place(
    listed: &[Listed],
    seats: &[Seat],
    table: &[Proc],
    alive: &dyn Fn(u32) -> bool,
    real: &dyn Fn(&Path) -> PathBuf,
) -> Vec<Placement> {
    let locks: Vec<Option<WorktreeLock>> = listed
        .iter()
        .map(|l| read_lock(l.lock.as_deref()?))
        .collect();
    let mut inside: Vec<Vec<usize>> = vec![Vec::new(); listed.len()];
    let tops: Vec<PathBuf> = listed.iter().map(|l| real(&l.path)).collect();
    for (n, seat) in seats.iter().enumerate() {
        let mut moved = false;
        if let Some(pid) = seat.pid {
            let below = descendants(table, pid);
            for (i, lock) in locks.iter().enumerate() {
                let Some(lock) = lock.filter(|l| l.pid == pid || below.contains(&l.pid)) else {
                    continue;
                };
                inside[i].push(n);
                moved |= lock.moved;
            }
        }
        if moved {
            continue;
        }
        let folder = seat.folder.as_deref().map(real);
        let deepest = folder.and_then(|folder| {
            let holding = tops.iter().enumerate();
            let holding = holding.filter(|(_, top)| folder.starts_with(top));
            holding.max_by_key(|(_, top)| top.components().count())
        });
        if let Some((i, _)) = deepest
            && !inside[i].contains(&n)
        {
            inside[i].push(n);
        }
    }
    let each = listed.iter().zip(locks).zip(inside);
    each.map(|((l, lock), mut inside)| {
        let lock = match (&l.lock, lock) {
            (None, _) => Lock::None,
            (Some(reason), None) => Lock::Unknown(reason.clone()),
            (Some(_), Some(by)) if alive(by.pid) || table.iter().any(|p| p.pid == by.pid) => {
                Lock::Live
            }
            (Some(_), Some(_)) => Lock::Gone,
        };
        inside.sort_by_key(|&n| Reverse(urgency(seats[n].status)));
        let held = match (inside.is_empty(), &lock) {
            (false, _) => Held::Fuxx(inside),
            (true, Lock::Live) => Held::Outside,
            (true, _) => Held::Free,
        };
        Placement { held, lock }
    })
    .collect()
}

/// The first agent that knows `reason` for its own.
fn read_lock(reason: &str) -> Option<WorktreeLock> {
    providers::all()
        .iter()
        .find_map(|p| p.worktree_lock(reason))
}

/// The seats of every window, `own`'s first and with no window named. Outside any update of a workspace: it reads them
/// all.
pub(crate) fn seats_everywhere(own: &Entity<Workspace>, cx: &App) -> Vec<Seat> {
    let mut seats = own.read(cx).worktree_seats(None, cx);
    for (handle, ws) in every_workspace(None, cx) {
        if !std::ptr::eq(ws, own.read(cx)) {
            seats.extend(ws.worktree_seats(Some(handle), cx));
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
mod tests;
