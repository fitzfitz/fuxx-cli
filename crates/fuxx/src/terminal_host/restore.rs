//! The layout from a saved file: each saved session matched to the terminal it started as, version-1 files too, and the
//! tab that had the focus. It reads every kind's tabs and the file's own shape, so it is the app's, not
//! `fuxx-terminal-ui`'s. Pure, so the rules are unit-tested. Must not: start a session.

use std::collections::HashSet;

use fuxx_terminal_ui::layout::{KIND, TerminalData, saved_terminal, session_of};
use fuxx_workspace::model::{Model, SavedPane, SavedWorkspace, split_tree};
use fuxx_workspace::tab::{SavedTab, TabData};

use crate::restore::SavedState;

/// Saved sessions matched to the terminals they started as, each shown once.
struct Started<'a> {
    /// `terminals[i]`: the terminal opened for saved session `i` (none: it didn't start).
    terminals: &'a [Option<u64>],
    used: Vec<bool>,
    shown: HashSet<u64>,
}

impl<'a> Started<'a> {
    fn new(terminals: &'a [Option<u64>]) -> Self {
        Self {
            terminals,
            used: vec![false; terminals.len()],
            shown: HashSet::new(),
        }
    }

    /// The terminal saved session `session` started as, once: none when it is unknown, didn't start, or is shown.
    fn take(&mut self, session: usize) -> Option<u64> {
        let terminal = (*self.terminals.get(session)?)?;
        if self.used[session] || !self.shown.insert(terminal) {
            return None;
        }
        self.used[session] = true;
        Some(terminal)
    }

    /// A saved tab's data: a terminal's through `take`, every other kind's from the registry. (A file gone since comes
    /// back too: its tab says so, M11g Task 6.)
    fn load(&mut self, tab: &SavedTab) -> Option<Box<dyn TabData>> {
        if tab.kind == KIND {
            return self.take(session_of(tab)?).map(TerminalData::boxed);
        }
        crate::workspace_tabs::kinds().load(&tab.kind, &tab.data)
    }
}

/// The model from a saved file (`Model::from_saved`). `terminals[i]` is the terminal opened for saved session `i`
/// (none: it didn't start). A tab whose session is unknown, didn't start or is already shown is dropped, then empty
/// panes and workspaces; a started session no tab shows becomes a workspace of its own at the end, so no terminal is
/// lost. `active` is the focused workspace's index in `saved`.
pub fn from_saved(
    saved: &[SavedWorkspace],
    active: Option<usize>,
    terminals: &[Option<u64>],
) -> Model {
    let mut started = Started::new(terminals);
    let mut model = Model::from_saved(saved, active, &mut |tab| started.load(tab));
    for session in 0..terminals.len() {
        if let Some(terminal) = started.take(session) {
            model.append_workspace(TerminalData::boxed(terminal));
        }
    }
    model
}

/// The model from a version-1 file: each saved layout becomes a workspace and each of its panes a pane with one
/// terminal tab; a session in no layout is a workspace of its own. Bad layouts (an unknown or repeated session) are
/// dropped, so their sessions stand alone, as version 1 did. A workspace takes the first name and colour its sessions
/// had (those were the sidebar row's). `terminals` is as for `from_saved`.
pub fn from_old(state: &SavedState, terminals: &[Option<u64>]) -> Model {
    let (mut trees, _) = split_tree::sanitize(state.layouts.clone(), state.sessions.len());
    // Layouts were kept in the order they were made; the sidebar listed the sessions in
    // order, so each workspace goes where its first row was.
    trees.sort_by_key(|t| t.leaves().into_iter().min());
    let mut active = None;
    let saved: Vec<SavedWorkspace> = trees
        .iter()
        .enumerate()
        .map(|(i, tree)| {
            let order = tree.leaves();
            let sessions = order.iter().map(|&s| &state.sessions[s]);
            let at = state
                .active
                .and_then(|a| order.iter().position(|&s| s == a));
            if at.is_some() {
                active = Some(i);
            }
            SavedWorkspace {
                name: sessions.clone().find_map(|s| s.name.clone()),
                color: sessions.clone().find_map(|s| s.color),
                pinned: false,
                placed: None,
                home: None,
                layout: tree.map(&|session| SavedPane {
                    tabs: vec![saved_terminal(session)],
                    active: 0,
                }),
                focused: at.unwrap_or(0),
            }
        })
        .collect();
    from_saved(&saved, active, terminals)
}

/// The model from a saved file: by its workspaces (version 2), or else by the layouts of a version-1 file (`from_old`).
/// `terminals` is as for `from_saved`.
pub fn from_state(state: &SavedState, terminals: &[Option<u64>]) -> Model {
    if state.workspaces.is_empty() {
        from_old(state, terminals)
    } else {
        from_saved(&state.workspaces, state.active_workspace, terminals)
    }
}

/// The session the file's focused tab shows (its index in `sessions`): by the focused workspace's focused pane's shown
/// tab (version 2), else the active session (version 1). None when that is out of range.
pub fn saved_focus(state: &SavedState) -> Option<SavedFocus> {
    if state.workspaces.is_empty() {
        return state.active.map(SavedFocus::Terminal);
    }
    let ws = state.workspaces.get(state.active_workspace?)?;
    let pane = split_tree::nth_leaf(&ws.layout, ws.focused)?;
    let tab = pane.tabs.get(pane.active)?;
    Some(match session_of(tab) {
        Some(session) => SavedFocus::Terminal(session),
        None => SavedFocus::Tab(tab.kind.clone()),
    })
}

/// What a file's focused tab showed: a saved session (its index in `sessions`), or a tab of another kind (by its kind's
/// name: a page, a file, an agent).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SavedFocus {
    Terminal(usize),
    Tab(String),
}

#[cfg(test)]
#[path = "restore_tests.rs"]
mod tests;
