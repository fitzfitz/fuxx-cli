use std::sync::Arc;

use fuxx_term::term_colors::hex;
use fuxx_ui::theme::Theme;
use gpui::{Image, ImageFormat, SvgRenderer};

use super::*;

#[test]
fn a_bmp_reads_back() {
    let cells = [0x112233, 0x445566, 0x778899, 0xaabbcc].map(hex);
    // Three pixels a cell: a row of 18 bytes, filled up to 20.
    let image = Image::from_bytes(ImageFormat::Bmp, bmp(&cells, 2, 3));
    let image = image
        .to_image_data(SvgRenderer::new(Arc::new(())))
        .expect("a picture");
    let size = image.size(0);
    assert_eq!((size.width.0, size.height.0), (6, 6));
    let pixels = image.as_bytes(0).expect("its pixels");
    for y in 0..6 {
        for x in 0..6 {
            let at = (y * 6 + x) * 4;
            let cell = cells[y / 3 * 2 + x / 3];
            assert_eq!(pixels[at..at + 4], [cell.b, cell.g, cell.r, 255], "{x} {y}");
        }
    }
}

#[test]
fn the_next_quarter() {
    let at = |h: i64, m: i64, s: i64| h * 3600 + m * 60 + s;
    assert_eq!(until_next(at(17, 14, 59)), 1);
    assert_eq!(until_next(at(17, 15, 0)), 900);
    assert_eq!(quarter(at(17, 14, 59), 0), Quarter(68));
    assert_eq!(quarter(at(17, 15, 0), 0), Quarter(69));
    assert_eq!(quarter(at(23, 0, 0), 7 * 3600), Quarter(24), "your clock");
    assert_eq!(quarter(at(1, 0, 0), -2 * 3600), Quarter(92));
}

fn key() -> Key {
    Key {
        columns: 200,
        rows: 80,
        cell_px: 8,
        colors: SceneColors::of(&Theme::default()),
        quarter: Quarter(68),
        clear: Some(20),
    }
}

#[test]
fn made_again_only_when_it_must() {
    let was = key();
    assert_eq!(turn(None, &was), Turn::Now, "the first");
    assert_eq!(turn(Some(&was), &was), Turn::Keep);
    let wider = Key {
        columns: 201,
        ..key()
    };
    let higher = Key {
        rows: 81,
        clear: Some(21),
        ..key()
    };
    let sharper = Key {
        cell_px: 4,
        ..key()
    };
    for size in [wider, higher, sharper] {
        assert_eq!(turn(Some(&was), &size), Turn::Settled, "once a drag ends");
    }
    let mut other = key();
    other.colors.sun = hex(0x123456);
    let later = Key {
        quarter: Quarter(69),
        ..key()
    };
    let words = Key {
        clear: None,
        ..key()
    };
    for now in [other, later, words] {
        assert_eq!(turn(Some(&was), &now), Turn::Now);
    }
}
