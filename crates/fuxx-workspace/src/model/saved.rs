//! The layout in the saved file (version 2): workspaces, their panes and tabs, and the model from it. Each tab saves and
//! loads as its kind says. Must not: read a file, or know what a kind's fields mean.

use fuxx_ui::theme::tab_color::TabColor;
use serde::{Deserialize, Serialize};

use super::order::Placed;
use super::split_tree::{self, Node};
use super::{Model, Pane, PaneId, Tab, TabId, Workspace, WorkspaceId};
use crate::tab::{SaveSink, SavedTab, TabData};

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

impl Model {
    /// The model for the file, workspaces in sidebar order, and the focused one's index. Each tab saves as its kind
    /// says, reading and writing `sink`; one its kind leaves out goes, and a pane or workspace left empty by that with
    /// it (the focused one: the one before it is focused, else the first).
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
            if self.focused == Some(ws.id) {
                let left_out = usize::from(layout.is_none());
                active = Some(saved.len().saturating_sub(left_out));
            }
            let Some(layout) = layout else { continue };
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
        let active = active.filter(|_| !saved.is_empty());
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
}

#[cfg(test)]
#[path = "saved_tests.rs"]
mod tests;
