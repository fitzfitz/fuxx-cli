//! Tests for opening, closing, moving and selecting.

use std::collections::BTreeSet;

use super::super::kit_tests::*;
use super::*;
use crate::model::split_tree::*;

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
    assert_eq!(terminal_tab(&m, 9), Some(b.tab));
    assert_eq!(terminal_tab(&m, 2), None);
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
    assert_eq!(terminals(&m, a.workspace), [1, 2]);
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
fn ratios_are_set_by_path_and_clamped() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    m.split(a.pane, Axis::Row, term(2)).unwrap();
    assert!(m.set_ratio(a.workspace, &[], 0.01));
    assert!(matches!(
        m.workspace(a.workspace).unwrap().layout,
        Node::Split { ratio, .. } if ratio == crate::model::split_tree::MIN_RATIO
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
