//! The terminal tab in the layout (Arch 3c): its data (which session it shows, `sN`), how the saved file names it (the
//! session's place in `sessions`), and the layout rules only terminals have, as `TerminalLayout` on the model: every
//! running session is in exactly one tab, and a workspace's ring and group come from its terminals. Pure, so the rules
//! are unit-tested. Must not: hold a view or run a session.

use std::collections::HashMap;

use fuxx_term::status::{Status, urgency};
use fuxx_workspace::model::groups::GroupKey;
use fuxx_workspace::model::split_tree;
use fuxx_workspace::tab::{Fields, SaveSink, SavedTab, TabData, data_as, fields_of};
use serde::{Deserialize, Serialize};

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
    /// terminal's, by `terminal_group`, else its home), as `project` shows it (a worktree's folder in its project's).
    fn shown_group_of(
        &self,
        ws: WorkspaceId,
        terminal_group: impl Fn(u64) -> Option<GroupKey>,
        project: impl Fn(GroupKey) -> GroupKey,
    ) -> Option<GroupKey>;
    /// `group_together` by the groups the sidebar shows (`shown_group_of`), so an agent-only workspace stays in its
    /// home folder's run. True when something moved.
    fn regroup(
        &mut self,
        terminal_group: impl Fn(u64) -> Option<GroupKey>,
        project: impl Fn(GroupKey) -> GroupKey,
    ) -> bool;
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
        project: impl Fn(GroupKey) -> GroupKey,
    ) -> Option<GroupKey> {
        let w = self.workspace(ws)?;
        let terminal = self.terminals(ws).first().and_then(|&t| terminal_group(t));
        shown_group(w.placed.as_ref(), own_group(terminal, w.home.as_ref())).map(project)
    }

    fn regroup(
        &mut self,
        terminal_group: impl Fn(u64) -> Option<GroupKey>,
        project: impl Fn(GroupKey) -> GroupKey,
    ) -> bool {
        let shown: Vec<(WorkspaceId, Option<GroupKey>)> = self
            .workspaces()
            .iter()
            .map(|w| (w.id, self.shown_group_of(w.id, &terminal_group, &project)))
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
#[path = "layout_tests.rs"]
mod tests;
