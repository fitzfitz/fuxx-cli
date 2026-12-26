//! What the layout's tests share: two fake kinds (a seated one, shown by one tab alone, as a terminal is; a made one),
//! which tabs show what, and a save read back.

use std::collections::BTreeSet;

use super::{Model, PaneId, SavedWorkspace, TabId, Workspace, WorkspaceId};
use crate::tab::fake_tests::{FakeData, SeatData, SeatPlaces, load, seat_place};
use crate::tab::{SaveSink, SavedTab, TabData, data_as};

/// A seat's data, by its number: a kind only one tab may show.
pub(super) fn term(id: u64) -> Box<dyn TabData> {
    Box::new(SeatData(id))
}

/// Another kind's data: any number of tabs may show the same.
pub(super) fn web(url: &str) -> Box<dyn TabData> {
    Box::new(FakeData {
        path: url.into(),
        wide: false,
    })
}

pub(super) fn ok(m: &Model) {
    m.check().unwrap_or_else(|e| panic!("{e}"));
}

/// The seat `data` shows, if it's one's.
pub(super) fn terminal_in(data: &dyn TabData) -> Option<u64> {
    data_as::<SeatData>(data).map(|s| s.0)
}

pub(super) fn terminal_of(tab: &super::Tab) -> Option<u64> {
    terminal_in(tab.data.as_ref())
}

/// Every seat any tab shows.
pub(super) fn all_terminals(m: &Model) -> BTreeSet<u64> {
    m.tabs().filter_map(terminal_of).collect()
}

/// A workspace's seats in reading order.
pub(super) fn terminals(m: &Model, ws: WorkspaceId) -> Vec<u64> {
    m.tabs_of(ws)
        .into_iter()
        .filter_map(|t| terminal_of(m.tab(t)?))
        .collect()
}

pub(super) fn terminal_tab(m: &Model, id: u64) -> Option<TabId> {
    m.tabs().find(|t| terminal_of(t) == Some(id)).map(|t| t.id)
}

/// A one-seat workspace's seat.
pub(super) fn one_terminal(w: &Workspace) -> u64 {
    terminal_of(&w.panes[0].tabs[0]).unwrap_or(u64::MAX)
}

pub(super) fn tab_kinds(m: &Model, pane: PaneId) -> Vec<Box<dyn TabData>> {
    let tabs = &m.pane(pane).unwrap().tabs;
    tabs.iter().map(|t| t.data.clone_box()).collect()
}

/// `m` for the file; `place`: where each seat is in it.
pub(super) fn to_saved(
    m: &Model,
    place: impl Fn(u64) -> Option<usize>,
) -> (Vec<SavedWorkspace>, Option<usize>) {
    let mut sink = SaveSink::default();
    sink.slot::<SeatPlaces>().0 = all_terminals(m)
        .into_iter()
        .filter_map(|id| Some((id, place(id)?)))
        .collect();
    m.to_saved(&mut sink)
}

/// The model back from the file; `seats[i]`: the seat at place `i` (none: that tab doesn't come back).
pub(super) fn from_saved(
    saved: &[SavedWorkspace],
    active: Option<usize>,
    seats: &[Option<u64>],
) -> Model {
    Model::from_saved(
        saved,
        active,
        &mut |tab: &SavedTab| match tab.kind.as_str() {
            "seat" => Some(term((*seats.get(seat_place(&tab.data)?)?)?)),
            _ => load(&tab.data),
        },
    )
}

/// Saved through the file shape and back: the same model, ids aside.
pub(super) fn assert_saves_and_loads(m: &Model) {
    let live: Vec<u64> = all_terminals(m).into_iter().collect();
    let place = |id: u64| live.iter().position(|&t| t == id);
    let (saved, active) = to_saved(m, place);
    let seats: Vec<Option<u64>> = live.iter().copied().map(Some).collect();
    let back = from_saved(&saved, active, &seats);
    ok(&back);
    assert_eq!(to_saved(&back, place), (saved, active));
    assert_eq!(all_terminals(&back), all_terminals(m));
}
