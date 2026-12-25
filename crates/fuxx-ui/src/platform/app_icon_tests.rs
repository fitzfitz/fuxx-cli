use super::*;

#[test]
fn the_dock_picture_is_the_512_px_icon() {
    // A PNG: its signature, then the IHDR chunk's width and height (big-endian) at bytes 16..24.
    assert_eq!(&PNG[..8], b"\x89PNG\r\n\x1a\n");
    let side = |at: usize| u32::from_be_bytes(PNG[at..at + 4].try_into().unwrap());
    assert_eq!((side(16), side(20)), (512, 512));
}
