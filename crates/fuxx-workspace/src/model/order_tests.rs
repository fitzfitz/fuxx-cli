//! Tests for the sidebar's order and groups.

use super::super::kit_tests::*;
use super::*;
use fuxx_ui::theme::tab_color::TabColor;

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
