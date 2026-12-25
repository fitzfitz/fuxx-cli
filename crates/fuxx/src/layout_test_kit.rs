//! What the layout's tests share: tab data of each kind, a model's shape, and a save read back. Tests only.

use std::collections::BTreeSet;
use std::path::PathBuf;

use fuxx_workspace::tab::TabData;

use crate::layout_model::{FileMode, Model, PaneId, Workspace};
use crate::terminal_layout::{self, TerminalData, terminal_of};

pub fn term(id: u64) -> Box<dyn TabData> {
    TerminalData::boxed(id)
}

pub fn web(url: &str) -> Box<dyn TabData> {
    crate::browser_tab_item::BrowserData::new(Some(url.into())).boxed()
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

/// Saved through the file shape and back: the same model, ids aside.
pub fn assert_saves_and_loads(m: &Model) {
    let live: Vec<u64> = all_terminals(m).into_iter().collect();
    let session = |id: u64| live.iter().position(|&t| t == id);
    let (saved, active) = terminal_layout::to_saved(m, session);
    let terminals: Vec<Option<u64>> = live.iter().copied().map(Some).collect();
    let back = terminal_layout::from_saved(&saved, active, &terminals);
    ok(&back);
    assert_eq!(terminal_layout::to_saved(&back, session), (saved, active));
    assert_eq!(all_terminals(&back), all_terminals(m));
}

pub fn started(n: usize) -> Vec<Option<u64>> {
    (0..n as u64).map(|i| Some(100 + i)).collect()
}

/// A one-terminal workspace's terminal.
pub fn one_terminal(w: &Workspace) -> u64 {
    terminal_of(&w.panes[0].tabs[0]).unwrap_or(u64::MAX)
}
