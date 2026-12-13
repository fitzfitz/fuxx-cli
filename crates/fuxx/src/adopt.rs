//! M10a: reopening fuxx with the background service. Its live sessions are shown again in the
//! places the sessions file gives them (matched by `daemon_id`; M11b: their saved tabs); saved
//! sessions that no longer run come back through M7 restore; live ones the file doesn't know
//! are added to the sidebar, each a workspace of its own. Pure and GPUI-free, so the rules are
//! unit-tested; listing and attaching are the caller's, and `Model::from_state` lays them out.

use std::path::PathBuf;

use crate::layout_model::{self, Model, SavedFocus, TabKind};
use crate::restore::{self, Launch, RestoreMode, SavedSession, SavedState};
use crate::split_tree::Node;
use fuxx_agent::presets::Preset;
use fuxx_term::status::Status;
use fuxx_wire::daemon::SessionInfo;

/// A session the background service runs now, as its `List` gives it.
#[derive(Clone, Debug, PartialEq)]
pub struct LiveInfo {
    pub id: u64,
    pub name: Option<String>,
    pub project: Option<PathBuf>,
    /// The preset's name.
    pub preset: Option<String>,
    pub title: Option<String>,
    pub status: Status,
    pub note: Option<String>,
    pub progress: Option<(u8, Option<String>)>,
}

impl LiveInfo {
    /// `None` for a session that has ended (it is reaped soon after).
    pub fn from_list(info: &SessionInfo) -> Option<Self> {
        if !info.alive {
            return None;
        }
        Some(Self {
            id: info.id,
            name: (!info.name.is_empty()).then(|| info.name.clone()),
            project: info.project.as_ref().map(PathBuf::from),
            preset: info.preset.clone(),
            title: info.title.clone(),
            status: Status::parse(&info.status).unwrap_or(Status::Idle),
            note: info.note.clone(),
            progress: info
                .progress
                .as_ref()
                .map(|p| (p.percent.min(100), p.label.clone())),
        })
    }
}

/// A live session to show again (never started anew), with what the sidebar shows of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Adopted {
    pub id: u64,
    pub saved: SavedSession,
    pub title: Option<String>,
    pub status: Status,
    pub note: Option<String>,
    pub progress: Option<(u8, Option<String>)>,
}

/// One session of the reopened sidebar.
#[derive(Clone, Debug, PartialEq)]
pub enum Slot {
    Live(Adopted),
    /// Saved, but no longer running: started again (M7 restore).
    Restore(Launch),
}

/// The reopened sessions: the saved ones in the file's order, then the live ones it doesn't
/// know. Where each one goes is the file's (`terminals`, then `Model::from_state`).
#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
    pub slots: Vec<Slot>,
    /// Each slot's place in the file's `sessions`; none for a live session the file doesn't
    /// know.
    pub origins: Vec<Option<usize>>,
    pub collapsed: Vec<PathBuf>,
    pub collapsed_hosts: Vec<String>,
}

/// Place the live sessions (`live`, of the service with random id `instance`) by the saved
/// state: a saved session whose `daemon_id` is live in the same service is shown there, with the
/// service's name, note, progress, title and status where it has them; the others are started
/// again per `mode` (`off`: not at all); live sessions the file doesn't know come after them.
/// Live ones are always shown, whatever the mode: hiding them would leave processes running
/// unseen.
pub fn place(
    saved: &SavedState,
    live: &[LiveInfo],
    instance: Option<u64>,
    mode: RestoreMode,
    presets: &[Preset],
) -> Placement {
    // Ids are only the same sessions under the same service (a new one numbers from 1 again).
    let same_service = saved.daemon_instance.is_some() && saved.daemon_instance == instance;
    let mut shown: Vec<u64> = Vec::new();
    let mut slots = Vec::new();
    let mut origins = Vec::new();
    for (i, s) in saved.sessions.iter().enumerate() {
        // A live session is shown once: a second entry with its id (a damaged file) is dead.
        let found = s
            .daemon_id
            .filter(|id| same_service && !shown.contains(id))
            .and_then(|id| live.iter().find(|l| l.id == id));
        let slot = match found {
            Some(info) => {
                shown.push(info.id);
                Some(Slot::Live(adopted(s, info)))
            }
            None => restore::launch(s, mode, presets).map(Slot::Restore),
        };
        if let Some(slot) = slot {
            slots.push(slot);
            origins.push(Some(i));
        }
    }
    for info in live.iter().filter(|l| !shown.contains(&l.id)) {
        slots.push(Slot::Live(newcomer(info, presets)));
        origins.push(None);
    }
    Placement {
        slots,
        origins,
        collapsed: saved.collapsed.clone(),
        collapsed_hosts: saved.collapsed_hosts.clone(),
    }
}

impl Placement {
    /// Without the slots `gone` (e.g. sessions that couldn't start): their tabs aren't
    /// restored, so their panes' neighbours take their space.
    pub fn without(self, gone: &[usize]) -> Placement {
        let (slots, origins) = self
            .slots
            .into_iter()
            .zip(self.origins)
            .enumerate()
            .filter(|(i, _)| !gone.contains(i))
            .map(|(_, kept)| kept)
            .unzip();
        Placement {
            slots,
            origins,
            ..self
        }
    }

    /// What `Model::from_state` takes for a file of `saved` sessions, slot `i` being shown as
    /// terminal `ids[i]`: per saved session its terminal (none: not shown), then the live ones
    /// the file doesn't know, which no saved tab shows (each becomes a workspace of its own).
    pub fn terminals(&self, ids: &[u64], saved: usize) -> Vec<Option<u64>> {
        let mut terminals = vec![None; saved];
        for (origin, &id) in self.origins.iter().zip(ids) {
            match origin {
                Some(i) if *i < saved => terminals[*i] = Some(id),
                _ => terminals.push(Some(id)),
            }
        }
        terminals
    }
}

/// Saved session `s`, running as `info`: the service's facts where it has them.
fn adopted(s: &SavedSession, info: &LiveInfo) -> Adopted {
    Adopted {
        id: info.id,
        saved: SavedSession {
            name: info.name.clone().or_else(|| s.name.clone()),
            project: s.project.clone().or_else(|| info.project.clone()),
            preset: s.preset.clone(),
            daemon_id: Some(info.id),
            // The service doesn't know hosts or colours: the file does.
            ssh: s.ssh.clone(),
            color: s.color,
            cwd: s.cwd.clone(),
            agent: s.agent.clone(),
        },
        title: info.title.clone(),
        status: info.status,
        note: info.note.clone(),
        progress: info.progress.clone(),
    }
}

/// A live session the file doesn't know (e.g. started by a script while the window was
/// closed). Its preset is today's of that name; a removed one keeps just its name, for the label.
fn newcomer(info: &LiveInfo, presets: &[Preset]) -> Adopted {
    let preset = info.preset.as_ref().map(|name| {
        presets
            .iter()
            .find(|p| p.name == *name)
            .cloned()
            .unwrap_or_else(|| Preset {
                name: name.clone(),
                command: String::new(),
            })
    });
    Adopted {
        id: info.id,
        saved: SavedSession {
            name: info.name.clone(),
            project: info.project.clone(),
            preset,
            daemon_id: Some(info.id),
            ssh: None,
            color: None,
            cwd: None,
            agent: None,
        },
        title: info.title.clone(),
        status: info.status,
        note: info.note.clone(),
        progress: info.progress.clone(),
    }
}

/// The workspaces the placement comes back as (`Model::from_state`), slot `i` shown as terminal
/// `ids[i]`. When the file's focused session didn't come back, the first live one (an agent
/// still running, not a restarted shell) gets the focus, as before workspaces (M10a).
pub fn workspaces(saved: &SavedState, p: &Placement, ids: &[u64]) -> Model {
    let terminals = p.terminals(ids, saved.sessions.len());
    let mut model = Model::from_state(saved, &terminals);
    let came_back = match layout_model::saved_focus(saved) {
        Some(SavedFocus::Terminal(i)) => terminals.get(i).copied().flatten().is_some(),
        // A browser tab needs no terminal to come back: it keeps the focus it had.
        Some(SavedFocus::Browser) => model
            .focused_tab()
            .and_then(|t| model.tab(t))
            .is_some_and(|t| matches!(t.kind, TabKind::Browser { .. })),
        // Nor does a file tab.
        Some(SavedFocus::File) => model
            .focused_tab()
            .and_then(|t| model.tab(t))
            .is_some_and(|t| matches!(t.kind, TabKind::File { .. })),
        // Nor does an agent tab (M11aa).
        Some(SavedFocus::Agent) => model
            .focused_tab()
            .and_then(|t| model.tab(t))
            .is_some_and(|t| matches!(t.kind, TabKind::Agent { .. })),
        None => false,
    };
    if !came_back {
        let first_live = p
            .slots
            .iter()
            .zip(ids)
            .find_map(|(slot, &id)| matches!(slot, Slot::Live(_)).then_some(id));
        if let Some(tab) = first_live.and_then(|id| model.terminal_tab(id)) {
            model.select_tab(tab);
        }
    }
    model
}

/// What fuxx found of the background service when it starts without it (persistence off: a
/// connect-only look; on, but the service couldn't be reached: `NoAnswer`).
#[derive(Clone, Debug, PartialEq)]
pub enum Probe {
    /// No service there: nothing listening, or one exiting.
    Absent,
    /// A service (random id `instance`) still running the sessions `live` (their ids).
    Found {
        instance: Option<u64>,
        live: Vec<u64>,
    },
    /// Something may hold the sessions but gave no usable answer.
    NoAnswer,
}

/// The saved state to restore without the background service, and whether saving waits for
/// the rest of the run: saved sessions the service still runs (`Found` under the file's
/// instance), or may run (`NoAnswer`, a file written with the service), aren't started a
/// second time, and the file keeps their mapping for when it is back.
pub fn without_service(saved: SavedState, probe: &Probe) -> (SavedState, bool) {
    let with_service = saved.daemon_instance.is_some();
    let held: Vec<bool> = saved
        .sessions
        .iter()
        .map(|s| match probe {
            Probe::Absent => false,
            Probe::Found { instance, live } => {
                with_service
                    && saved.daemon_instance == *instance
                    && s.daemon_id.is_some_and(|id| live.contains(&id))
            }
            Probe::NoAnswer => with_service && s.daemon_id.is_some(),
        })
        .collect();
    if !held.contains(&true) {
        return (saved, false);
    }
    // Old index → index among the sessions kept.
    let mut kept = 0;
    let new_index: Vec<Option<usize>> = held
        .iter()
        .map(|&h| {
            (!h).then(|| {
                kept += 1;
                kept - 1
            })
        })
        .collect();
    let index = |i: usize| new_index.get(i).copied().flatten();
    let layouts = saved
        .layouts
        .iter()
        .filter_map(|t| keep_panes(t, |i| index(i).is_some()))
        .map(|t| t.map(&|i| index(i).unwrap_or(usize::MAX)))
        .collect();
    let sessions = saved
        .sessions
        .into_iter()
        .zip(&held)
        .filter(|(_, h)| !**h)
        .map(|(s, _)| s)
        .collect();
    let (workspaces, active_workspace) =
        layout_model::renumber(&saved.workspaces, saved.active_workspace, index);
    let state = SavedState {
        active: saved.active.and_then(index),
        layouts,
        workspaces,
        active_workspace,
        sessions,
        ..saved
    };
    (state, true)
}

/// `tree` without the panes `keep` refuses (their neighbours take the space); `None` if none
/// is left.
fn keep_panes(tree: &Node<usize>, keep: impl Fn(usize) -> bool) -> Option<Node<usize>> {
    tree.leaves()
        .into_iter()
        .filter(|&i| !keep(i))
        .try_fold(tree.clone(), |t, i| t.remove(i))
}

#[cfg(test)]
#[path = "adopt_tests.rs"]
mod tests;
