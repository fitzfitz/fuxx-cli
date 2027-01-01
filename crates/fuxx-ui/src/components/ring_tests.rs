use std::f32::consts::{FRAC_PI_2, TAU};

use super::*;

const TOP: f32 = -FRAC_PI_2;

fn to(used: u8) -> f32 {
    let (from, to) = arc_of(used).expect("an arc");
    assert_eq!(from, TOP, "{used}: from the top");
    to - from
}

#[test]
fn the_arc_is_the_used_share_of_a_turn() {
    assert!((to(25) - TAU / 4.0).abs() < 1e-5);
    assert!((to(50) - TAU / 2.0).abs() < 1e-5);
    assert!(to(1) > 0.0);
}

#[test]
fn nothing_used_has_no_arc() {
    assert_eq!(arc_of(0), None);
}

#[test]
fn it_never_goes_round_twice() {
    for used in [100, 101, 255] {
        assert!((to(used) - TAU).abs() < 1e-5, "{used}");
    }
}

/// How much of each pixel (two to a point, as GPUI rasterises it) `used` percent's drawing covers, 0 to 255, and its side.
fn drawn(used: u8) -> (usize, Vec<u8>) {
    let svg = arc_svg(used, 18.0, 1.75).expect("a drawing");
    let renderer = gpui::SvgRenderer::new(std::sync::Arc::new(()));
    let image = renderer
        .render_single_frame(svg.as_bytes(), 1.0)
        .expect("it reads");
    let side = image.size(0).width.0 as usize;
    let alpha = image.as_bytes(0).expect("a frame").chunks(4);
    (side, alpha.map(|p| p[3]).collect())
}

#[test]
fn each_share_is_drawn_clockwise_from_the_top() {
    // The middle of the line at 12:30, 3, 6, 9 and 11:30.
    let inked = |used: u8| {
        let (side, alpha) = drawn(used);
        assert_eq!(side, 36);
        [15.0f32, 90.0, 180.0, 270.0, 345.0].map(|turn| {
            let (sin, cos) = turn.to_radians().sin_cos();
            let (x, y) = (18.0 + 16.25 * sin, 18.0 - 16.25 * cos);
            alpha[y as usize * side + x as usize] > 200
        })
    };
    assert_eq!(inked(10), [true, false, false, false, false]);
    assert_eq!(inked(30), [true, true, false, false, false]);
    assert_eq!(inked(50), [true, true, true, false, false]);
    assert_eq!(inked(51), [true, true, true, false, false]);
    assert_eq!(inked(77), [true, true, true, true, false]);
    assert_eq!(inked(99), [true; 5]);
    assert_eq!(inked(100), [true; 5]);
}

#[test]
fn nothing_used_draws_nothing() {
    assert_eq!(arc_svg(0, 18.0, 1.75), None);
}
