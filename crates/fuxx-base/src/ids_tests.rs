use super::*;
use std::collections::HashSet;

#[test]
fn ids_keep_their_number_and_order() {
    assert_eq!(WorkspaceId(3).0, 3);
    assert!(WorkspaceId(3) < WorkspaceId(7));
    assert_eq!(PaneId(1), PaneId(1));
    let tabs: HashSet<TabId> = [TabId(2), TabId(2)].into_iter().collect();
    assert_eq!(tabs.len(), 1);
}
