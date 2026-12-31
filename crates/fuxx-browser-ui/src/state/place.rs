//! Where a browser goes in a workspace: its browser tab, a new split, or beside one that is there. Must not: make a page.

use fuxx_workspace::model::{Model, PaneId, TabId, WorkspaceId};

use crate::tab::{BrowserData, is_browser};

/// Where a browser goes for a workspace: its browser tab, or a new one split to the right of a
/// pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserPlace {
    Reuse(TabId),
    Split(PaneId),
}

/// Where a browser goes in workspace `ws` for something in `pane`: the workspace's most recently
/// used browser tab (`used`: higher is more recent; a tie goes to the first in reading order),
/// else a new one split to the right of `pane`.
pub fn browser_place(
    model: &Model,
    ws: WorkspaceId,
    pane: PaneId,
    used: impl Fn(TabId) -> u64,
) -> BrowserPlace {
    let mut best: Option<(TabId, u64)> = None;
    for tab in model.tabs_of(ws) {
        if !model.tab(tab).is_some_and(|t| is_browser(t.data.as_ref())) {
            continue;
        }
        let u = used(tab);
        if best.is_none_or(|(_, b)| u > b) {
            best = Some((tab, u));
        }
    }
    match best {
        Some((tab, _)) => BrowserPlace::Reuse(tab),
        None => BrowserPlace::Split(pane),
    }
}

/// A browser tab with `data` at the end of the pane `beside` is in. Nobody asked to see it: what each pane shows, and where
/// the person is, stay as they were. None when `beside` is gone.
pub fn add_beside(model: &mut Model, beside: TabId, data: BrowserData) -> Option<TabId> {
    let (ws, pane) = model.locate(beside)?;
    let before = model.focused_tab();
    let shown = model.pane(pane)?.active;
    let ws_focus = model.workspace(ws)?.focused;
    let opened = model.add_tab(pane, data.boxed())?;
    model.select_tab(shown);
    model.focus_pane(ws_focus);
    if let Some(before) = before {
        model.select_tab(before);
    }
    Some(opened.tab)
}

#[cfg(test)]
#[path = "place_tests.rs"]
mod tests;
