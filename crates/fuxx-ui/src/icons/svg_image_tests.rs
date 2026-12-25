//! The SVG images' tests.

use super::*;

#[test]
fn each_id_tone_and_size_is_made_once() {
    let mut made = 0;
    for tone in [0, 0, 0, 1] {
        cached(("test-logo", 1234, tone), || {
            made += 1;
            None
        });
    }
    assert_eq!(made, 2, "once per tone");
}
