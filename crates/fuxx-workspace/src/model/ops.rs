//! Opening, closing, moving and selecting tabs, panes and workspaces: who gets the focus and the space when one goes, and
//! a pane's preview tab. Must not: end what a tab shows (the caller does, by what comes back).

use fuxx_ui::components::list;
use fuxx_ui::theme::tab_color::TabColor;

use super::split_tree::{Axis, Node};
use super::{Closed, Model, Opened, Pane, PaneId, Tab, TabDrop, TabId, Workspace, WorkspaceId};
use crate::tab::TabData;

impl Model {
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

    /// A workspace of its own at the end for `data` (a restore's session in no saved tab): the focus stays where it is
    /// (it takes it only when nothing has it).
    pub fn append_workspace(&mut self, data: Box<dyn TabData>) -> Option<Opened> {
        let focused = self.focused;
        let opened = self.new_workspace(self.workspaces.len(), data)?;
        self.focused = focused.or(self.focused);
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

    /// Make new tab `tab` its pane's preview (M11t: a single click's tab).
    pub fn mark_preview(&mut self, tab: TabId) {
        self.previews.push(tab);
    }

    /// Keep `tab`: no longer its pane's preview. False when it wasn't one.
    pub fn pin(&mut self, tab: TabId) -> bool {
        let before = self.previews.len();
        self.previews.retain(|&t| t != tab);
        self.previews.len() != before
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

    /// The next unused id (ids are shared by workspaces, panes and tabs).
    pub(super) fn next(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id - 1
    }

    /// A pane with one tab showing `data`.
    pub(super) fn new_pane(&mut self, data: Box<dyn TabData>) -> Pane {
        let id = PaneId(self.next());
        let tab = TabId(self.next());
        Pane {
            id,
            tabs: vec![Tab { id: tab, data }],
            active: tab,
        }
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

#[cfg(test)]
#[path = "ops_tests.rs"]
mod tests;
