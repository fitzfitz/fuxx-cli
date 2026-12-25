use gpui::{Bounds, point, px, size};

use super::*;

fn window(w: f32, h: f32) -> Bounds<Pixels> {
    Bounds::new(point(px(0.0), px(0.0)), size(px(w), px(h)))
}

/// Values from the context menu's own placement (`context_menu::place`, now the kit's).
#[test]
fn at_flips_up_and_left_near_the_edges() {
    let menu = size(px(220.0), px(200.0));
    let w = window(1000.0, 800.0);
    // Room below and right: at the pointer.
    assert_eq!(
        flip_at(point(px(100.0), px(100.0)), menu, w, px(8.0)),
        point(px(100.0), px(100.0))
    );
    // Near the bottom right: flipped up and left, its corner at the pointer.
    assert_eq!(
        flip_at(point(px(900.0), px(700.0)), menu, w, px(8.0)),
        point(px(680.0), px(500.0))
    );
}

#[test]
fn snap_keeps_8pt_from_the_window() {
    let w = window(1000.0, 800.0);
    // No room either way down (taller than both halves): held 8 from the top.
    let tall = size(px(220.0), px(790.0));
    assert_eq!(
        flip_at(point(px(100.0), px(300.0)), tall, w, px(8.0)).y,
        px(8.0)
    );
    // Flipped left wouldn't fit either: held 8 from the right edge.
    let narrow = window(300.0, 800.0);
    let menu = size(px(220.0), px(100.0));
    assert_eq!(
        flip_at(point(px(150.0), px(100.0)), menu, narrow, px(8.0)).x,
        px(72.0)
    );
}

/// The five top panels sit 48 pt down the window.
#[test]
fn top_centre_is_48pt_down() {
    assert_eq!(TOP_PANEL_TOP, px(48.0));
}
