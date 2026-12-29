//! Where the New Tab page is in the layout: one per pane, what a pick opened takes its place, Escape goes back. Pure over
//! the model. Must not: open anything, or know a window.

use fuxx_workspace::model::{Model, PaneId, TabId};

use super::tab_item::{NewTabData, Origin};

/// `pane`'s New Tab page: the one it shows, else the first in its bar.
pub fn page_in(model: &Model, pane: PaneId) -> Option<TabId> {
    let pane = model.pane(pane)?;
    let is_page = |tab: &TabId| model.data_of::<NewTabData>(*tab).is_some();
    let bar = pane.tabs.iter().map(|t| t.id);
    std::iter::once(pane.active).chain(bar).find(is_page)
}

/// The page is used from another tab now: `origin` is where it starts from.
pub fn retarget(model: &mut Model, page: TabId, origin: Origin) -> bool {
    let data = model.data_of_mut::<NewTabData>(page);
    data.map(|data| data.origin = origin).is_some()
}

/// Something was picked on `page` and is opening. False: something already is (or the page is gone), so not again.
pub fn begin(model: &mut Model, page: TabId) -> bool {
    let data = model.data_of_mut::<NewTabData>(page);
    data.is_some_and(|data| !std::mem::replace(&mut data.opening, true))
}

/// What was opening on `page` didn't: it takes picks again.
pub fn give_back(model: &mut Model, page: TabId) {
    if let Some(data) = model.data_of_mut::<NewTabData>(page) {
        data.opening = false;
    }
}

/// `opened` takes `page`'s place, where the page is now, and the page goes. Not `fresh` (it was open before the pick): it
/// stays where it is. False: the page is gone already, `opened` stays where it opened; or `opened` is (closed since the page
/// listed it), and the page takes picks again.
pub fn take(model: &mut Model, page: TabId, opened: TabId, fresh: bool) -> bool {
    let Some((_, pane)) = model.locate(page) else {
        return false;
    };
    if model.locate(opened).is_none() {
        give_back(model, page);
        return false;
    }
    if fresh {
        // As `move_tab` counts: with `opened` out of the bar.
        let bar = model.pane(pane).map(|p| p.tabs.as_slice());
        let mut others = bar.unwrap_or_default().iter().filter(|t| t.id != opened);
        let at = others.position(|t| t.id == page).unwrap_or(0);
        model.move_tab(opened, pane, at);
    }
    model.close_tab(page);
    // Closing the page may have closed its pane, which gives a neighbour the focus.
    model.select_tab(opened);
    true
}

/// Escape on `page`: the tab you came from shows, if it is still open, and the page goes. False: it is its pane's only tab
/// and stays (closing it would close the pane, or the window).
pub fn back(model: &mut Model, page: TabId) -> bool {
    let Some((_, pane)) = model.locate(page) else {
        return false;
    };
    if model.pane(pane).is_none_or(|p| p.tabs.len() < 2) {
        return false;
    }
    let from = model.data_of::<NewTabData>(page).and_then(|d| d.origin.tab);
    if let Some(from) = from {
        model.select_tab(from);
    }
    model.close_tab(page);
    true
}

#[cfg(test)]
#[path = "place_tests.rs"]
mod tests;
