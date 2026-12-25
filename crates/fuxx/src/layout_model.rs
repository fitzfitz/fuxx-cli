//! Workspaces → panes → tabs (M11b): the sidebar lists workspaces, a workspace is a split layout
//! of panes, a pane holds an ordered row of terminal, browser and (M11g) file tabs. Every rule lives here
//! (new, split, add tab, close-last cascades, move, select, roll-up, pinned order, ⌘1–⌘9, the
//! saved shape and the loader for older files). Pure and GPUI-free, so the rules are unit-tested.

use fuxx_ui::components::list::{self};
use std::collections::HashSet;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use fuxx_ui::theme::tab_color::TabColor;
use fuxx_workspace::model::groups;
use fuxx_workspace::model::split_tree::{self, Axis, Node};
use fuxx_workspace::tab::{SaveSink, TabData, data_as, data_as_mut};

pub use fuxx_base::ids::{PaneId, TabId, WorkspaceId};
pub use fuxx_text::row_map::FileMode;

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

/// The saved-file version that holds workspaces (version 1 held sessions and their layouts).
pub const SAVED_VERSION: u32 = 2;

/// One workspace as saved. Its layout's leaves are the panes themselves, in reading order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedWorkspace {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "fuxx_ui::theme::tab_color::lenient"
    )]
    pub color: Option<TabColor>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placed: Option<Placed>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub home: Option<Placed>,
    pub layout: Node<SavedPane>,
    /// The focused pane, by its place in reading order.
    #[serde(default)]
    pub focused: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedPane {
    pub tabs: Vec<SavedTab>,
    /// The tab it shows, by its place in `tabs`.
    #[serde(default)]
    pub active: usize,
}

/// A saved tab: its kind, then its kind's own fields (Arch 3b; the file reads as before).
pub use fuxx_workspace::tab::SavedTab;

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

    /// A new workspace at `at` in sidebar order (clamped): one pane, one tab; it gets the focus.
    /// None (nothing changes) when only one tab may show `data` and another does (`TabData::unique`: a terminal).
    pub fn new_workspace(&mut self, at: usize, data: Box<dyn TabData>) -> Option<Opened> {
        if self.shown_elsewhere(data.as_ref(), None) {
            return None;
        }
        let workspace = WorkspaceId(self.next());
        let pane = self.new_pane(data);
        let opened = Opened {
            workspace,
            pane: pane.id,
            tab: pane.active,
        };
        let at = at.min(self.workspaces.len());
        self.workspaces.insert(
            at,
            Workspace {
                id: workspace,
                name: None,
                color: None,
                pinned: false,
                placed: None,
                home: None,
                layout: Node::Leaf(pane.id),
                panes: vec![pane],
                focused: opened.pane,
            },
        );
        self.focused = Some(workspace);
        Some(opened)
    }

    /// A new pane with one tab beside `pane`: right of it (`Row`) or under it (`Column`). It
    /// gets the focus. None when `pane` is unknown or `data` may not be shown twice.
    pub fn split(&mut self, pane: PaneId, axis: Axis, data: Box<dyn TabData>) -> Option<Opened> {
        let w = self.index_of_pane(pane)?;
        if self.shown_elsewhere(data.as_ref(), None) {
            return None;
        }
        let new = self.new_pane(data);
        let opened = Opened {
            workspace: self.workspaces[w].id,
            pane: new.id,
            tab: new.active,
        };
        let ws = &mut self.workspaces[w];
        ws.layout.split(pane, new.id, axis);
        ws.panes.push(new);
        ws.focused = opened.pane;
        self.focused = Some(opened.workspace);
        Some(opened)
    }

    /// A new tab at the end of `pane`'s bar; it gets the focus. None as for `split`.
    pub fn add_tab(&mut self, pane: PaneId, data: Box<dyn TabData>) -> Option<Opened> {
        let w = self.index_of_pane(pane)?;
        if self.shown_elsewhere(data.as_ref(), None) {
            return None;
        }
        let tab = TabId(self.next());
        let ws = &mut self.workspaces[w];
        let p = ws.pane_mut(pane)?;
        p.tabs.push(Tab { id: tab, data });
        p.active = tab;
        ws.focused = pane;
        self.focused = Some(ws.id);
        Some(Opened {
            workspace: ws.id,
            pane,
            tab,
        })
    }

    /// Whether `tab` is its pane's preview tab (M11t: drawn in italics).
    pub fn is_preview(&self, tab: TabId) -> bool {
        self.previews.contains(&tab) && self.tab(tab).is_some()
    }

    /// Make new tab `tab` its pane's preview (M11t: a single click's tab).
    pub fn mark_preview(&mut self, tab: TabId) {
        self.previews.push(tab);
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

    /// Keep `tab`: no longer its pane's preview. False when it wasn't one.
    pub fn pin(&mut self, tab: TabId) -> bool {
        let before = self.previews.len();
        self.previews.retain(|&t| t != tab);
        self.previews.len() != before
    }

    /// Show something else in `tab` (a reconnected terminal, a preview tab's next file); returns what it showed. None
    /// when `tab` is unknown or another tab shows `data` and only one may. The caller ends what it showed (the model
    /// only places it).
    pub fn set_data(&mut self, tab: TabId, data: Box<dyn TabData>) -> Option<Box<dyn TabData>> {
        if self.shown_elsewhere(data.as_ref(), Some(tab)) {
            return None;
        }
        let t = self
            .workspaces
            .iter_mut()
            .flat_map(|w| &mut w.panes)
            .flat_map(|p| &mut p.tabs)
            .find(|t| t.id == tab)?;
        Some(std::mem::replace(&mut t.data, data))
    }

    /// Close `tab`. Its pane shows its right-hand neighbour (else its left) if it was showing
    /// it; a pane left with no tab closes (the pane that takes its space gets the focus), and a
    /// workspace left with no pane closes (the next in display order gets the focus, else the
    /// one before).
    pub fn close_tab(&mut self, tab: TabId) -> Option<Closed> {
        let (taken, mut closed) = self.take_tab(tab)?;
        closed.tabs.insert(0, taken);
        Some(closed)
    }

    /// Move `tab` to `index` (clamped) in `pane`'s bar, in the same or another pane; it is shown
    /// and gets the focus. The pane it left closes if it is left empty, as for `close_tab` (the
    /// moved tab is not in `Closed::tabs`). None when either is unknown.
    pub fn move_tab(&mut self, tab: TabId, pane: PaneId, index: usize) -> Option<Closed> {
        let (_, from) = self.locate(tab)?;
        self.index_of_pane(pane)?;
        let closed = if from == pane {
            let p = self.pane_mut(pane)?;
            let at = p.tabs.iter().position(|t| t.id == tab)?;
            let moved = p.tabs.remove(at);
            p.tabs.insert(index.min(p.tabs.len()), moved);
            Closed::default()
        } else {
            // The target isn't the pane the tab leaves, so it outlives any close this causes.
            let (moved, closed) = self.take_tab(tab)?;
            let p = self.pane_mut(pane)?;
            p.tabs.insert(index.min(p.tabs.len()), moved);
            closed
        };
        self.select_tab(tab);
        Some(closed)
    }

    /// Where `tab` dropped at `drop` goes, as `move_tab` takes it: a pane, and an index in its
    /// bar once `tab` is out of it. A bar's gap; a workspace's row: the end of its focused (or
    /// last focused) pane. None when it would land where it is, or either is unknown.
    pub fn drop_place(&self, tab: TabId, drop: TabDrop) -> Option<(PaneId, usize)> {
        let (_, from) = self.locate(tab)?;
        let (pane, gap) = match drop {
            TabDrop::Bar { pane, gap } => (pane, gap),
            TabDrop::Workspace(ws) => {
                let ws = self.workspace(ws)?;
                (ws.focused, ws.pane(ws.focused)?.tabs.len())
            }
        };
        let tabs = &self.pane(pane)?.tabs;
        let gap = gap.min(tabs.len());
        if pane != from {
            return Some((pane, gap));
        }
        // Taking it out shifts the gaps after it one to the left.
        let at = tabs.iter().position(|t| t.id == tab)?;
        let index = if gap > at { gap - 1 } else { gap };
        (index != at).then_some((pane, index))
    }

    /// Show `tab` in its pane and give that pane, and its workspace, the focus.
    pub fn select_tab(&mut self, tab: TabId) -> bool {
        let Some((_, pane)) = self.locate(tab) else {
            return false;
        };
        if let Some(p) = self.pane_mut(pane) {
            p.active = tab;
        }
        self.focus_pane(pane)
    }

    /// Give `pane`, and its workspace, the focus.
    pub fn focus_pane(&mut self, pane: PaneId) -> bool {
        let Some(w) = self.index_of_pane(pane) else {
            return false;
        };
        self.workspaces[w].focused = pane;
        self.focused = Some(self.workspaces[w].id);
        true
    }

    pub fn focus_workspace(&mut self, workspace: WorkspaceId) -> bool {
        let found = self.workspace(workspace).is_some();
        if found {
            self.focused = Some(workspace);
        }
        found
    }

    /// ⌃Tab / ⌃⇧Tab: show the next (or previous) tab of the focused pane, wrapping. None when
    /// it has only one.
    pub fn cycle_tab(&mut self, forward: bool) -> Option<TabId> {
        let p = self.pane_mut(self.focused_pane()?)?;
        let n = p.tabs.len();
        if n < 2 {
            return None;
        }
        let at = p.tabs.iter().position(|t| t.id == p.active)?;
        let next = list::step(Some(at), n, if forward { 1 } else { -1 }, &list::WRAP)?;
        p.active = p.tabs[next].id;
        Some(p.active)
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

    pub fn set_name(&mut self, workspace: WorkspaceId, name: Option<String>) -> bool {
        self.workspace_mut(workspace)
            .map(|w| w.name = name)
            .is_some()
    }

    pub fn set_color(&mut self, workspace: WorkspaceId, color: Option<TabColor>) -> bool {
        self.workspace_mut(workspace)
            .map(|w| w.color = color)
            .is_some()
    }

    /// Where a sidebar drag put a workspace (`Placed`); none: its own group. False when there
    /// is no such workspace.
    /// Remember the folder (or host) workspace `workspace` belongs to.
    pub fn set_home(&mut self, workspace: WorkspaceId, home: Option<Placed>) -> bool {
        self.workspace_mut(workspace)
            .map(|w| w.home = home)
            .is_some()
    }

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

    /// A divider drag: see `Node::set_ratio`.
    pub fn set_ratio(&mut self, workspace: WorkspaceId, path: &[bool], ratio: f32) -> bool {
        self.workspace_mut(workspace)
            .is_some_and(|w| w.layout.set_ratio(path, ratio))
    }

    pub fn equalize(&mut self, workspace: WorkspaceId) -> bool {
        self.workspace_mut(workspace)
            .map(|w| w.layout.equalize())
            .is_some()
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

    /// The model for the file, workspaces in sidebar order, and the focused one's index. Each tab saves as its kind
    /// says, reading and writing `sink`; one its kind leaves out goes, and a pane or workspace left empty by that with
    /// it.
    pub fn to_saved(&self, sink: &mut SaveSink) -> (Vec<SavedWorkspace>, Option<usize>) {
        let mut saved = Vec::new();
        let mut active = None;
        for ws in &self.workspaces {
            let mut kept = Vec::new();
            let layout = split_tree::filter_leaves(&ws.layout, &mut |&id: &PaneId| {
                let pane = ws.pane(id)?;
                let mut tabs = Vec::new();
                let mut shown = 0;
                for t in &pane.tabs {
                    let Some(tab) = SavedTab::from_data(t.data.as_ref(), sink) else {
                        continue;
                    };
                    if t.id == pane.active {
                        shown = tabs.len();
                    }
                    tabs.push(tab);
                }
                (!tabs.is_empty()).then(|| {
                    kept.push(id);
                    SavedPane {
                        tabs,
                        active: shown,
                    }
                })
            });
            let Some(layout) = layout else { continue };
            if self.focused == Some(ws.id) {
                active = Some(saved.len());
            }
            saved.push(SavedWorkspace {
                name: ws.name.clone(),
                color: ws.color,
                pinned: ws.pinned,
                placed: ws.placed.clone(),
                home: ws.home.clone(),
                layout,
                focused: kept.iter().position(|&p| p == ws.focused).unwrap_or(0),
            });
        }
        (saved, active)
    }

    /// The model from a saved file: `load` gives each saved tab's data back, in the file's order. A tab it gives none
    /// for is dropped, then empty panes and workspaces. `active` is the focused workspace's index in `saved`.
    pub fn from_saved(
        saved: &[SavedWorkspace],
        active: Option<usize>,
        load: &mut dyn FnMut(&SavedTab) -> Option<Box<dyn TabData>>,
    ) -> Self {
        let mut m = Model::new();
        let mut focused = None;
        for (i, sw) in saved.iter().enumerate() {
            let mut panes = Vec::new();
            let mut by_place = Vec::new(); // the saved panes in reading order: kept or not
            let layout = split_tree::filter_leaves(&sw.layout, &mut |sp: &SavedPane| {
                let pane = m.restored_pane(sp, load);
                by_place.push(pane.as_ref().map(|p| p.id));
                let id = pane.as_ref().map(|p| p.id);
                panes.extend(pane);
                id
            });
            let Some(layout) = layout else { continue };
            let id = WorkspaceId(m.next());
            let first = layout.leaves()[0];
            m.workspaces.push(Workspace {
                id,
                name: sw.name.clone(),
                color: sw.color,
                pinned: sw.pinned,
                placed: sw.placed.clone(),
                home: sw.home.clone(),
                focused: by_place.get(sw.focused).copied().flatten().unwrap_or(first),
                layout,
                panes,
            });
            if active == Some(i) {
                focused = Some(id);
            }
        }
        m.focused = focused.or_else(|| m.display_order().first().copied());
        m
    }

    /// A workspace of its own at the end for `data` (a restore's session in no saved tab): the focus stays where it is
    /// (it takes it only when nothing has it).
    pub fn append_workspace(&mut self, data: Box<dyn TabData>) -> Option<Opened> {
        let focused = self.focused;
        let opened = self.new_workspace(self.workspaces.len(), data)?;
        self.focused = focused.or(self.focused);
        Some(opened)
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

    /// The next unused id (ids are shared by workspaces, panes and tabs).
    fn next(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id - 1
    }

    /// A pane with one tab showing `data`.
    fn new_pane(&mut self, data: Box<dyn TabData>) -> Pane {
        let id = PaneId(self.next());
        let tab = TabId(self.next());
        Pane {
            id,
            tabs: vec![Tab { id: tab, data }],
            active: tab,
        }
    }

    /// A saved pane's tabs that `load` gives back; none when no tab can come back.
    fn restored_pane(
        &mut self,
        saved: &SavedPane,
        load: &mut dyn FnMut(&SavedTab) -> Option<Box<dyn TabData>>,
    ) -> Option<Pane> {
        let mut tabs = Vec::new();
        let mut active = None;
        for (i, st) in saved.tabs.iter().enumerate() {
            let Some(data) = load(st) else {
                continue;
            };
            let id = TabId(self.next());
            if i == saved.active {
                active = Some(id);
            }
            tabs.push(Tab { id, data });
        }
        let first = tabs.first()?.id;
        Some(Pane {
            id: PaneId(self.next()),
            active: active.unwrap_or(first),
            tabs,
        })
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

    /// Whether a tab other than `except` shows `data`, and only one may (`TabData::unique`).
    fn shown_elsewhere(&self, data: &dyn TabData, except: Option<TabId>) -> bool {
        data.unique()
            && self
                .tabs()
                .any(|t| *t.data == *data && Some(t.id) != except)
    }

    /// Take `tab` out of its pane, closing the pane (and then its workspace) if it is left
    /// empty; the focus moves per `close_tab`.
    fn take_tab(&mut self, tab: TabId) -> Option<(Tab, Closed)> {
        let (_, pane) = self.locate(tab)?;
        // Closed or moved to another pane: no longer a preview.
        self.pin(tab);
        let w = self.index_of_pane(pane)?;
        let mut closed = Closed::default();
        let ws = &mut self.workspaces[w];
        let p = ws.pane_mut(pane)?;
        let at = p.tabs.iter().position(|t| t.id == tab)?;
        let taken = p.tabs.remove(at);
        if let Some(next) = p.tabs.get(at).or_else(|| p.tabs.last()) {
            if p.active == tab {
                p.active = next.id;
            }
            return Some((taken, closed));
        }
        // The pane is empty: it closes.
        ws.panes.retain(|p| p.id != pane);
        closed.panes.push(pane);
        let heir = ws.layout.heir(pane);
        let layout = std::mem::replace(&mut ws.layout, Node::Leaf(pane));
        match layout.remove(pane) {
            Some(rest) => {
                ws.layout = rest;
                if ws.focused == pane {
                    ws.focused = heir.unwrap_or_else(|| ws.layout.leaves()[0]);
                }
            }
            None => {
                closed.workspaces.push(ws.id);
                self.remove_workspace(w);
            }
        }
        Some((taken, closed))
    }

    /// Remove the workspace at `w` in sidebar order; if it was focused, the next in display
    /// order gets the focus, else the one before.
    fn remove_workspace(&mut self, w: usize) -> Workspace {
        let id = self.workspaces[w].id;
        if self.focused == Some(id) {
            let order = self.display_order();
            let at = order.iter().position(|&o| o == id).unwrap_or(0);
            self.focused = order
                .get(at + 1)
                .or_else(|| at.checked_sub(1).and_then(|b| order.get(b)))
                .copied();
        }
        self.workspaces.remove(w)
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
#[path = "layout_model_tests.rs"]
mod tests;
