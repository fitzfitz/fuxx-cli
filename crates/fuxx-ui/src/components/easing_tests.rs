//! The highlight.

use super::*;

/// The jumped-to message's highlight: full a moment, then gone, its last frame exactly none
/// (a frame kept from it equals the message at rest).
#[test]
fn the_jump_highlight_holds_then_fades_to_nothing() {
    assert_eq!(flash_strength(0.0), 1.0);
    assert_eq!(flash_strength(FLASH_HOLD * 0.9), 1.0, "held first");
    let mid = flash_strength(0.7);
    assert!(mid > 0.0 && mid < 1.0, "fading: {mid}");
    assert_eq!(flash_strength(1.0), 0.0);
}
