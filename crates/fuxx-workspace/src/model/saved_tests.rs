//! Tests for the saved shape.

use super::super::kit_tests::*;
use super::*;

#[test]
fn a_workspace_put_in_another_group_or_none_stays_there_when_saved_and_loaded() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap().workspace;
    let b = m.new_workspace(1, term(2)).unwrap().workspace;
    assert_eq!(m.workspace(a).unwrap().placed, None);
    assert!(m.set_placed(a, Some(Placed::Ungrouped)));
    assert!(m.set_placed(b, Some(Placed::Folder("/w/api".into()))));
    assert!(!m.set_placed(WorkspaceId(999), None));
    let (saved, _) = to_saved(&m, |id| Some(id as usize - 1));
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

/// A tab its kind doesn't give back goes, then a pane or workspace left empty by it; what was shown and focused stays
/// where it can.
#[test]
fn a_tab_that_does_not_load_goes_with_what_it_leaves_empty() {
    let mut m = Model::new();
    let gone = m.new_workspace(0, term(1)).unwrap();
    let kept = m.new_workspace(1, term(2)).unwrap();
    m.add_tab(kept.pane, web("/a")).unwrap();
    m.split(kept.pane, split_tree::Axis::Row, term(3)).unwrap();
    assert!(m.focus_pane(gone.pane));
    let (saved, active) = to_saved(&m, |id| Some(id as usize - 1));
    assert_eq!(active, Some(0));
    let back = from_saved(&saved, active, &[None, Some(2), None]);
    ok(&back);
    let ws = &back.workspaces()[0];
    assert_eq!((back.workspaces().len(), ws.panes.len()), (1, 1));
    assert_eq!(terminals(&back, ws.id), [2]);
    assert_eq!(back.focused_workspace(), Some(ws.id), "the next one");
    assert_eq!(ws.panes[0].active, ws.panes[0].tabs[1].id, "still shown");
}

/// A workspace added at the end leaves the focus where it is, and takes it only when nothing has it.
#[test]
fn an_appended_workspace_leaves_the_focus() {
    let mut m = Model::new();
    let a = m.append_workspace(term(1)).unwrap();
    assert_eq!(m.focused_workspace(), Some(a.workspace));
    let b = m.append_workspace(term(2)).unwrap();
    assert_eq!(m.focused_workspace(), Some(a.workspace));
    assert_eq!(m.display_order(), [a.workspace, b.workspace]);
    assert_eq!(m.append_workspace(term(1)), None, "shown already");
    ok(&m);
}

/// The focused workspace isn't saved (nothing in it is): the one before it is the focused one in the file, else the
/// first; none with nothing saved.
#[test]
fn a_focused_workspace_left_out_gives_its_neighbour_the_focus() {
    let saved_focus = |left_out: u64| {
        let mut m = Model::new();
        for id in 1..=3 {
            m.new_workspace(id as usize - 1, term(id)).unwrap();
        }
        let front = m.workspaces()[left_out as usize - 1].id;
        m.focus_workspace(front);
        let place = |id| (id != left_out).then_some(id as usize);
        let (saved, active) = to_saved(&m, place);
        assert_eq!(saved.len(), 2);
        active
    };
    assert_eq!(saved_focus(3), Some(1), "the second");
    assert_eq!(saved_focus(2), Some(0), "the first");
    assert_eq!(saved_focus(1), Some(0), "the second, first in the file");
    let mut alone = Model::new();
    alone.new_workspace(0, term(1)).unwrap();
    let (saved, active) = to_saved(&alone, |_| None);
    assert_eq!((saved.len(), active), (0, None));
}
