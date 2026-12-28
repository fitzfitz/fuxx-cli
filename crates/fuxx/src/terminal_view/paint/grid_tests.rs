use gpui::{Bounds, point, px, size};

use super::{GridLayout, inset, pane_dims};

/// M11ab: in card view the terminal takes the live box's inside (`card_dims`); otherwise
/// today's fit inside the padding.
#[test]
fn card_mode_resizes_to_the_box() {
    let bounds = Bounds::new(point(px(0.0), px(0.0)), size(px(1000.0), px(700.0)));
    for split in [false, true] {
        assert_eq!(
            pane_dims(true, bounds, split, px(8.0), px(17.0)),
            fuxx_terminal_ui::cards::card_dims(bounds.size, split, 8.0, 17.0)
        );
        assert_eq!(
            pane_dims(false, bounds, split, px(8.0), px(17.0)),
            GridLayout::fit(inset(bounds, split), px(8.0), px(17.0)).dims
        );
    }
}

#[test]
fn inset_balances_leftover() {
    let bounds = Bounds::new(point(px(0.0), px(0.0)), size(px(400.0), px(300.0)));
    // 28 px sides, 22 px top and bottom; 20 and 14 in a split.
    assert_eq!(
        inset(bounds, false),
        Bounds::new(point(px(28.0), px(22.0)), size(px(344.0), px(256.0)))
    );
    assert_eq!(
        inset(bounds, true),
        Bounds::new(point(px(20.0), px(14.0)), size(px(360.0), px(272.0)))
    );
    // 9 x 17 cells: 38 columns use 342 of 344 px, 15 rows 255 of 256. What's left over is
    // shared evenly, so the grid sits 1 px further in on each side, half a px top and bottom.
    let grid = GridLayout::fit(inset(bounds, false), px(9.0), px(17.0));
    assert_eq!((grid.dims.cols, grid.dims.rows), (38, 15));
    assert_eq!(grid.origin, point(px(29.0), px(22.5)));
    let right = bounds.size.width - (grid.origin.x + grid.cell_width * 38.0);
    let bottom = bounds.size.height - (grid.origin.y + grid.line_height * 15.0);
    assert_eq!((right, bottom), (px(29.0), px(22.5)));
}

#[test]
fn hit_testing_uses_the_inset_origin() {
    // A pane right of a 220 px sidebar: 544 x 356 inside the padding, 8 x 17 cells, so
    // 68 x 20 cells with 0 and 16 px left over; the grid starts at (248, 30).
    let bounds = Bounds::new(point(px(220.0), px(0.0)), size(px(600.0), px(400.0)));
    let grid = GridLayout::fit(inset(bounds, false), px(8.0), px(17.0));
    assert_eq!((grid.dims.cols, grid.dims.rows), (68, 20));
    assert_eq!(grid.origin, point(px(248.0), px(30.0)));
    let at = |x: f32, y: f32| {
        let (p, _) = grid.grid_point(point(px(x), px(y)), 0);
        (p.column.0, p.line.0)
    };
    // Just inside cell (3, 2).
    assert_eq!(at(248.0 + 3.0 * 8.0 + 1.0, 30.0 + 2.0 * 17.0 + 1.0), (3, 2));
    // In the padding, left of and above the grid: the first cell, not the second.
    assert_eq!(at(235.0, 10.0), (0, 0));
    // The last cell's far edge.
    assert_eq!(
        at(248.0 + 68.0 * 8.0 - 1.0, 30.0 + 20.0 * 17.0 - 1.0),
        (67, 19)
    );
    // In a split the padding is 20 and 14: 560 x 372 inside, 70 x 21 cells with 0 and 15 px
    // left over; the grid starts at (240, 21.5).
    let grid = GridLayout::fit(inset(bounds, true), px(8.0), px(17.0));
    assert_eq!((grid.dims.cols, grid.dims.rows), (70, 21));
    assert_eq!(grid.origin, point(px(240.0), px(21.5)));
}
