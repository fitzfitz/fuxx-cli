//! The right sidebar's Agents panel, the rules without drawing (chore 2026-12-19): which agent and folder it shows,
//! what changes when the followed agent tab changes, which projects it lists, which are open, and its empty words.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::scope::Scope;
use super::tidy::{ListRow, ProjectGroup};

pub(crate) use super::side_words::{ask_lines, empty_words};
pub(crate) use super::side_words::{disk_text, header_count};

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
    /// Another agent (or the first): ticks, the question and the problem go; its folder's fold opens (the rest kept).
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
}

/// What a row's own click does: an open session's goes to its tab, another's resumes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowClick {
    GoTo,
    Resume,
}

/// The click for a row open (or not) in a tab.
pub(crate) fn row_click(open: bool) -> RowClick {
    if open {
        RowClick::GoTo
    } else {
        RowClick::Resume
    }
}

/// ⌘-click or the menu's Select on `row`: in the pick or out of it; an open row is never picked. Whether it's picked now.
pub(crate) fn pick_toggle(pick: &mut HashSet<String>, row: &ListRow) -> bool {
    if row.open {
        return false;
    }
    if pick.remove(&row.id) {
        false
    } else {
        pick.insert(row.id.clone());
        true
    }
}

/// The pick holds only rows you can see: shown and not open (one opened since drops out).
pub(crate) fn trim_pick(pick: &mut HashSet<String>, shown: &[&ListRow]) {
    pick.retain(|id| shown.iter().any(|r| &r.id == id && !r.open));
}

/// This project's Clean up…: the listed rows (the rules of what goes still decide).
pub(crate) fn clean_ids(shown: &[&ListRow]) -> Vec<String> {
    shown.iter().map(|r| r.id.clone()).collect()
}

/// The right-click's menu for a row: open → Open; picked while two or more are → Picked; else Closed.
pub(crate) fn menu_case(
    open: bool,
    picked: bool,
    n_picked: usize,
) -> crate::context_menu::SessionCase {
    use crate::context_menu::SessionCase;
    match (open, picked) {
        (true, _) => SessionCase::Open,
        (false, true) if n_picked >= 2 => SessionCase::Picked(n_picked),
        (false, picked) => SessionCase::Closed { picked },
    }
}

/// Whether an open Delete or Clean question stays through `change`: only when nothing shown changed (the review's
/// finding 1: a question about one folder or scope must never be answered under another).
pub(crate) fn question_survives(change: SideChange) -> bool {
    change == SideChange::Same
}

/// Whether a question naming `asked` stays once a fold hides `folded`: not when it names any of them.
pub(crate) fn question_survives_fold(asked: &[String], folded: &[String]) -> bool {
    !asked.iter().any(|id| folded.contains(id))
}
