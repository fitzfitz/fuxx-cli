//! The terminal tab in the layout (Arch 3c): its data (which session it shows, `sN`), how the saved file names it (the
//! session's place in `sessions`), and the layout rules only terminals have, as `TerminalLayout` on the model: every
//! running session is in exactly one tab, a workspace's ring and group come from its terminals, and a restore matches
//! saved sessions to started ones (older files too). Pure, so the rules are unit-tested. Must not: hold a view or run a
//! session.

use std::collections::{HashMap, HashSet};

use fuxx_term::status::Status;
use fuxx_workspace::model::groups::GroupKey;
use fuxx_workspace::model::split_tree;
use fuxx_workspace::tab::{Fields, SaveSink, SavedTab, TabData, data_as, fields_of};
use serde::{Deserialize, Serialize};

use crate::restore::SavedState;
use crate::session_words::urgency;
use fuxx_workspace::model::{
    Model, SavedPane, SavedWorkspace, Tab, TabId, WorkspaceId, own_group, shown_group,
};

/// The terminal tab kind's name, as its data and the saved file give it.
pub const KIND: &str = "terminal";

/// A terminal tab's data: the session it shows, by its scripting id (`sN`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TerminalData {
    pub id: u64,
}

impl TerminalData {
    pub fn boxed(id: u64) -> Box<dyn TabData> {
        Box::new(Self { id })
    }
}

/// Each session's place in the file's `sessions`, for the terminal tabs to save (one not here isn't saved).
#[derive(Default)]
pub struct SavedIndex(pub HashMap<u64, usize>);

/// A terminal tab's fields in the file.
#[derive(Serialize, Deserialize)]
struct TerminalSaved {
    session: usize,
}

impl TabData for TerminalData {
    fn kind(&self) -> &'static str {
        KIND
    }

    /// Left out when its session isn't in the file.
    fn save(&self, sink: &mut SaveSink) -> Option<Fields> {
        let session = *sink.slot::<SavedIndex>().0.get(&self.id)?;
        Some(fields_of(&TerminalSaved { session }))
    }

    /// One running program, one view of it.
    fn unique(&self) -> bool {
        true
    }

    fn clone_box(&self) -> Box<dyn TabData> {
        Box::new(*self)
    }

    fn eq_dyn(&self, other: &dyn TabData) -> bool {
        data_as::<Self>(other) == Some(self)
    }
}

/// The session a saved terminal's fields name (its place in `sessions`); none when they don't read.
fn session_in(fields: &Fields) -> Option<usize> {
    let saved: TerminalSaved =
        serde_json::from_value(serde_json::Value::Object(fields.clone())).ok()?;
    Some(saved.session)
}

/// Whether a saved tab's fields read as a terminal's.
pub fn reads(fields: &Fields) -> bool {
    session_in(fields).is_some()
}

/// The session saved tab `tab` shows (its place in `sessions`), if it's a terminal's.
pub fn session_of(tab: &SavedTab) -> Option<usize> {
    (tab.kind == KIND).then(|| session_in(&tab.data)).flatten()
}

/// A saved terminal tab showing the file's session `session`.
pub fn saved_terminal(session: usize) -> SavedTab {
    SavedTab {
        kind: KIND.to_string(),
        data: fields_of(&TerminalSaved { session }),
    }
}

/// The session tab data `data` shows (`sN`), if it's a terminal's.
pub fn terminal_in(data: &dyn TabData) -> Option<u64> {
    data_as::<TerminalData>(data).map(|t| t.id)
}

/// The session `tab` shows (`sN`), if it's a terminal's.
pub fn terminal_of(tab: &Tab) -> Option<u64> {
    terminal_in(tab.data.as_ref())
}

/// The rules only terminal tabs have, on the layout.
pub trait TerminalLayout {
    /// The tab showing terminal `sN`.
    fn terminal_tab(&self, terminal: u64) -> Option<TabId>;
    /// A workspace's terminals: panes in reading order, tabs in tab-bar order.
    fn terminals(&self, workspace: WorkspaceId) -> Vec<u64>;
    /// Make the terminal tabs match the terminals that run (`live`), a repair (by the rules they always match): a tab
    /// whose terminal is gone closes (as `close_tab`), and a live terminal no tab shows gets a workspace of its own at
    /// the end. What it repaired, for a log line; empty when they matched.
    fn reconcile(&mut self, live: &[u64]) -> Vec<String>;
    /// The workspace's ring: its most urgent terminal (Waiting > Done > Working > Idle; a tie goes to the first in
    /// reading order) and that status. None when it has no terminal.
    fn rollup(
        &self,
        workspace: WorkspaceId,
        status: impl Fn(u64) -> Status,
    ) -> Option<(u64, Status)>;
    /// The group the sidebar shows workspace `ws` in: where a drag put it, else its own (`own_group`: its first
    /// terminal's, by `terminal_group`, else its home).
    fn shown_group_of(
        &self,
        ws: WorkspaceId,
        terminal_group: impl Fn(u64) -> Option<GroupKey>,
    ) -> Option<GroupKey>;
    /// `group_together` by the groups the sidebar shows (`shown_group_of`), so an agent-only workspace stays in its
    /// home folder's run. True when something moved.
    fn regroup(&mut self, terminal_group: impl Fn(u64) -> Option<GroupKey>) -> bool;
}

impl TerminalLayout for Model {
    fn terminal_tab(&self, terminal: u64) -> Option<TabId> {
        self.tabs()
            .find(|t| terminal_of(t) == Some(terminal))
            .map(|t| t.id)
    }

    fn terminals(&self, workspace: WorkspaceId) -> Vec<u64> {
        let Some(w) = self.workspace(workspace) else {
            return Vec::new();
        };
        w.layout
            .leaves()
            .into_iter()
            .filter_map(|id| w.pane(id))
            .flat_map(|p| &p.tabs)
            .filter_map(terminal_of)
            .collect()
    }

    fn reconcile(&mut self, live: &[u64]) -> Vec<String> {
        let mut repaired = Vec::new();
        let gone: Vec<(TabId, u64)> = self
            .tabs()
            .filter_map(|t| Some((t.id, terminal_of(t)?)))
            .filter(|(_, id)| !live.contains(id))
            .collect();
        for (tab, id) in gone {
            self.close_tab(tab);
            repaired.push(format!("closed the tab of s{id}, which no longer runs"));
        }
        for &id in live {
            if self.terminal_tab(id).is_none() {
                let at = self.workspaces().len();
                self.new_workspace(at, TerminalData::boxed(id));
                repaired.push(format!("gave s{id}, shown by no tab, a workspace"));
            }
        }
        repaired
    }

    fn rollup(
        &self,
        workspace: WorkspaceId,
        status: impl Fn(u64) -> Status,
    ) -> Option<(u64, Status)> {
        let mut best: Option<(u64, Status)> = None;
        for id in self.terminals(workspace) {
            let s = status(id);
            if best.is_none_or(|(_, b)| urgency(s) > urgency(b)) {
                best = Some((id, s));
            }
        }
        best
    }

    fn shown_group_of(
        &self,
        ws: WorkspaceId,
        terminal_group: impl Fn(u64) -> Option<GroupKey>,
    ) -> Option<GroupKey> {
        let w = self.workspace(ws)?;
        let terminal = self.terminals(ws).first().and_then(|&t| terminal_group(t));
        shown_group(w.placed.as_ref(), own_group(terminal, w.home.as_ref()))
    }

    fn regroup(&mut self, terminal_group: impl Fn(u64) -> Option<GroupKey>) -> bool {
        let shown: Vec<(WorkspaceId, Option<GroupKey>)> = self
            .workspaces()
            .iter()
            .map(|w| (w.id, self.shown_group_of(w.id, &terminal_group)))
            .collect();
        self.group_together(|w| {
            shown
                .iter()
                .find(|(id, _)| *id == w.id)
                .and_then(|(_, key)| key.clone())
        })
    }
}

/// `model` for the file, and the focused workspace's index (`Model::to_saved`). `session` gives a terminal's index in
/// the file's `sessions`; a terminal without one is left out (and a pane or workspace left empty by that with it).
pub fn to_saved(
    model: &Model,
    session: impl Fn(u64) -> Option<usize>,
) -> (Vec<SavedWorkspace>, Option<usize>) {
    let mut sink = SaveSink::default();
    sink.slot::<SavedIndex>().0 = model
        .tabs()
        .filter_map(terminal_of)
        .filter_map(|id| Some((id, session(id)?)))
        .collect();
    model.to_saved(&mut sink)
}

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

/// Saved workspaces with each terminal tab's session renumbered by `map` (none: left out, with
/// a pane or workspace it leaves empty); `active` follows its workspace (none if it went).
pub fn renumber(
    saved: &[SavedWorkspace],
    active: Option<usize>,
    map: impl Fn(usize) -> Option<usize>,
) -> (Vec<SavedWorkspace>, Option<usize>) {
    let mut kept = Vec::new();
    let mut kept_active = None;
    for (i, sw) in saved.iter().enumerate() {
        // Each saved pane's new place in reading order, if kept.
        let mut places: Vec<Option<usize>> = Vec::new();
        let mut placed = 0;
        let layout = split_tree::filter_leaves(&sw.layout, &mut |sp: &SavedPane| {
            let mut tabs = Vec::new();
            let mut active = 0;
            for (t, tab) in sp.tabs.iter().enumerate() {
                let tab = match session_of(tab) {
                    Some(session) => match map(session) {
                        Some(session) => saved_terminal(session),
                        None => continue,
                    },
                    None => tab.clone(),
                };
                if t <= sp.active {
                    active = tabs.len();
                }
                tabs.push(tab);
            }
            let pane = (!tabs.is_empty()).then_some(SavedPane { tabs, active });
            places.push(pane.as_ref().map(|_| placed));
            placed += usize::from(pane.is_some());
            pane
        });
        let Some(layout) = layout else { continue };
        if active == Some(i) {
            kept_active = Some(kept.len());
        }
        kept.push(SavedWorkspace {
            layout,
            focused: places.get(sw.focused).copied().flatten().unwrap_or(0),
            ..sw.clone()
        });
    }
    (kept, kept_active)
}

#[cfg(test)]
#[path = "terminal_layout_tests.rs"]
mod tests;
