//! A PNG's size.

use super::*;

#[test]
fn png_size_reads_the_header() {
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    png.extend_from_slice(&1100u32.to_be_bytes());
    png.extend_from_slice(&800u32.to_be_bytes());
    assert_eq!(png_size(&png), Some((1100, 800)));
    assert_eq!(png_size(&png[..20]), None);
    assert_eq!(png_size(b"GIF89a and then some more bytes"), None);
}
