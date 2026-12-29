//! What the layout's tests share: tab data of each kind, a model's shape. Tests only.

use std::collections::BTreeSet;
use std::path::PathBuf;

use fuxx_workspace::tab::TabData;

use fuxx_terminal_ui::layout::{TerminalData, terminal_of};
use fuxx_text::row_map::FileMode;
use fuxx_workspace::model::{Model, PaneId};

pub fn term(id: u64) -> Box<dyn TabData> {
    TerminalData::boxed(id)
}

pub fn web(url: &str) -> Box<dyn TabData> {
    fuxx_browser_ui::tab::BrowserData::new(Some(url.into())).boxed()
}

pub fn file(path: &str) -> Box<dyn TabData> {
    crate::file_tab::data::FileData::new(PathBuf::from(path), FileMode::Plain).boxed()
}

pub fn agent(conversation: Option<&str>, title: Option<&str>) -> Box<dyn TabData> {
    crate::agent_tab::tab_item::AgentData {
        provider: "claude".into(),
        cwd: PathBuf::from("/w/app"),
        conversation: conversation.map(str::to_string),
        mode: None,
        title: title.map(str::to_string),
        model: None,
        effort: None,
        classic: None,
        account: None,
        handle: None,
        renamed: None,
        worked: None,
    }
    .boxed()
}

pub fn ok(m: &Model) {
    m.check().unwrap_or_else(|e| panic!("{e}"));
}

/// Every terminal any tab shows.
pub fn all_terminals(m: &Model) -> BTreeSet<u64> {
    m.workspaces()
        .iter()
        .flat_map(|w| &w.panes)
        .flat_map(|p| &p.tabs)
        .filter_map(terminal_of)
        .collect()
}

pub fn tab_kinds(m: &Model, pane: PaneId) -> Vec<Box<dyn TabData>> {
    m.pane(pane)
        .unwrap()
        .tabs
        .iter()
        .map(|t| t.data.clone_box())
        .collect()
}

/// Each workspace's terminals by pane in reading order: the shape a migration produced.
pub fn shape(m: &Model) -> Vec<Vec<Vec<Box<dyn TabData>>>> {
    m.workspaces()
        .iter()
        .map(|w| {
            w.layout
                .leaves()
                .into_iter()
                .map(|p| tab_kinds(m, p))
                .collect()
        })
        .collect()
}

pub fn started(n: usize) -> Vec<Option<u64>> {
    (0..n as u64).map(|i| Some(100 + i)).collect()
}
