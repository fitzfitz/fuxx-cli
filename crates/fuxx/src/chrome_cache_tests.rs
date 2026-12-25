use super::{BarPlace, bar_places, narrow_panes, on_for};
use fuxx_workspace::model::PaneId;

/// Critique issues 4 and 5 (2026-11-20): one right-sidebar button per window, on the
/// top-right pane's bar; with the sidebar hidden the top-left pane's bar makes room for the
/// lights and the sidebar's buttons; only the top row drags the window (not in full screen).
#[test]
fn each_bar_knows_its_place_in_the_window() {
    let p = PaneId;
    // 1 | (2 over 3): leaves 1, 2, 3; top 1, 2.
    let leaves = [p(1), p(2), p(3)];
    let top = [p(1), p(2)];
    let place = |drags_window, top_right, under_lights| BarPlace {
        drags_window,
        top_right,
        under_lights,
        narrow: false,
    };
    assert_eq!(
        bar_places(&leaves, &top, false, false, false, &[]),
        vec![
            (p(1), place(true, false, false)),
            (p(2), place(true, true, false)),
            (p(3), place(false, false, false)),
        ]
    );
    // Hidden sidebar: the top-left one is under the lights; full screen drags nothing.
    assert_eq!(
        bar_places(&leaves, &top, true, true, false, &[]),
        vec![
            (p(1), place(false, false, true)),
            (p(2), place(false, true, false)),
            (p(3), place(false, false, false)),
        ]
    );
    // One pane: it is both.
    assert_eq!(
        bar_places(&[p(7)], &[p(7)], false, true, false, &[]),
        vec![(p(7), place(true, true, true))]
    );
    // A narrow pane's bar hides its split buttons (batch 3, chore 1).
    // Chore 2026-12-08: with the right sidebar drawn its toggle sits in the sidebar's strip,
    // so no pane's bar has it.
    assert!(
        bar_places(&leaves, &top, false, false, true, &[])
            .iter()
            .all(|(_, b)| !b.top_right)
    );
    let narrow = bar_places(&leaves, &top, false, false, false, &[p(3)]);
    assert_eq!(
        narrow.iter().map(|(_, b)| b.narrow).collect::<Vec<_>>(),
        [false, false, true]
    );
}

/// Batch 3, chore 1: below 320 pt a pane's bar has no room for the splits.
#[test]
fn a_pane_under_320_pt_is_narrow() {
    use fuxx_workspace::model::split_tree::{Axis, Node, Rect};
    let p = PaneId;
    let mut tree = Node::Leaf(p(1));
    assert!(tree.split(p(1), p(2), Axis::Row));
    let area = |w| Rect {
        x: 0.0,
        y: 0.0,
        w,
        h: 400.0,
    };
    assert_eq!(
        narrow_panes(&tree, Some(area(1000.0))),
        Vec::<PaneId>::new()
    );
    assert_eq!(narrow_panes(&tree, Some(area(600.0))), [p(1), p(2)]);
    assert_eq!(narrow_panes(&tree, Some(area(640.0))), Vec::<PaneId>::new());
    // Before the first paint nothing is known: the splits show.
    assert_eq!(narrow_panes(&tree, None), Vec::<PaneId>::new());
}

#[test]
fn the_cache_is_off_only_when_the_variable_says_off() {
    assert!(on_for(None));
    assert!(on_for(Some("")));
    assert!(on_for(Some("on")));
    assert!(on_for(Some("OFF")), "exactly `off`, as the spike read it");
    assert!(!on_for(Some("off")));
}
