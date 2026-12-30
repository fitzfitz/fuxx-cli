use super::*;

#[test]
fn recents_eight_fit_and_little_room_keeps_three() {
    assert_eq!(folders_max(900.0), FOLDERS_MAX);
    assert_eq!(folders_max(250.0), FOLDERS_MIN);
    assert_eq!(folders_max(REST + 200.0), 200.0);
}
