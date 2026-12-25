//! The sidebar's order: pinned workspaces first, then the rest in their groups; where a drag puts one, and the group it
//! shows in. Must not: say which group a session belongs to (the caller does).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::groups;
use super::{Model, Workspace, WorkspaceId};

/// Where a sidebar drag put a workspace, when not in its own folder's (or host's) group
/// (2026-11-10, your call: "I also cannot drop to outside folder… from folder workspace to
/// another folder workspace").
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Placed {
    /// With the ungrouped rows, above every group.
    Ungrouped,
    /// In this folder's group.
    Folder(PathBuf),
    /// In this SSH host's group.
    Host(String),
}

/// The group a workspace shows in: where it was put (`placed`), else its own (`own`).
pub fn shown_group(
    placed: Option<&Placed>,
    own: Option<groups::GroupKey>,
) -> Option<groups::GroupKey> {
    match placed {
        None => own,
        Some(Placed::Ungrouped) => None,
        Some(Placed::Folder(path)) => Some(groups::GroupKey::Folder(path.clone())),
        Some(Placed::Host(host)) => Some(groups::GroupKey::Host(host.clone())),
    }
}

/// A workspace's own group (the 2026-11-24 chores: "the workspace is out of that folder"): its
/// first terminal's, else the folder (or host) it remembers (`Workspace::home`), so a workspace
/// left with only an agent, browser or file tab stays in its folder.
pub fn own_group(
    terminal: Option<groups::GroupKey>,
    home: Option<&Placed>,
) -> Option<groups::GroupKey> {
    terminal.or_else(|| match home? {
        Placed::Folder(path) => Some(groups::GroupKey::Folder(path.clone())),
        Placed::Host(host) => Some(groups::GroupKey::Host(host.clone())),
        Placed::Ungrouped => None,
    })
}

/// The folder a new tab in a workspace starts in: the shown terminal's, else the workspace's
/// remembered folder.
pub fn new_tab_folder(terminal: Option<PathBuf>, home: Option<&Placed>) -> Option<PathBuf> {
    terminal.or_else(|| match home? {
        Placed::Folder(path) => Some(path.clone()),
        Placed::Host(_) | Placed::Ungrouped => None,
    })
}

/// What a drop into group `target` (none: out of every group) records for a workspace whose
/// own group is `own`: nothing when that is its own group.
pub fn placed_for(
    target: Option<&groups::GroupKey>,
    own: Option<&groups::GroupKey>,
) -> Option<Placed> {
    if target == own {
        return None;
    }
    Some(match target {
        None => Placed::Ungrouped,
        Some(groups::GroupKey::Folder(path)) => Placed::Folder(path.clone()),
        Some(groups::GroupKey::Host(host)) => Placed::Host(host.clone()),
    })
}

impl Model {
    /// The sidebar's order: pinned workspaces first, then the rest, each in sidebar order.
    /// Pinning moves nothing in the sidebar order, so unpinning puts a workspace back.
    pub fn display_order(&self) -> Vec<WorkspaceId> {
        let pinned = self.workspaces.iter().filter(|w| w.pinned);
        let rest = self.workspaces.iter().filter(|w| !w.pinned);
        pinned.chain(rest).map(|w| w.id).collect()
    }

    /// The workspace ⌘`digit` selects.
    pub fn by_shortcut(&self, digit: u8) -> Option<WorkspaceId> {
        if !(1..=9).contains(&digit) {
            return None;
        }
        self.display_order().get(digit as usize - 1).copied()
    }

    /// Move a workspace to `to` in sidebar order. False (no change) when out of range.
    pub fn move_workspace(&mut self, workspace: WorkspaceId, to: usize) -> bool {
        let Some(from) = self.workspaces.iter().position(|w| w.id == workspace) else {
            return false;
        };
        if to >= self.workspaces.len() {
            return false;
        }
        let ws = self.workspaces.remove(from);
        self.workspaces.insert(to, ws);
        true
    }

    /// A sidebar drag: move a workspace to `to` in display order, inside its own run (pinned or
    /// not). False (no change) when `to` is out of range or in the other run.
    pub fn move_workspace_display(&mut self, workspace: WorkspaceId, to: usize) -> bool {
        let Some(&target) = self.display_order().get(to) else {
            return false;
        };
        let pinned = |id| self.workspace(id).map(|w| w.pinned);
        if pinned(workspace) != pinned(target) {
            return false;
        }
        // Within one run, display order is sidebar order: taking the target's sidebar place
        // lands it before the target (moving up) or after it (moving down), as in display order.
        let Some(at) = self.workspaces.iter().position(|w| w.id == target) else {
            return false;
        };
        self.move_workspace(workspace, at)
    }

    /// Remember the folder (or host) workspace `workspace` belongs to.
    pub fn set_home(&mut self, workspace: WorkspaceId, home: Option<Placed>) -> bool {
        self.workspace_mut(workspace)
            .map(|w| w.home = home)
            .is_some()
    }

    /// Where a sidebar drag put a workspace (`Placed`); none: its own group. False when there
    /// is no such workspace.
    pub fn set_placed(&mut self, workspace: WorkspaceId, placed: Option<Placed>) -> bool {
        self.workspace_mut(workspace)
            .map(|w| w.placed = placed)
            .is_some()
    }

    pub fn set_pinned(&mut self, workspace: WorkspaceId, pinned: bool) -> bool {
        self.workspace_mut(workspace)
            .map(|w| w.pinned = pinned)
            .is_some()
    }

    /// Unpin a workspace and put it back with its group (by `group`; the ungrouped ones are one
    /// too): right after the last unpinned workspace of that group, so the groups' order stays;
    /// with none, where it is.
    /// False when there is no such workspace.
    pub fn unpin<K: PartialEq>(
        &mut self,
        workspace: WorkspaceId,
        group: impl Fn(&Workspace) -> Option<K>,
    ) -> bool {
        let Some(w) = self.workspace(workspace) else {
            return false;
        };
        let key = group(w);
        let last = self
            .workspaces
            .iter()
            .rposition(|w| w.id != workspace && !w.pinned && group(w) == key);
        self.set_pinned(workspace, false);
        let Some(last) = last else {
            return true;
        };
        let from = self.workspaces.iter().position(|w| w.id == workspace);
        // Right after it: one place less when it came from before it.
        let to = if from.is_some_and(|f| f < last) {
            last
        } else {
            last + 1
        };
        self.move_workspace(workspace, to);
        true
    }

    /// Keep each group's workspaces in one run, as the sidebar draws them under one header:
    /// ungrouped ones first, then each group where it first appears; otherwise the order stays.
    /// Pinned workspaces keep their places (the sidebar shows them above the groups, in their own
    /// order), so the unpinned ones are grouped in the places left. True when something moved.
    pub fn group_together<K: PartialEq>(
        &mut self,
        group: impl Fn(&Workspace) -> Option<K>,
    ) -> bool {
        // The unpinned workspaces' places, and their groups.
        let places: Vec<usize> = (0..self.workspaces.len())
            .filter(|&i| !self.workspaces[i].pinned)
            .collect();
        let keys: Vec<Option<K>> = places.iter().map(|&i| group(&self.workspaces[i])).collect();
        // Each one's run: 0 for ungrouped, else 1 + where its group first appears.
        let run = |n: usize| match &keys[n] {
            None => 0,
            Some(k) => 1 + keys.iter().position(|q| q.as_ref() == Some(k)).unwrap_or(n),
        };
        let mut sorted: Vec<usize> = (0..keys.len()).collect();
        sorted.sort_by_key(|&n| run(n)); // stable: the order inside a run stays
        let mut order: Vec<usize> = (0..self.workspaces.len()).collect();
        for (&place, &n) in places.iter().zip(&sorted) {
            order[place] = places[n];
        }
        if order.iter().enumerate().all(|(at, &i)| at == i) {
            return false;
        }
        let mut old: Vec<Option<Workspace>> = std::mem::take(&mut self.workspaces)
            .into_iter()
            .map(Some)
            .collect();
        self.workspaces = order.into_iter().filter_map(|i| old[i].take()).collect();
        true
    }
}

#[cfg(test)]
#[path = "order_tests.rs"]
mod tests;
