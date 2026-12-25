//! A file tab's data in the layout (Arch 3b): its file, how it shows it, and the two hand choices kept with it
//! (Preview, side by side); and the layout rules only file tabs have (one tab per file in a pane, the pane's preview
//! tab, the mode), as `FileLayout` on the model. Must not: hold the view or read the file.

use std::path::PathBuf;

use fuxx_workspace::tab::{SaveSink, TabData, data_as, data_as_mut};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::FileTab;
use crate::layout_model::{FileMode, Model, Opened, PaneId, TabId, TabKind};
use fuxx_workspace::tab::TabItem;

/// What a file tab shows, as the layout keeps and the file saves it (`path`, `mode`, then the two choices, each
/// written only when on, so older files read as before).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileData {
    pub path: PathBuf,
    #[serde(default)]
    pub mode: FileMode,
    /// M11ac: a Markdown file shown rendered (its Preview on).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub preview: bool,
    /// M11ah: a diff shown side by side.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub side_by_side: bool,
}

impl FileData {
    pub fn new(path: PathBuf, mode: FileMode) -> Self {
        Self {
            path,
            mode,
            preview: false,
            side_by_side: false,
        }
    }

    /// The layout's kind for a file tab showing this.
    pub fn kind(self) -> TabKind {
        TabKind::Item(Box::new(self))
    }
}

impl TabData for FileData {
    fn kind(&self) -> &'static str {
        FileTab::KIND
    }

    fn save(&self, _sink: &mut SaveSink) -> Map<String, Value> {
        match serde_json::to_value(self) {
            Ok(Value::Object(map)) => map,
            _ => Map::new(),
        }
    }

    fn clone_box(&self) -> Box<dyn TabData> {
        Box::new(self.clone())
    }

    fn eq_dyn(&self, other: &dyn TabData) -> bool {
        data_as::<Self>(other) == Some(self)
    }
}

/// A file tab's data from its saved fields (a missing mode: Plain; missing choices: off).
pub fn load(map: &Map<String, Value>) -> Option<Box<dyn TabData>> {
    let data: FileData = serde_json::from_value(Value::Object(map.clone())).ok()?;
    Some(Box::new(data))
}

/// The file `kind` shows, if it's a file tab's.
pub fn file_of(kind: &TabKind) -> Option<&FileData> {
    match kind {
        TabKind::Item(data) => data_as::<FileData>(data.as_ref()),
        _ => None,
    }
}

/// The rules only file tabs have, on the layout.
pub trait FileLayout {
    /// Open file `path` in `pane` in `mode`: the pane's tab that already shows it (in either mode), now in `mode`,
    /// else a new tab at the end of its bar. Either way it is shown and gets the focus. None when `pane` is unknown.
    fn open_file(&mut self, pane: PaneId, path: PathBuf, mode: FileMode) -> Option<Opened>;
    /// Preview file `path` in `pane` in `mode` (M11t: a single click): the pane's tab that already shows it is
    /// selected (a kept one stays kept); else the pane's preview tab shows it instead; else a new tab at the end of its
    /// bar becomes the pane's preview. None when `pane` is unknown.
    fn preview_file(&mut self, pane: PaneId, path: PathBuf, mode: FileMode) -> Option<Opened>;
    /// Show file tab `tab` in `mode`. False when `tab` is unknown, not a file tab, or already in `mode`.
    fn set_file_mode(&mut self, tab: TabId, mode: FileMode) -> bool;
    /// Whether file tab `tab` shows its Markdown rendered (M11ac: its Preview on).
    #[cfg(test)]
    fn md_preview(&self, tab: TabId) -> bool;
    /// Turn file tab `tab`'s Markdown Preview on or off. False when `tab` is unknown, not a file tab, or already so.
    fn set_md_preview(&mut self, tab: TabId, on: bool) -> bool;
    /// M11ah: whether file tab `tab` shows its diff side by side.
    fn side_by_side(&self, tab: TabId) -> bool;
    /// M11ah: turn file tab `tab`'s side by side on or off. False when `tab` is unknown, not a file tab, or already so.
    fn set_side_by_side(&mut self, tab: TabId, on: bool) -> bool;
}

/// File tab `tab`'s data, to change.
fn file_mut(model: &mut Model, tab: TabId) -> Option<&mut FileData> {
    data_as_mut::<FileData>(model.data_mut(tab)?)
}

/// File tab `tab`'s data.
fn file(model: &Model, tab: TabId) -> Option<&FileData> {
    file_of(&model.tab(tab)?.kind)
}

/// The tab of `pane` showing `path`, if one does.
fn showing(model: &Model, pane: PaneId, path: &std::path::Path) -> Option<TabId> {
    let tabs = &model.pane(pane)?.tabs;
    tabs.iter()
        .find(|t| file_of(&t.kind).is_some_and(|f| f.path == path))
        .map(|t| t.id)
}

impl FileLayout for Model {
    fn open_file(&mut self, pane: PaneId, path: PathBuf, mode: FileMode) -> Option<Opened> {
        let workspace = self.locate_pane(pane)?;
        let Some(tab) = showing(self, pane, &path) else {
            return self.add_tab(pane, FileData::new(path, mode).kind());
        };
        // Opened for good (a double click on what a single click previewed): kept.
        self.pin(tab);
        self.set_file_mode(tab, mode);
        self.select_tab(tab);
        Some(Opened {
            workspace,
            pane,
            tab,
        })
    }

    fn preview_file(&mut self, pane: PaneId, path: PathBuf, mode: FileMode) -> Option<Opened> {
        let workspace = self.locate_pane(pane)?;
        let preview = self
            .pane(pane)?
            .tabs
            .iter()
            .map(|t| t.id)
            .find(|&id| self.is_preview(id));
        let tab = match (showing(self, pane, &path), preview) {
            (Some(tab), _) => {
                self.set_file_mode(tab, mode);
                tab
            }
            (None, Some(tab)) => {
                // Another file in the preview tab: shown as source (M11ac); side by side stays as it was.
                let side_by_side = self.side_by_side(tab);
                let data = FileData {
                    side_by_side,
                    ..FileData::new(path, mode)
                };
                self.replace_data(tab, Box::new(data))?;
                tab
            }
            (None, None) => {
                let opened = self.add_tab(pane, FileData::new(path, mode).kind())?;
                self.mark_preview(opened.tab);
                return Some(opened);
            }
        };
        self.select_tab(tab);
        Some(Opened {
            workspace,
            pane,
            tab,
        })
    }

    fn set_file_mode(&mut self, tab: TabId, mode: FileMode) -> bool {
        match file_mut(self, tab) {
            Some(f) if f.mode != mode => {
                f.mode = mode;
                true
            }
            _ => false,
        }
    }

    #[cfg(test)]
    fn md_preview(&self, tab: TabId) -> bool {
        file(self, tab).is_some_and(|f| f.preview)
    }

    fn set_md_preview(&mut self, tab: TabId, on: bool) -> bool {
        match file_mut(self, tab) {
            Some(f) if f.preview != on => {
                f.preview = on;
                true
            }
            _ => false,
        }
    }

    fn side_by_side(&self, tab: TabId) -> bool {
        file(self, tab).is_some_and(|f| f.side_by_side)
    }

    fn set_side_by_side(&mut self, tab: TabId, on: bool) -> bool {
        match file_mut(self, tab) {
            Some(f) if f.side_by_side != on => {
                f.side_by_side = on;
                true
            }
            _ => false,
        }
    }
}
