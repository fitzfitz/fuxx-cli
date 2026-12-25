//! The shell's layout (M11b, here since Arch 3c): the sidebar lists workspaces, a workspace is a split layout of panes, a
//! pane holds an ordered row of tabs, each its kind's own data (`TabData`). `Model` holds them, and every rule is one of
//! its methods: here its types, reading it and checking it; `ops` opens, closes, moves and selects; `order` pins, groups
//! and orders the sidebar; `saved` writes and reads the file's shape. Beside it the split tree the panes sit in, the gaps
//! a drag opens, and the sidebar's groups. Pure, so every rule is unit-tested. Must not: use GPUI, or name a feature (a
//! tab kind, a session).

pub mod drag_gap;
pub mod groups;
mod ops;
mod order;
mod saved;
pub mod split_tree;

use std::collections::HashSet;

use fuxx_ui::theme::tab_color::TabColor;

use crate::tab::{TabData, data_as, data_as_mut};
use split_tree::Node;

pub use fuxx_base::ids::{PaneId, TabId, WorkspaceId};
pub use order::{Placed, new_tab_folder, own_group, placed_for, shown_group};
pub use saved::{SAVED_VERSION, SavedPane, SavedWorkspace};

#[derive(Clone, Debug)]
pub struct Tab {
    pub id: TabId,
    /// What it shows, its kind's own (Arch 3b).
    pub data: Box<dyn TabData>,
}

// By hand: the derive would move the boxed data out of the reference.
impl PartialEq for Tab {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && *self.data == *other.data
    }
}

impl Eq for Tab {}

/// One pane: its tabs in tab-bar order (never empty) and the one it shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Pane {
    pub id: PaneId,
    pub tabs: Vec<Tab>,
    pub active: TabId,
}

/// One sidebar row: a split layout of panes (never empty) and the pane with the keyboard.
#[derive(Clone, Debug, PartialEq)]
pub struct Workspace {
    pub id: WorkspaceId,
    /// Your name for it; none: the caller names it after its first terminal.
    pub name: Option<String>,
    pub color: Option<TabColor>,
    pub pinned: bool,
    /// Where a sidebar drag put it: none, its own folder's (or host's) group; else out of every
    /// group, or in another one (2026-11-10, your call).
    pub placed: Option<Placed>,
    /// The folder (or host) it was made in, remembered whatever tabs it holds (the 2026-11-24
    /// chores); none from a save older than it (its terminal says then).
    pub home: Option<Placed>,
    pub layout: Node<PaneId>,
    /// In no particular order; the layout's reading order is the panes' order.
    pub panes: Vec<Pane>,
    pub focused: PaneId,
}

/// Where a new tab went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Opened {
    pub workspace: WorkspaceId,
    pub pane: PaneId,
    pub tab: TabId,
}

/// What an op ended, so the caller can drop the views: the tabs (with what they showed), and
/// the panes and workspaces that closed because they were left empty.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Closed {
    pub tabs: Vec<Tab>,
    pub panes: Vec<PaneId>,
    pub workspaces: Vec<WorkspaceId>,
}

/// Where a dragged tab is dropped (M11b Task 7): in a pane's tab bar, at a gap between its tabs
/// (0: before the first; the bar's length: after the last), or on a workspace's sidebar row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabDrop {
    Bar { pane: PaneId, gap: usize },
    Workspace(WorkspaceId),
}

/// The workspaces in sidebar order, which one is focused, and the next id to hand out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model {
    workspaces: Vec<Workspace>,
    focused: Option<WorkspaceId>,
    next_id: u64,
    /// The panes' preview tabs (M11t): at most one per pane, a file tab a single click shows
    /// and the next single click shows another file in. Not saved.
    previews: Vec<TabId>,
}

impl Model {
    pub fn new() -> Self {
        Self::default()
    }

    /// In sidebar order (pinned ones are not moved up here; see `display_order`).
    pub fn workspaces(&self) -> &[Workspace] {
        &self.workspaces
    }

    pub fn workspace(&self, id: WorkspaceId) -> Option<&Workspace> {
        self.workspaces.iter().find(|w| w.id == id)
    }

    pub fn pane(&self, id: PaneId) -> Option<&Pane> {
        self.panes().find(|p| p.id == id)
    }

    pub fn tab(&self, id: TabId) -> Option<&Tab> {
        self.tabs().find(|t| t.id == id)
    }

    /// Every tab: workspaces in sidebar order, each one's panes in no particular order, tabs in tab-bar order.
    pub fn tabs(&self) -> impl Iterator<Item = &Tab> {
        self.panes().flat_map(|p| &p.tabs)
    }

    /// The workspace and pane that hold `tab`.
    pub fn locate(&self, tab: TabId) -> Option<(WorkspaceId, PaneId)> {
        self.workspaces.iter().find_map(|w| {
            w.panes
                .iter()
                .find(|p| p.tabs.iter().any(|t| t.id == tab))
                .map(|p| (w.id, p.id))
        })
    }

    /// Every tab of a workspace, browser and file tabs too: panes in reading order, tabs in tab-bar
    /// order.
    pub fn tabs_of(&self, workspace: WorkspaceId) -> Vec<TabId> {
        let Some(w) = self.workspace(workspace) else {
            return Vec::new();
        };
        w.layout
            .leaves()
            .into_iter()
            .filter_map(|id| w.pane(id))
            .flat_map(|p| p.tabs.iter().map(|t| t.id))
            .collect()
    }

    pub fn focused_workspace(&self) -> Option<WorkspaceId> {
        self.focused
    }

    /// The focused workspace's focused pane.
    pub fn focused_pane(&self) -> Option<PaneId> {
        self.focused
            .and_then(|id| self.workspace(id))
            .map(|w| w.focused)
    }

    /// The tab the focused pane shows.
    pub fn focused_tab(&self) -> Option<TabId> {
        self.focused_pane()
            .and_then(|id| self.pane(id))
            .map(|p| p.active)
    }

    /// Whether `tab` is its pane's preview tab (M11t: drawn in italics).
    pub fn is_preview(&self, tab: TabId) -> bool {
        self.previews.contains(&tab) && self.tab(tab).is_some()
    }

    /// The workspace that holds `pane`.
    pub fn locate_pane(&self, pane: PaneId) -> Option<WorkspaceId> {
        Some(self.workspaces[self.index_of_pane(pane)?].id)
    }

    /// Tab `tab`'s data as kind type `T`'s, if it's a registry tab of that kind.
    pub fn data_of<T: TabData>(&self, tab: TabId) -> Option<&T> {
        data_as::<T>(self.tab(tab)?.data.as_ref())
    }

    /// Tab `tab`'s data as kind type `T`'s, to change in place, if it's a registry tab of that kind.
    pub fn data_of_mut<T: TabData>(&mut self, tab: TabId) -> Option<&mut T> {
        data_as_mut::<T>(self.data_mut(tab)?)
    }

    /// Tab `tab`'s registry data (Arch 3b), to change in place.
    pub fn data_mut(&mut self, tab: TabId) -> Option<&mut dyn TabData> {
        let t = self
            .workspaces
            .iter_mut()
            .flat_map(|w| &mut w.panes)
            .flat_map(|p| &mut p.tabs)
            .find(|t| t.id == tab)?;
        Some(t.data.as_mut())
    }

    /// Every tab's data, to change in place.
    pub fn all_data_mut(&mut self) -> impl Iterator<Item = &mut dyn TabData> {
        self.workspaces
            .iter_mut()
            .flat_map(|w| &mut w.panes)
            .flat_map(|p| &mut p.tabs)
            .map(|t| t.data.as_mut())
    }

    /// Every rule the ops keep; the first one broken, if any.
    pub fn check(&self) -> Result<(), String> {
        let mut ids = HashSet::new();
        let mut only: Vec<&dyn TabData> = Vec::new(); // what one tab alone may show
        let mut fresh = |id: u64, what: &str| {
            if id >= self.next_id {
                Err(format!("{what} {id} was never handed out"))
            } else if !ids.insert(id) {
                Err(format!("{what} {id}: the id is used twice"))
            } else {
                Ok(())
            }
        };
        for ws in &self.workspaces {
            fresh(ws.id.0, "workspace")?;
            let leaves = ws.layout.leaves();
            let mut placed: Vec<PaneId> = ws.panes.iter().map(|p| p.id).collect();
            let mut in_layout = leaves.clone();
            placed.sort();
            in_layout.sort();
            if placed != in_layout {
                return Err(format!(
                    "workspace {:?}: layout {leaves:?} vs panes {placed:?}",
                    ws.id
                ));
            }
            if !ratios_in_range(&ws.layout) {
                return Err(format!("workspace {:?}: a ratio out of range", ws.id));
            }
            if !leaves.contains(&ws.focused) {
                return Err(format!("workspace {:?}: focuses a pane it hasn't", ws.id));
            }
            for p in &ws.panes {
                fresh(p.id.0, "pane")?;
                if !p.tabs.iter().any(|t| t.id == p.active) {
                    return Err(format!("pane {:?}: shows a tab it hasn't", p.id));
                }
                for t in &p.tabs {
                    fresh(t.id.0, "tab")?;
                    if t.data.unique() {
                        if only.contains(&t.data.as_ref()) {
                            return Err(format!("{:?} is in two tabs", t.data));
                        }
                        only.push(t.data.as_ref());
                    }
                }
            }
        }
        match self.focused {
            None if self.workspaces.is_empty() => Ok(()),
            None => Err("no workspace is focused".into()),
            Some(id) if self.workspace(id).is_some() => Ok(()),
            Some(id) => Err(format!("the focused workspace {id:?} is gone")),
        }
    }

    fn panes(&self) -> impl Iterator<Item = &Pane> {
        self.workspaces.iter().flat_map(|w| &w.panes)
    }

    fn workspace_mut(&mut self, id: WorkspaceId) -> Option<&mut Workspace> {
        self.workspaces.iter_mut().find(|w| w.id == id)
    }

    fn pane_mut(&mut self, id: PaneId) -> Option<&mut Pane> {
        self.workspaces
            .iter_mut()
            .flat_map(|w| &mut w.panes)
            .find(|p| p.id == id)
    }

    fn index_of_pane(&self, pane: PaneId) -> Option<usize> {
        self.workspaces
            .iter()
            .position(|w| w.panes.iter().any(|p| p.id == pane))
    }
}

impl Workspace {
    pub fn pane(&self, id: PaneId) -> Option<&Pane> {
        self.panes.iter().find(|p| p.id == id)
    }

    fn pane_mut(&mut self, id: PaneId) -> Option<&mut Pane> {
        self.panes.iter_mut().find(|p| p.id == id)
    }
}

fn ratios_in_range<T>(node: &Node<T>) -> bool {
    match node {
        Node::Leaf(_) => true,
        Node::Split {
            ratio,
            first,
            second,
            ..
        } => {
            (split_tree::MIN_RATIO..=split_tree::MAX_RATIO).contains(ratio)
                && ratios_in_range(first)
                && ratios_in_range(second)
        }
    }
}

#[cfg(test)]
#[path = "kit_tests.rs"]
mod kit_tests;
#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
