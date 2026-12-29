use super::*;

/// The pins go from full to faint and back, and start full: what Reduce Motion holds them at.
#[test]
fn the_pins_blink_from_full_and_back() {
    assert_eq!(blink(0.0), 1.0);
    assert!((blink(0.5) - FAINT).abs() < 0.001);
    assert!((blink(1.0) - 1.0).abs() < 0.001);
    assert!(blink(0.25) < 1.0 && blink(0.25) > FAINT);
}
