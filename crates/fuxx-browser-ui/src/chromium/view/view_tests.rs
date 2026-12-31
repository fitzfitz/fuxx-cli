//! What a page's pointer is on a Mac.

use super::*;

#[test]
fn a_pointer_keeps_its_meaning() {
    assert_eq!(shape("pointer"), CursorStyle::PointingHand);
    assert_eq!(shape("text"), CursorStyle::IBeam);
    assert_eq!(shape("col-resize"), CursorStyle::ResizeColumn);
    for plain in ["default", "wait", "zoom-in", "none", ""] {
        assert_eq!(shape(plain), CursorStyle::Arrow, "{plain}");
    }
}
