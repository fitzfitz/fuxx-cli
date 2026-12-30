//! Tests for the terminal tabs in the layout. Reading a file back is the app's (`terminal_host::restore`).

use super::*;
use crate::tests_kit::*;
use fuxx_workspace::model::split_tree::*;

#[test]
fn reconciling_closes_tabs_of_gone_terminals_and_shows_untabbed_ones() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    m.split(a.pane, Axis::Row, term(2)).unwrap();
    let b = m.new_workspace(1, term(3)).unwrap();
    m.add_tab(b.pane, other(9)).unwrap();
    // Matching: nothing to repair, nothing changes.
    let before = m.clone();
    assert!(m.reconcile(&[1, 2, 3]).is_empty());
    assert_eq!(m, before);
    // A desync: terminal 2 is gone (its tab stayed) and 7 runs with no tab.
    let repaired = m.reconcile(&[1, 3, 7]);
    ok(&m);
    assert_eq!(repaired.len(), 2, "{repaired:?}");
    assert_eq!(
        shape(&m),
        [
            vec![vec![term(1)]],
            vec![vec![term(3), other(9)]],
            vec![vec![term(7)]]
        ]
    );
    assert!(m.reconcile(&[1, 3, 7]).is_empty());
}

#[test]
fn rollup_is_the_most_urgent_terminal() {
    use Status::*;
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    m.add_tab(a.pane, other(1)).unwrap();
    let b = m.split(a.pane, Axis::Row, term(2)).unwrap();
    m.add_tab(b.pane, term(3)).unwrap();
    let of = |statuses: [Status; 3]| move |id: u64| statuses[(id - 1) as usize];
    assert_eq!(
        m.rollup(a.workspace, of([Idle, Idle, Idle])),
        Some((1, Idle))
    );
    assert_eq!(
        m.rollup(a.workspace, of([Idle, Working, Idle])),
        Some((2, Working))
    );
    // A working terminal beats a finished one (your report, 2026-11-21).
    assert_eq!(
        m.rollup(a.workspace, of([Done, Working, Idle])),
        Some((2, Working))
    );
    assert_eq!(
        m.rollup(a.workspace, of([Done, Working, Waiting])),
        Some((3, Waiting))
    );
    // A tie goes to the first in reading order.
    assert_eq!(
        m.rollup(a.workspace, of([Idle, Done, Done])),
        Some((2, Done))
    );
    // The same order as a collapsed group's roll-up.
    for s in [
        [Idle, Working, Done],
        [Waiting, Done, Idle],
        [Working, Idle, Idle],
    ] {
        let (_, got) = m.rollup(a.workspace, of(s)).unwrap();
        assert_eq!(got, fuxx_term::status::rolled_up(s));
    }
    // Only terminals have a ring.
    let w = m.new_workspace(0, other(2)).unwrap();
    assert_eq!(m.rollup(w.workspace, of([Waiting; 3])), None);
    assert_eq!(m.rollup(WorkspaceId(999), of([Waiting; 3])), None);
}

#[test]
fn to_saved_leaves_out_only_the_terminals_without_a_session() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    let b = m.add_tab(a.pane, other(9)).unwrap();
    m.add_tab(a.pane, term(2)).unwrap();
    m.select_tab(b.tab);
    let only = m.new_workspace(1, term(3)).unwrap();
    let (saved, active) = to_saved(&m, |id| (id == 2).then_some(0));
    assert_eq!(
        saved,
        [SavedWorkspace {
            name: None,
            color: None,
            pinned: false,
            placed: None,
            home: None,
            layout: Node::Leaf(SavedPane {
                tabs: vec![saved_other(9), saved_terminal(0),],
                active: 0,
            }),
            focused: 0,
        }]
    );
    // The focused workspace had nothing to save: the one before it has the focus in the file.
    assert_eq!(m.focused_workspace(), Some(only.workspace));
    assert_eq!(active, Some(0));
}
