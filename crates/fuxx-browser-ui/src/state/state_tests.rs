use super::*;

#[test]
fn saved_data_is_deleted_only_when_off_flagged_and_no_on_page_is_open() {
    // Off, the saved store may hold data, no window opened with it on is left.
    assert!(should_wipe(false, true, 0));
    // Nothing saved (the flag is clear): nothing to delete.
    assert!(!should_wipe(false, false, 0));
    // Still on: keep it.
    assert!(!should_wipe(true, true, 0));
    assert!(!should_wipe(true, false, 0));
    // A window opened with it on still writes there: wait until it closes.
    assert!(!should_wipe(false, true, 1));
    assert!(!should_wipe(false, true, 3));
}
