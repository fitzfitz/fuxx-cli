//! How tall the list may be.

use super::*;

#[test]
fn the_list_is_at_most_420_and_keeps_200_from_the_bottom() {
    assert_eq!(list_max_height(1000.0), 420.0);
    assert_eq!(list_max_height(600.0), 400.0);
    assert_eq!(list_max_height(300.0), 120.0);
    assert_eq!(list_max_height(100.0), 120.0);
}
