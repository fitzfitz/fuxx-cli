use super::*;

#[test]
fn a_pill_flashes_for_its_time_and_the_last_one_wins() {
    let mut links = LinkOpens::default();
    let now = Instant::now();
    assert_eq!(links.flashing(now), None);
    links.flash(TabId(1), now);
    let (tab, first) = links.flashing(now).expect("it flashes");
    assert_eq!(tab, TabId(1));
    let over = now + Duration::from_millis(FLASH_MS);
    assert_eq!(links.flashing(over), None);
    // The same tab again is a new animation: it has another number.
    links.flash(TabId(1), over);
    assert_ne!(links.flashing(over), Some((TabId(1), first)));
    links.flash(TabId(2), over);
    assert_eq!(links.flashing(over).map(|(tab, _)| tab), Some(TabId(2)));
}

#[test]
fn each_workspace_has_its_own_pane() {
    let mut links = LinkOpens::default();
    links.opened(WorkspaceId(1), PaneId(1));
    links.opened(WorkspaceId(2), PaneId(2));
    links.opened(WorkspaceId(1), PaneId(3));
    assert_eq!(links.pane_in(WorkspaceId(1)), Some(PaneId(3)));
    assert_eq!(links.pane_in(WorkspaceId(2)), Some(PaneId(2)));
    assert_eq!(links.pane_in(WorkspaceId(3)), None);
}
