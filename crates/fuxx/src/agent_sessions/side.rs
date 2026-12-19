//! The right sidebar's Agents panel, the rules without drawing (chore 2026-12-19): which agent and folder it shows,
//! what changes when the followed agent tab changes, which projects it lists, which are open, and its empty words.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::scope::Scope;
use super::tidy::ProjectGroup;

/// What the panel shows: the followed agent tab's agent and folder, and Project or All.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Side {
    pub agent: String,
    pub project: PathBuf,
    pub scope: Scope,
}

/// How a new `Side` differs from the one shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SideChange {
    /// Nothing that matters.
    Same,
    /// Only Project / All.
    Scope,
    /// Another folder of the same agent: its fold opens.
    Project,
    /// Another agent (or the first): ticks, the question and the problem go; its folder's fold opens.
    Agent,
}

/// How `new` differs from `old`.
pub(crate) fn side_change(old: Option<&Side>, new: &Side) -> SideChange {
    match old {
        None => SideChange::Agent,
        Some(old) if old.agent != new.agent => SideChange::Agent,
        Some(old) if old.project != new.project => SideChange::Project,
        Some(old) if old.scope != new.scope => SideChange::Scope,
        Some(_) => SideChange::Same,
    }
}

/// The projects the panel lists: Project — the folder's own (none when it has no sessions); All — every one.
pub(crate) fn shown_groups(groups: Vec<ProjectGroup>, side: &Side) -> Vec<ProjectGroup> {
    match side.scope {
        Scope::All => groups,
        Scope::Project => groups
            .into_iter()
            .filter(|g| g.path == side.project)
            .collect(),
    }
}

/// Which projects are open in All: the followed folder's opens on each agent or folder change; a header's click
/// opens or folds it (`toggle`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Folds {
    opened: HashSet<PathBuf>,
}

impl Folds {
    /// Whether `path`'s project is open (or opening).
    pub(crate) fn is_open(&self, path: &Path) -> bool {
        self.opened.contains(path)
    }

    /// Opens `path`'s project; the rest keep their state.
    pub(crate) fn open(&mut self, path: &Path) {
        self.opened.insert(path.to_path_buf());
    }

    /// A header's click: opens a folded project or folds an open one; whether it now opens.
    pub(crate) fn toggle(&mut self, path: &Path) -> bool {
        if self.opened.remove(path) {
            false
        } else {
            self.opened.insert(path.to_path_buf());
            true
        }
    }

    /// Forgets every fold (another agent).
    pub(crate) fn clear(&mut self) {
        self.opened.clear();
    }
}

/// The panel's words when it lists nothing.
pub(crate) fn sidebar_empty(label: &str, scope: Scope) -> String {
    match scope {
        Scope::Project => format!("No sessions fuxx started for {label} in this project yet."),
        Scope::All => format!("No sessions fuxx started for {label} yet."),
    }
}
