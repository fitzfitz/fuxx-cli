//! Tests for the layout model.

use std::collections::BTreeSet;

use super::*;
use crate::layout_test_kit::*;
use crate::terminal_layout::{TerminalLayout, terminal_in, terminal_of};
use fuxx_workspace::model::groups;

#[test]
fn a_new_workspace_is_one_pane_with_one_tab_and_takes_the_focus() {
    let mut m = Model::new();
    assert_eq!(m.focused_workspace(), None);
    let a = m.new_workspace(0, term(1)).unwrap();
    let b = m.new_workspace(0, term(2)).unwrap(); // at the top
    ok(&m);
    let ws = m.workspace(b.workspace).unwrap();
    assert_eq!(ws.layout, Node::Leaf(b.pane));
    assert_eq!(tab_kinds(&m, b.pane), [term(2)]);
    assert_eq!(m.focused_workspace(), Some(b.workspace));
    assert_eq!(m.focused_pane(), Some(b.pane));
    assert_eq!(m.focused_tab(), Some(b.tab));
    assert_eq!(
        m.workspaces().iter().map(|w| w.id).collect::<Vec<_>>(),
        [b.workspace, a.workspace]
    );
    // Past the end: clamped to the end.
    let c = m.new_workspace(99, web("https://a.test")).unwrap();
    assert_eq!(m.workspaces().last().unwrap().id, c.workspace);
    // Ids are never handed out twice.
    let ids = [
        a.workspace.0,
        a.pane.0,
        a.tab.0,
        b.workspace.0,
        b.pane.0,
        b.tab.0,
    ];
    assert_eq!(ids.iter().collect::<BTreeSet<_>>().len(), ids.len());
    ok(&m);
}

#[test]
fn a_terminal_is_shown_by_one_tab_only() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    assert_eq!(m.new_workspace(0, term(1)), None);
    assert_eq!(m.split(a.pane, Axis::Row, term(1)), None);
    assert_eq!(m.add_tab(a.pane, term(1)), None);
    let b = m.add_tab(a.pane, term(2)).unwrap();
    assert_eq!(m.set_data(b.tab, term(1)), None);
    assert_eq!(m.workspaces().len(), 1);
    assert_eq!(tab_kinds(&m, a.pane), [term(1), term(2)]);
    // A tab may take a new terminal (an SSH reconnect) or keep its own.
    assert_eq!(m.set_data(b.tab, term(2)), Some(term(2)));
    assert_eq!(m.set_data(b.tab, term(9)), Some(term(2)));
    assert_eq!(m.terminal_tab(9), Some(b.tab));
    assert_eq!(m.terminal_tab(2), None);
    assert_eq!(m.set_data(TabId(999), term(5)), None);
    ok(&m);
}

#[test]
fn split_puts_a_new_pane_with_one_tab_beside_the_pane() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    let right = m.split(a.pane, Axis::Row, term(2)).unwrap();
    let below = m
        .split(a.pane, Axis::Column, web("http://localhost:3000"))
        .unwrap();
    ok(&m);
    assert_eq!(right.workspace, a.workspace);
    let ws = m.workspace(a.workspace).unwrap();
    // (1 over browser) | 2
    assert_eq!(ws.layout.leaves(), [a.pane, below.pane, right.pane]);
    assert_eq!(tab_kinds(&m, below.pane), [web("http://localhost:3000")]);
    assert_eq!(m.focused_pane(), Some(below.pane));
    assert_eq!(m.focused_tab(), Some(below.tab));
    assert_eq!(m.terminals(a.workspace), [1, 2]);
    assert_eq!(m.split(PaneId(999), Axis::Row, term(3)), None);
}

#[test]
fn a_split_in_another_workspace_moves_the_focus_there() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    let b = m.new_workspace(1, term(2)).unwrap();
    assert_eq!(m.focused_workspace(), Some(b.workspace));
    let c = m.split(a.pane, Axis::Row, term(3)).unwrap();
    assert_eq!(m.focused_workspace(), Some(a.workspace));
    assert_eq!(m.focused_pane(), Some(c.pane));
    ok(&m);
}

#[test]
fn add_tab_appends_to_the_bar_and_shows_it() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    let b = m.add_tab(a.pane, web("https://b.test")).unwrap();
    let c = m.add_tab(a.pane, term(3)).unwrap();
    ok(&m);
    assert_eq!((b.pane, c.pane), (a.pane, a.pane));
    assert_eq!(
        tab_kinds(&m, a.pane),
        [term(1), web("https://b.test"), term(3)]
    );
    assert_eq!(m.pane(a.pane).unwrap().active, c.tab);
    assert_eq!(m.locate(b.tab), Some((a.workspace, a.pane)));
    assert_eq!(m.add_tab(PaneId(999), term(4)), None);
}

#[test]
fn closing_the_shown_tab_shows_its_right_neighbour_else_its_left() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    let b = m.add_tab(a.pane, term(2)).unwrap();
    let c = m.add_tab(a.pane, term(3)).unwrap();
    assert!(m.select_tab(b.tab));
    let closed = m.close_tab(b.tab).unwrap();
    assert_eq!(
        closed,
        Closed {
            tabs: vec![Tab {
                id: b.tab,
                data: term(2)
            }],
            ..Closed::default()
        }
    );
    assert_eq!(m.pane(a.pane).unwrap().active, c.tab);
    m.close_tab(c.tab).unwrap();
    assert_eq!(m.pane(a.pane).unwrap().active, a.tab);
    // Closing a tab that isn't shown leaves the shown one.
    let d = m.add_tab(a.pane, term(4)).unwrap();
    m.close_tab(a.tab).unwrap();
    assert_eq!(m.pane(a.pane).unwrap().active, d.tab);
    assert_eq!(m.close_tab(a.tab), None);
    ok(&m);
}

#[test]
fn closing_a_pane_s_last_tab_closes_the_pane() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    let b = m.split(a.pane, Axis::Row, term(2)).unwrap();
    let c = m.split(b.pane, Axis::Column, term(3)).unwrap();
    // a | (b over c); close a: the (b over c) side takes its space, its first pane the focus.
    assert!(m.focus_pane(a.pane));
    let closed = m.close_tab(a.tab).unwrap();
    assert_eq!(closed.panes, [a.pane]);
    assert_eq!(closed.workspaces, []);
    assert_eq!(m.pane(a.pane), None);
    assert_eq!(m.focused_pane(), Some(b.pane));
    assert_eq!(
        m.workspace(a.workspace).unwrap().layout.leaves(),
        [b.pane, c.pane]
    );
    // Closing a pane that isn't focused keeps the focus where it is.
    let closed = m.close_tab(c.tab).unwrap();
    assert_eq!(closed.panes, [c.pane]);
    assert_eq!(m.focused_pane(), Some(b.pane));
    assert_eq!(m.workspace(a.workspace).unwrap().layout, Node::Leaf(b.pane));
    ok(&m);
}

#[test]
fn closing_a_workspace_s_last_pane_closes_the_workspace() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    let b = m.new_workspace(1, term(2)).unwrap();
    let c = m.new_workspace(2, term(3)).unwrap();
    // The focused one closes: the next in display order gets the focus.
    m.focus_workspace(b.workspace);
    let closed = m.close_tab(b.tab).unwrap();
    assert_eq!(
        closed,
        Closed {
            tabs: vec![Tab {
                id: b.tab,
                data: term(2)
            }],
            panes: vec![b.pane],
            workspaces: vec![b.workspace],
        }
    );
    assert_eq!(m.focused_workspace(), Some(c.workspace));
    // The last in display order closes: the one before it gets the focus.
    m.close_tab(c.tab).unwrap();
    assert_eq!(m.focused_workspace(), Some(a.workspace));
    ok(&m);
    // The last workspace closes: nothing is focused.
    m.close_tab(a.tab).unwrap();
    assert_eq!(m.focused_workspace(), None);
    assert_eq!(m.focused_tab(), None);
    assert!(m.workspaces().is_empty());
    ok(&m);
}

#[test]
fn the_focus_after_a_close_follows_the_display_order() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    let b = m.new_workspace(1, term(2)).unwrap();
    let c = m.new_workspace(2, term(3)).unwrap();
    // Display order: c (pinned), a, b. Closing c focuses a, its next in display order.
    m.set_pinned(c.workspace, true);
    m.focus_workspace(c.workspace);
    m.close_tab(c.tab).unwrap();
    assert_eq!(m.focused_workspace(), Some(a.workspace));
    // A workspace that isn't focused closes: the focus stays.
    m.close_tab(b.tab).unwrap();
    assert_eq!(m.focused_workspace(), Some(a.workspace));
    ok(&m);
}

#[test]
fn closing_every_tab_of_a_workspace_closes_it() {
    let mut m = Model::new();
    let keep = m.new_workspace(0, term(9)).unwrap();
    let a = m.new_workspace(1, term(1)).unwrap();
    let b = m.add_tab(a.pane, web("https://x.test")).unwrap();
    let c = m.split(a.pane, Axis::Row, term(3)).unwrap();
    // As closing a workspace does: each of its tabs (`tabs_of`), in turn.
    let closed: Vec<Closed> = m
        .tabs_of(a.workspace)
        .into_iter()
        .map(|t| m.close_tab(t).unwrap())
        .collect();
    let tabs: BTreeSet<TabId> = closed.iter().flat_map(|c| &c.tabs).map(|t| t.id).collect();
    assert_eq!(tabs, BTreeSet::from([a.tab, b.tab, c.tab]));
    let workspaces: Vec<WorkspaceId> = closed.iter().flat_map(|c| c.workspaces.clone()).collect();
    assert_eq!(workspaces, [a.workspace], "once, with its last tab");
    assert_eq!(all_terminals(&m), BTreeSet::from([9]));
    assert_eq!(m.focused_workspace(), Some(keep.workspace));
    ok(&m);
}

#[test]
fn a_workspace_s_tabs_are_every_tab_in_reading_order() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    let page = m.add_tab(a.pane, web("http://localhost:3000")).unwrap();
    let right = m.split(a.pane, Axis::Row, web("https://docs.rs")).unwrap();
    let other = m.new_workspace(1, term(2)).unwrap();
    assert_eq!(
        m.tabs_of(a.workspace),
        [a.tab, page.tab, right.tab],
        "browser tabs too"
    );
    assert_eq!(m.tabs_of(other.workspace), [other.tab]);
    assert!(m.tabs_of(WorkspaceId(999)).is_empty());
    // Only the terminals for `terminals`.
    assert_eq!(m.terminals(a.workspace), [1]);
}

#[test]
fn move_tab_reorders_within_a_pane() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    m.add_tab(a.pane, term(2)).unwrap();
    m.add_tab(a.pane, term(3)).unwrap();
    assert_eq!(m.move_tab(a.tab, a.pane, 99), Some(Closed::default()));
    assert_eq!(tab_kinds(&m, a.pane), [term(2), term(3), term(1)]);
    assert_eq!(m.pane(a.pane).unwrap().active, a.tab);
    assert_eq!(m.move_tab(a.tab, a.pane, 1), Some(Closed::default()));
    assert_eq!(tab_kinds(&m, a.pane), [term(2), term(1), term(3)]);
    ok(&m);
}

#[test]
fn move_tab_to_another_pane_closes_the_pane_it_leaves_empty() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    let b = m.split(a.pane, Axis::Row, term(2)).unwrap();
    let a2 = m.add_tab(a.pane, term(3)).unwrap();
    // a has two tabs: moving one leaves the pane, which shows the other.
    assert_eq!(m.move_tab(a2.tab, b.pane, 0), Some(Closed::default()));
    assert_eq!(tab_kinds(&m, b.pane), [term(3), term(2)]);
    assert_eq!(m.pane(b.pane).unwrap().active, a2.tab);
    assert_eq!(m.pane(a.pane).unwrap().active, a.tab);
    assert_eq!(m.focused_pane(), Some(b.pane));
    // Moving a's only tab closes a.
    let closed = m.move_tab(a.tab, b.pane, 1).unwrap();
    assert_eq!(
        closed,
        Closed {
            panes: vec![a.pane],
            ..Closed::default()
        }
    );
    assert_eq!(tab_kinds(&m, b.pane), [term(3), term(1), term(2)]);
    assert_eq!(m.workspace(a.workspace).unwrap().layout, Node::Leaf(b.pane));
    ok(&m);
    // Moving a pane's only tab into the same pane changes nothing.
    let c = m.new_workspace(1, term(4)).unwrap();
    assert_eq!(m.move_tab(c.tab, c.pane, 0), Some(Closed::default()));
    ok(&m);
    // Into another workspace: the one it leaves empty closes, the focus goes with the tab.
    let closed = m.move_tab(c.tab, b.pane, 0).unwrap();
    assert_eq!(closed.workspaces, [c.workspace]);
    assert_eq!(m.focused_workspace(), Some(a.workspace));
    assert_eq!(m.focused_tab(), Some(c.tab));
    assert_eq!(m.move_tab(TabId(999), b.pane, 0), None);
    assert_eq!(m.move_tab(c.tab, PaneId(999), 0), None);
    ok(&m);
}

#[test]
fn move_tab_across_panes_shows_the_left_pane_s_neighbour_and_selects_the_moved_tab() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    let a2 = m.add_tab(a.pane, term(2)).unwrap();
    let a3 = m.add_tab(a.pane, term(3)).unwrap();
    let b = m.split(a.pane, Axis::Row, term(4)).unwrap();
    // a shows its middle tab; moving it away shows its right-hand neighbour.
    m.select_tab(a2.tab);
    assert_eq!(m.move_tab(a2.tab, b.pane, 1), Some(Closed::default()));
    assert_eq!(m.pane(a.pane).unwrap().active, a3.tab);
    assert_eq!(tab_kinds(&m, a.pane), [term(1), term(3)]);
    assert_eq!(tab_kinds(&m, b.pane), [term(4), term(2)]);
    assert_eq!(m.pane(b.pane).unwrap().active, a2.tab);
    assert_eq!(m.focused_pane(), Some(b.pane));
    // a shows its last tab; moving it away shows the one left of it.
    m.select_tab(a3.tab);
    assert_eq!(m.move_tab(a3.tab, b.pane, 0), Some(Closed::default()));
    assert_eq!(m.pane(a.pane).unwrap().active, a.tab);
    // A tab a pane doesn't show moves without changing what that pane shows.
    let a4 = m.add_tab(a.pane, term(5)).unwrap();
    assert_eq!(m.move_tab(a.tab, b.pane, 99), Some(Closed::default()));
    assert_eq!(m.pane(a.pane).unwrap().active, a4.tab);
    assert_eq!(tab_kinds(&m, b.pane), [term(3), term(4), term(2), term(1)]);
    assert_eq!(m.focused_tab(), Some(a.tab));
    ok(&m);
}

#[test]
fn move_tab_into_another_workspace_closes_what_it_leaves_empty() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    let b = m.new_workspace(1, term(2)).unwrap();
    let b2 = m.split(b.pane, Axis::Column, term(3)).unwrap();
    let c = m.new_workspace(2, term(4)).unwrap();
    // b's lower pane loses its only tab: it closes, b's upper pane takes its place and b's
    // focus; b stays.
    let closed = m.move_tab(b2.tab, a.pane, 1).unwrap();
    assert_eq!(
        closed,
        Closed {
            panes: vec![b2.pane],
            ..Closed::default()
        }
    );
    assert_eq!(m.workspace(b.workspace).unwrap().layout, Node::Leaf(b.pane));
    assert_eq!(m.workspace(b.workspace).unwrap().focused, b.pane);
    // The tab is shown where it went, and that workspace has the focus.
    assert_eq!(tab_kinds(&m, a.pane), [term(1), term(3)]);
    assert_eq!(m.locate(b2.tab), Some((a.workspace, a.pane)));
    assert_eq!(m.focused_workspace(), Some(a.workspace));
    assert_eq!(m.focused_tab(), Some(b2.tab));
    ok(&m);
    // c's only tab leaves: c's pane and c close, nothing ends (no tab in `Closed`).
    let closed = m.move_tab(c.tab, b.pane, 0).unwrap();
    assert_eq!(
        closed,
        Closed {
            tabs: vec![],
            panes: vec![c.pane],
            workspaces: vec![c.workspace],
        }
    );
    assert!(m.workspace(c.workspace).is_none());
    assert_eq!(m.workspaces().len(), 2);
    assert_eq!(tab_kinds(&m, b.pane), [term(4), term(2)]);
    assert_eq!(m.focused_workspace(), Some(b.workspace));
    assert_eq!(m.focused_tab(), Some(c.tab));
    // Every terminal is still shown, once.
    assert_eq!(all_terminals(&m), BTreeSet::from([1, 2, 3, 4]));
    ok(&m);
}

#[test]
fn a_tab_dropped_where_it_is_stays_put() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    let a2 = m.add_tab(a.pane, term(2)).unwrap();
    m.add_tab(a.pane, term(3)).unwrap();
    let before = m.clone();
    // At its own index: the same order, nothing closes.
    assert_eq!(m.move_tab(a2.tab, a.pane, 1), Some(Closed::default()));
    assert_eq!(tab_kinds(&m, a.pane), tab_kinds(&before, a.pane));
    // A pane's only tab, into its own pane at any index: no change at all.
    let b = m.new_workspace(1, term(4)).unwrap();
    let before = m.clone();
    for index in [0, 1, 5] {
        assert_eq!(m.move_tab(b.tab, b.pane, index), Some(Closed::default()));
        assert_eq!(m, before);
    }
    ok(&m);
}

#[test]
fn a_drop_in_a_bar_lands_in_the_gap_and_one_where_the_tab_is_does_nothing() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    let a2 = m.add_tab(a.pane, term(2)).unwrap();
    let a3 = m.add_tab(a.pane, term(3)).unwrap();
    let b = m.split(a.pane, Axis::Row, term(4)).unwrap();
    let bar = |gap| TabDrop::Bar { pane: a.pane, gap };
    // The middle tab (index 1): the gaps either side of it are its own place.
    assert_eq!(m.drop_place(a2.tab, bar(1)), None);
    assert_eq!(m.drop_place(a2.tab, bar(2)), None);
    assert_eq!(m.drop_place(a2.tab, bar(0)), Some((a.pane, 0)));
    // Past the tab: one less, as it's taken out first.
    assert_eq!(m.drop_place(a2.tab, bar(3)), Some((a.pane, 2)));
    assert_eq!(m.drop_place(a2.tab, bar(99)), Some((a.pane, 2)));
    assert_eq!(m.drop_place(a.tab, bar(3)), Some((a.pane, 2)));
    assert_eq!(m.drop_place(a3.tab, bar(3)), None);
    // Another pane's bar: the gap as it is (clamped).
    let other = |gap| TabDrop::Bar { pane: b.pane, gap };
    assert_eq!(m.drop_place(a2.tab, other(0)), Some((b.pane, 0)));
    assert_eq!(m.drop_place(a2.tab, other(1)), Some((b.pane, 1)));
    assert_eq!(m.drop_place(a2.tab, other(7)), Some((b.pane, 1)));
    // Unknown tab or pane: nowhere.
    assert_eq!(m.drop_place(TabId(999), bar(0)), None);
    let nowhere = TabDrop::Bar {
        pane: PaneId(999),
        gap: 0,
    };
    assert_eq!(m.drop_place(a.tab, nowhere), None);
    // Dropped where it is, the model is left exactly as it was.
    let before = m.clone();
    assert_eq!(m.drop_place(a3.tab, bar(2)), None);
    assert_eq!(m, before);
}

#[test]
fn a_drop_on_a_workspace_s_row_lands_at_the_end_of_its_focused_pane() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    let a2 = m.add_tab(a.pane, term(2)).unwrap();
    let b = m.new_workspace(1, term(3)).unwrap();
    let b2 = m.split(b.pane, Axis::Row, term(4)).unwrap();
    m.add_tab(b2.pane, term(5)).unwrap();
    // b last had its right pane focused: there, after its two tabs.
    m.focus_workspace(a.workspace);
    let row = TabDrop::Workspace(b.workspace);
    assert_eq!(m.drop_place(a.tab, row), Some((b2.pane, 2)));
    m.focus_pane(b.pane);
    m.focus_workspace(a.workspace);
    assert_eq!(m.drop_place(a.tab, row), Some((b.pane, 1)));
    // Its own workspace's row: the end of the focused pane, unless it's already last there.
    let own = TabDrop::Workspace(a.workspace);
    assert_eq!(m.drop_place(a.tab, own), Some((a.pane, 1)));
    assert_eq!(m.drop_place(a2.tab, own), None);
    assert_eq!(
        m.drop_place(a.tab, TabDrop::Workspace(WorkspaceId(999))),
        None
    );
    // Dropped there: shown and focused in b, which takes the view.
    let (pane, index) = m.drop_place(a.tab, row).unwrap();
    assert_eq!(m.move_tab(a.tab, pane, index), Some(Closed::default()));
    assert_eq!(tab_kinds(&m, b.pane), [term(3), term(1)]);
    assert_eq!(m.focused_workspace(), Some(b.workspace));
    assert_eq!(m.focused_tab(), Some(a.tab));
    ok(&m);
}

#[test]
fn select_tab_focuses_its_pane_and_workspace() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    let a2 = m.add_tab(a.pane, term(2)).unwrap();
    let b = m.split(a.pane, Axis::Row, term(3)).unwrap();
    let c = m.new_workspace(1, term(4)).unwrap();
    assert_eq!(m.focused_tab(), Some(c.tab));
    assert!(m.select_tab(a.tab));
    assert_eq!(m.focused_workspace(), Some(a.workspace));
    assert_eq!(m.focused_pane(), Some(a.pane));
    assert_eq!(m.focused_tab(), Some(a.tab));
    assert!(m.focus_pane(b.pane));
    assert_eq!(m.focused_tab(), Some(b.tab));
    // A workspace keeps its focused pane and each pane its shown tab while away.
    assert!(m.focus_workspace(c.workspace));
    assert!(m.focus_workspace(a.workspace));
    assert_eq!(m.focused_pane(), Some(b.pane));
    assert_eq!(m.pane(a.pane).unwrap().active, a.tab);
    assert!(!m.select_tab(TabId(999)));
    assert!(!m.focus_pane(PaneId(999)));
    assert!(!m.focus_workspace(WorkspaceId(999)));
    let _ = a2;
    ok(&m);
}

#[test]
fn cycle_tab_wraps_within_the_focused_pane() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    assert_eq!(m.cycle_tab(true), None);
    let b = m.add_tab(a.pane, term(2)).unwrap();
    let c = m.add_tab(a.pane, term(3)).unwrap();
    assert_eq!(m.cycle_tab(true), Some(a.tab)); // from c, wrapping
    assert_eq!(m.cycle_tab(true), Some(b.tab));
    assert_eq!(m.cycle_tab(false), Some(a.tab));
    assert_eq!(m.cycle_tab(false), Some(c.tab));
    assert_eq!(m.focused_tab(), Some(c.tab));
    assert_eq!(Model::new().cycle_tab(true), None);
    ok(&m);
}

#[test]
fn a_workspace_put_in_another_group_or_none_stays_there_when_saved_and_loaded() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap().workspace;
    let b = m.new_workspace(1, term(2)).unwrap().workspace;
    assert_eq!(m.workspace(a).unwrap().placed, None);
    assert!(m.set_placed(a, Some(Placed::Ungrouped)));
    assert!(m.set_placed(b, Some(Placed::Folder("/w/api".into()))));
    assert!(!m.set_placed(WorkspaceId(999), None));
    let (saved, _) = crate::terminal_layout::to_saved(&m, |id| Some(id as usize - 1));
    assert_eq!(
        saved.iter().map(|w| w.placed.clone()).collect::<Vec<_>>(),
        [
            Some(Placed::Ungrouped),
            Some(Placed::Folder("/w/api".into()))
        ]
    );
    assert_saves_and_loads(&m);
    ok(&m);
}

#[test]
fn a_workspace_shows_in_the_group_it_was_put_in_else_its_own() {
    use groups::GroupKey;
    let own = || Some(GroupKey::Folder("/w/web".into()));
    assert_eq!(shown_group(None, own()), own());
    assert_eq!(shown_group(Some(&Placed::Ungrouped), own()), None);
    assert_eq!(
        shown_group(Some(&Placed::Folder("/w/api".into())), own()),
        Some(GroupKey::Folder("/w/api".into()))
    );
    assert_eq!(
        shown_group(Some(&Placed::Host("box".into())), None),
        Some(GroupKey::Host("box".into()))
    );
    // A drop records only a group that isn't its own.
    let api = GroupKey::Folder("/w/api".into());
    assert_eq!(placed_for(own().as_ref(), own().as_ref()), None);
    assert_eq!(placed_for(None, own().as_ref()), Some(Placed::Ungrouped));
    assert_eq!(
        placed_for(None, None),
        None,
        "no group of its own: nothing to record"
    );
    assert_eq!(
        placed_for(Some(&api), own().as_ref()),
        Some(Placed::Folder("/w/api".into()))
    );
}

#[test]
fn pinned_workspaces_come_first_and_unpinning_puts_one_back() {
    let mut m = Model::new();
    let ids: Vec<WorkspaceId> = (0..4)
        .map(|i| m.new_workspace(i, term(i as u64 + 1)).unwrap().workspace)
        .collect();
    assert_eq!(m.display_order(), ids);
    assert!(m.set_pinned(ids[2], true));
    assert!(m.set_pinned(ids[3], true));
    assert_eq!(m.display_order(), [ids[2], ids[3], ids[0], ids[1]]);
    // The sidebar order itself didn't change.
    assert_eq!(m.workspaces().iter().map(|w| w.id).collect::<Vec<_>>(), ids);
    assert!(m.set_pinned(ids[2], false));
    assert_eq!(m.display_order(), [ids[3], ids[0], ids[1], ids[2]]);
    assert!(!m.set_pinned(WorkspaceId(999), true));
    ok(&m);
}

#[test]
fn shortcuts_follow_the_display_order_up_to_nine() {
    let mut m = Model::new();
    let ids: Vec<WorkspaceId> = (0..11)
        .map(|i| m.new_workspace(i, term(i as u64 + 1)).unwrap().workspace)
        .collect();
    assert_eq!(m.by_shortcut(1), Some(ids[0]));
    assert_eq!(m.by_shortcut(9), Some(ids[8]));
    // ids[9] and on have none.
    m.set_pinned(ids[10], true);
    assert_eq!(m.by_shortcut(1), Some(ids[10]));
    assert_eq!(m.by_shortcut(2), Some(ids[0]));
    assert_eq!(m.by_shortcut(9), Some(ids[7]));
    assert_eq!(m.by_shortcut(0), None);
    assert_eq!(m.by_shortcut(10), None);
    assert_eq!(Model::new().by_shortcut(1), None);
}

#[test]
fn workspaces_move_and_keep_name_colour_and_pin() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap().workspace;
    let b = m.new_workspace(1, term(2)).unwrap().workspace;
    let c = m.new_workspace(2, term(3)).unwrap().workspace;
    assert!(m.move_workspace(c, 0));
    assert_eq!(m.display_order(), [c, a, b]);
    assert!(!m.move_workspace(c, 3));
    assert!(!m.move_workspace(WorkspaceId(999), 0));
    assert!(m.set_name(a, Some("api".into())));
    assert!(m.set_color(a, Some(TabColor::Teal)));
    let ws = m.workspace(a).unwrap();
    assert_eq!(
        (ws.name.as_deref(), ws.color),
        (Some("api"), Some(TabColor::Teal))
    );
    assert!(m.set_name(a, None));
    assert_eq!(m.workspace(a).unwrap().name, None);
    assert!(!m.set_name(WorkspaceId(999), None));
    assert!(!m.set_color(WorkspaceId(999), None));
    ok(&m);
}

#[test]
fn ratios_are_set_by_path_and_clamped() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    m.split(a.pane, Axis::Row, term(2)).unwrap();
    assert!(m.set_ratio(a.workspace, &[], 0.01));
    assert!(matches!(
        m.workspace(a.workspace).unwrap().layout,
        Node::Split { ratio, .. } if ratio == fuxx_workspace::model::split_tree::MIN_RATIO
    ));
    assert!(!m.set_ratio(a.workspace, &[true], 0.5));
    assert!(m.equalize(a.workspace));
    assert!(matches!(
        m.workspace(a.workspace).unwrap().layout,
        Node::Split { ratio, .. } if ratio == 0.5
    ));
    assert!(!m.equalize(WorkspaceId(999)));
    ok(&m);
}

#[test]
fn check_reports_a_broken_model() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    m.split(a.pane, Axis::Row, term(2)).unwrap();
    ok(&m);
    let mut empty_pane = m.clone();
    empty_pane.workspaces[0].panes[0].tabs.clear();
    assert!(empty_pane.check().is_err());
    let mut lost_pane = m.clone();
    lost_pane.workspaces[0].layout = Node::Leaf(a.pane);
    assert!(lost_pane.check().is_err());
    let mut twice = m.clone();
    twice.workspaces[0].panes[1].tabs[0].data = term(1);
    assert!(twice.check().is_err());
    let mut bad_active = m.clone();
    bad_active.workspaces[0].panes[0].active = TabId(999);
    assert!(bad_active.check().is_err());
    let mut bad_focus = m.clone();
    bad_focus.focused = Some(WorkspaceId(999));
    assert!(bad_focus.check().is_err());
    let mut bad_pane_focus = m.clone();
    bad_pane_focus.workspaces[0].focused = PaneId(999);
    assert!(bad_pane_focus.check().is_err());
    let mut no_workspace = m.clone();
    no_workspace.workspaces.clear();
    assert!(no_workspace.check().is_err()); // focused names a workspace that's gone
    let mut old_id = m.clone();
    old_id.next_id = 0;
    assert!(old_id.check().is_err());
}

/// A tiny deterministic generator (no crates): Knuth's MMIX LCG, high bits.
struct Lcg(u64);

impl Lcg {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) % n.max(1) as u64) as usize
    }
    fn pick<T: Copy>(&mut self, items: &[T]) -> Option<T> {
        (!items.is_empty()).then(|| items[self.below(items.len())])
    }
}

#[test]
fn random_op_sequences_keep_every_rule() {
    for seed in 0..300u64 {
        let mut rng = Lcg(seed);
        let mut m = Model::new();
        let mut live: BTreeSet<u64> = BTreeSet::new();
        let mut next_terminal = 1u64;
        for step in 0..120 {
            let workspaces: Vec<WorkspaceId> = m.workspaces().iter().map(|w| w.id).collect();
            let panes: Vec<PaneId> = m
                .workspaces()
                .iter()
                .flat_map(|w| w.panes.iter().map(|p| p.id))
                .collect();
            let tabs: Vec<TabId> = m
                .workspaces()
                .iter()
                .flat_map(|w| &w.panes)
                .flat_map(|p| p.tabs.iter().map(|t| t.id))
                .collect();
            // A fresh terminal mostly, sometimes a browser or a file, sometimes one already
            // shown.
            let mut kind = |rng: &mut Lcg| match rng.below(7) {
                0 => web("https://r.test"),
                6 => file("/r/a.rs"),
                1 if !live.is_empty() => term(*live.iter().nth(rng.below(live.len())).unwrap()),
                _ => {
                    next_terminal += 1;
                    term(next_terminal)
                }
            };
            let note = |opened: Option<Opened>, kind: &dyn TabData, live: &mut BTreeSet<u64>| {
                if let (Some(_), Some(id)) = (opened, terminal_in(kind)) {
                    assert!(live.insert(id), "a terminal shown twice");
                }
            };
            let forget = |closed: &Closed, live: &mut BTreeSet<u64>| {
                for t in &closed.tabs {
                    if let Some(id) = terminal_of(t) {
                        assert!(live.remove(&id));
                    }
                }
            };
            match rng.below(17) {
                0 | 1 => {
                    let k = kind(&mut rng);
                    let opened = m.new_workspace(rng.below(workspaces.len() + 2), k.clone());
                    note(opened, k.as_ref(), &mut live);
                }
                2 | 3 => {
                    if let Some(p) = rng.pick(&panes) {
                        let k = kind(&mut rng);
                        let axis = if rng.below(2) == 0 {
                            Axis::Row
                        } else {
                            Axis::Column
                        };
                        note(m.split(p, axis, k.clone()), k.as_ref(), &mut live);
                    }
                }
                4 => {
                    if let Some(p) = rng.pick(&panes) {
                        let k = kind(&mut rng);
                        note(m.add_tab(p, k.clone()), k.as_ref(), &mut live);
                    }
                }
                5 | 6 => {
                    if let Some(t) = rng.pick(&tabs) {
                        let closed = m.close_tab(t).unwrap();
                        assert_eq!(closed.tabs.len(), 1);
                        assert_eq!(closed.tabs[0].id, t);
                        forget(&closed, &mut live);
                    }
                }
                7 => {
                    if let Some(w) = rng.pick(&workspaces) {
                        for t in m.tabs_of(w) {
                            let closed = m.close_tab(t).unwrap();
                            forget(&closed, &mut live);
                        }
                        assert!(m.workspace(w).is_none());
                    }
                }
                8 => {
                    // A drag: dropped in a bar's gap or on a row, as `drop_place` says.
                    if let (Some(t), Some(p), Some(w)) =
                        (rng.pick(&tabs), rng.pick(&panes), rng.pick(&workspaces))
                    {
                        let drop = if rng.below(3) == 0 {
                            TabDrop::Workspace(w)
                        } else {
                            TabDrop::Bar {
                                pane: p,
                                gap: rng.below(5),
                            }
                        };
                        match m.drop_place(t, drop) {
                            Some((pane, index)) => {
                                let closed = m.move_tab(t, pane, index).unwrap();
                                assert!(closed.tabs.is_empty());
                                let tabs = &m.pane(pane).unwrap().tabs;
                                assert_eq!(tabs.get(index).map(|t| t.id), Some(t));
                                assert_eq!(m.focused_tab(), Some(t));
                            }
                            None => assert!(m.tab(t).is_some()),
                        }
                    }
                }
                9 => {
                    if let (Some(t), Some(p)) = (rng.pick(&tabs), rng.pick(&panes)) {
                        let closed = m.move_tab(t, p, rng.below(4)).unwrap();
                        assert!(closed.tabs.is_empty());
                        assert_eq!(m.locate(t).map(|(_, p)| p), Some(p));
                        assert_eq!(m.focused_tab(), Some(t));
                    }
                }
                10 => {
                    if let Some(t) = rng.pick(&tabs) {
                        assert!(m.select_tab(t));
                        assert_eq!(m.focused_tab(), Some(t));
                    }
                }
                11 => {
                    if let Some(p) = rng.pick(&panes) {
                        assert!(m.focus_pane(p));
                        assert_eq!(m.focused_pane(), Some(p));
                    }
                }
                12 => {
                    if let Some(w) = rng.pick(&workspaces) {
                        assert!(m.focus_workspace(w));
                    }
                    m.cycle_tab(rng.below(2) == 0);
                }
                13 => {
                    if let Some(w) = rng.pick(&workspaces) {
                        m.set_pinned(w, rng.below(2) == 0);
                        m.move_workspace(w, rng.below(workspaces.len() + 1));
                    }
                }
                14 => {
                    if let Some(t) = rng.pick(&tabs) {
                        let k = kind(&mut rng);
                        let before = m.tab(t).unwrap().data.clone();
                        if let Some(old) = m.set_data(t, k.clone()) {
                            assert_eq!(&old, &before);
                            if let Some(id) = terminal_in(old.as_ref()) {
                                live.remove(&id);
                            }
                            if let Some(id) = terminal_in(k.as_ref()) {
                                live.insert(id);
                            }
                        }
                    }
                }
                15 => {
                    if let Some(w) = rng.pick(&workspaces) {
                        let path: Vec<bool> =
                            (0..rng.below(3)).map(|_| rng.below(2) == 1).collect();
                        m.set_ratio(w, &path, rng.below(120) as f32 / 100.0);
                    }
                }
                _ => {
                    if let Some(w) = rng.pick(&workspaces) {
                        assert!(m.equalize(w));
                    }
                }
            }
            m.check()
                .unwrap_or_else(|e| panic!("seed {seed}, step {step}: {e}"));
            assert_eq!(
                all_terminals(&m),
                live,
                "seed {seed}, step {step}: terminals"
            );
            if step % 10 == 9 {
                assert_saves_and_loads(&m);
            }
        }
    }
}

#[test]
fn a_workspace_keeps_its_folder_with_only_an_agent_tab() {
    let home = Placed::Folder("/x/api".into());
    assert_eq!(
        own_group(None, Some(&home)),
        Some(groups::GroupKey::Folder("/x/api".into()))
    );
    assert_eq!(
        own_group(None, Some(&Placed::Host("box".into()))),
        Some(groups::GroupKey::Host("box".into()))
    );
    assert_eq!(own_group(None, Some(&Placed::Ungrouped)), None);
}

#[test]
fn an_old_save_without_a_folder_still_groups_by_its_terminal() {
    let term = groups::GroupKey::Folder("/x/web".into());
    assert_eq!(own_group(Some(term.clone()), None), Some(term.clone()));
    // The terminal says first.
    let home = Placed::Folder("/x/api".into());
    assert_eq!(own_group(Some(term.clone()), Some(&home)), Some(term));
    assert_eq!(own_group(None, None), None);
}

#[test]
fn a_new_tab_from_an_agent_only_workspace_gets_its_folder() {
    let home = Placed::Folder("/x/api".into());
    assert_eq!(new_tab_folder(None, Some(&home)), Some("/x/api".into()));
    assert_eq!(
        new_tab_folder(Some("/x/web".into()), Some(&home)),
        Some("/x/web".into())
    );
    assert_eq!(
        new_tab_folder(None, Some(&Placed::Host("box".into()))),
        None
    );
}

#[test]
fn closing_a_panes_last_tab_closes_it_and_then_its_workspace() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    let web_a = m.add_tab(a.pane, web("https://a.test")).unwrap();
    let b = m.split(a.pane, Axis::Row, term(2)).unwrap();
    let three = m.add_tab(b.pane, term(3)).unwrap();
    let other = m.new_workspace(1, term(4)).unwrap();
    m.focus_pane(b.pane);
    let first = m.close_tab(three.tab).unwrap();
    assert_eq!((first.panes, first.workspaces), (vec![], vec![]));
    let closed = m.close_tab(b.tab).unwrap();
    ok(&m);
    assert_eq!((closed.panes, closed.workspaces), (vec![b.pane], vec![]));
    // Its neighbour takes its space and the focus.
    assert_eq!(m.workspace(a.workspace).unwrap().layout, Node::Leaf(a.pane));
    assert_eq!(m.focused_pane(), Some(a.pane));
    // A workspace's last pane: the workspace goes too.
    m.close_tab(web_a.tab).unwrap();
    let last = m.close_tab(a.tab).unwrap();
    ok(&m);
    assert_eq!(last.workspaces, [a.workspace]);
    assert_eq!(m.focused_workspace(), Some(other.workspace));
    assert_eq!(m.close_tab(a.tab), None);
}

#[test]
fn a_drag_moves_within_its_pinned_or_unpinned_run_in_display_order() {
    let mut m = Model::new();
    let ids: Vec<WorkspaceId> = (0..5)
        .map(|i| m.new_workspace(i as usize, term(i)).unwrap().workspace)
        .collect();
    m.set_pinned(ids[1], true);
    m.set_pinned(ids[3], true);
    // Display order: 1 3 | 0 2 4.
    assert_eq!(m.display_order(), [ids[1], ids[3], ids[0], ids[2], ids[4]]);
    // 4 to the top of the unpinned run (display place 2).
    assert!(m.move_workspace_display(ids[4], 2));
    assert_eq!(m.display_order(), [ids[1], ids[3], ids[4], ids[0], ids[2]]);
    // 1 below 3 in the pinned run.
    assert!(m.move_workspace_display(ids[1], 1));
    assert_eq!(m.display_order(), [ids[3], ids[1], ids[4], ids[0], ids[2]]);
    // Across the runs, or out of range: refused, nothing moves.
    assert!(!m.move_workspace_display(ids[0], 0));
    assert!(!m.move_workspace_display(ids[3], 4));
    assert!(!m.move_workspace_display(ids[0], 9));
    assert_eq!(m.display_order(), [ids[3], ids[1], ids[4], ids[0], ids[2]]);
    // Unpinning still puts one back where it was in the sidebar order.
    m.set_pinned(ids[1], false);
    ok(&m);
}

#[test]
fn unpinning_puts_a_workspace_back_with_its_group_and_keeps_the_groups_order() {
    let mut m = Model::new();
    // A (pinned, G), B (H), D (G): the groups show H then G.
    let ids: Vec<WorkspaceId> = (0..3)
        .map(|i| m.new_workspace(i as usize, term(i)).unwrap().workspace)
        .collect();
    let (a, b, d) = (ids[0], ids[1], ids[2]);
    m.set_pinned(a, true);
    let group = |w: &Workspace| ["G", "H", "G"].get(one_terminal(w) as usize).copied();
    m.group_together(group);
    assert!(m.unpin(a, group));
    // After D, the last of G: H still before G once grouped.
    m.group_together(group);
    let order: Vec<WorkspaceId> = m.workspaces().iter().map(|w| w.id).collect();
    assert_eq!(order, [b, d, a]);
    assert!(!m.workspace(a).unwrap().pinned);
    // A group of its own: it stays where it is.
    m.set_pinned(b, true);
    assert!(m.unpin(b, group));
    assert_eq!(m.workspaces()[0].id, b);
    assert!(!m.unpin(WorkspaceId(999), group));
    ok(&m);
}

#[test]
fn grouping_leaves_pinned_workspaces_where_they_are() {
    let mut m = Model::new();
    let ids: Vec<WorkspaceId> = (0..5)
        .map(|i| m.new_workspace(i as usize, term(i)).unwrap().workspace)
        .collect();
    // Groups by terminal: 0 api, 1 web, 2 api, 3 web, 4 api; 1 and 2 pinned.
    m.set_pinned(ids[1], true);
    m.set_pinned(ids[2], true);
    let group = |w: &Workspace| ["api", "web"][one_terminal(w) as usize % 2];
    // Only the unpinned ones are grouped, in the places they hold: 0 4 api, then 3 web.
    assert!(m.group_together(|w| Some(group(w))));
    let order: Vec<WorkspaceId> = m.workspaces().iter().map(|w| w.id).collect();
    assert_eq!(order, [ids[0], ids[1], ids[2], ids[4], ids[3]]);
    // The pinned ones keep their own order, whatever their groups (a drag among them sticks).
    assert!(m.move_workspace_display(ids[2], 0));
    assert!(!m.group_together(|w| Some(group(w))));
    assert_eq!(m.display_order()[..2], [ids[2], ids[1]]);
    ok(&m);
}

#[test]
fn grouping_keeps_each_group_together_and_ungrouped_ones_first() {
    let mut m = Model::new();
    let ids: Vec<WorkspaceId> = (0..6)
        .map(|i| m.new_workspace(i as usize, term(i)).unwrap().workspace)
        .collect();
    // Groups by terminal: 0 api, 1 none, 2 web, 3 api, 4 none, 5 web.
    let group = |w: &Workspace| match one_terminal(w) % 3 {
        0 => Some("api"),
        1 => None,
        _ => Some("web"),
    };
    let mut moved = m.clone();
    assert!(moved.group_together(group));
    ok(&moved);
    let order: Vec<WorkspaceId> = moved.workspaces().iter().map(|w| w.id).collect();
    assert_eq!(order, [ids[1], ids[4], ids[0], ids[3], ids[2], ids[5]]);
    // Already together: nothing moves.
    assert!(!moved.group_together(group));
    let focused = m.focused_workspace();
    m.group_together(group);
    assert_eq!(m.focused_workspace(), focused);
}
