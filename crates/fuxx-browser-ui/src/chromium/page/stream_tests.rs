//! Which of the pictures that come is drawn.

use super::*;

#[test]
fn a_slow_drawer_gets_the_newest_frame() {
    let mut newest = Newest::default();
    assert_eq!(newest.take(), None);
    assert_eq!(newest.put(1), None);
    assert_eq!(newest.put(2), Some(1), "to be answered, never drawn");
    assert_eq!(newest.put(3), Some(2));
    assert_eq!(newest.take(), Some(3));
    assert_eq!(newest.take(), None, "drawn once");
}
