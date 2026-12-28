//! When a tooltip wraps.

use super::*;

/// Chore 2026-12-08: a tooltip is at most `TIP_MAX` wide; one whose widest line (plus its
/// padding and edges) wouldn't fit wraps at that width, a shorter one stays one line.
#[test]
fn a_long_tip_wraps_at_its_max() {
    assert_eq!(TIP_MAX, 420.0);
    assert!(!tip_wraps(120.0));
    assert!(!tip_wraps(TIP_MAX - 2.0 * TIP_PAD_X - 2.0));
    assert!(tip_wraps(TIP_MAX - 2.0 * TIP_PAD_X - 1.0));
    assert!(tip_wraps(1600.0));
}
