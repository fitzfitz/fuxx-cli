//! A streamed picture against what is drawn.

use super::*;

/// 32 by 16: red on the left, blue on the right.
const RED_BLUE: &[u8] = include_bytes!("red_blue.jpg");

/// The brightness (Y) and the colours (Cb, Cr) `across` the middle of `picture`.
fn seen(picture: &Picture, across: usize) -> [u8; 3] {
    let buffer = &picture.0;
    buffer.lock_base_address(1);
    let middle = buffer.get_height() / 2;
    // SAFETY: inside the two planes of a locked buffer: a byte a pixel, then two for every second pixel and line.
    let seen = unsafe {
        let line = |plane, at| {
            let start = buffer.get_base_address_of_plane(plane).cast::<u8>();
            start.add(at * buffer.get_bytes_per_row_of_plane(plane))
        };
        let colours = line(1, middle / 2).add(across / 2 * 2);
        [*line(0, middle).add(across), *colours, *colours.add(1)]
    };
    buffer.unlock_base_address(1);
    seen
}

fn is_near(seen: [u8; 3], wants: [u8; 3]) -> bool {
    seen.iter().zip(wants).all(|(a, b)| a.abs_diff(b) < 8)
}

#[test]
fn a_picture_keeps_its_size_and_colours() {
    let picture = Decoder::default().decode(RED_BLUE).expect("a picture");
    assert_eq!((picture.0.get_width(), picture.0.get_height()), (32, 16));
    let format = picture.0.get_pixel_format();
    assert_eq!(
        format, kCVPixelFormatType_420YpCbCr8BiPlanarFullRange,
        "GPUI draws no other"
    );
    let (left, right) = (seen(&picture, 6), seen(&picture, 26));
    assert!(is_near(left, [76, 85, 255]), "red: {left:?}");
    assert!(is_near(right, [29, 255, 107]), "blue: {right:?}");
}

#[test]
fn what_is_no_picture_is_none() {
    let mut decoder = Decoder::default();
    for bytes in [&b""[..], b"\xff\xd8", b"\x89PNG\r\n", &RED_BLUE[..40]] {
        assert!(decoder.decode(bytes).is_none(), "{bytes:?}");
    }
    assert!(decoder.decode(RED_BLUE).is_some(), "and the next one is");
}
