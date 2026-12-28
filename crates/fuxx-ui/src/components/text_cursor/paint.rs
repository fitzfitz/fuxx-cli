//! The cursor's shape and its painting: the trail, the glow and a block under the text, any other
//! shape and the sparks over it. Must not: decide where the cursor is (`CursorSettings::look`).

use alacritty_terminal::vte::ansi::Rgb;
use gpui::{Bounds, BoxShadow, Corners, Pixels, Window, fill, point, px, size};

use fuxx_term::grid::CursorView;

use crate::components::cell_metrics::CellMetrics;
use crate::components::cursor_look::{self, PaintShape};
use crate::theme::{Theme, hsla};

/// The glow around the cursor: its blur and the share of the cursor's colour it takes.
const GLOW_BLUR: f32 = 6.0;
const GLOW_ALPHA: f32 = 0.30;
/// A spark's size.
const SPARK: f32 = 2.0;

/// The cursor as it is drawn over a grid of cells.
pub struct CursorLook {
    /// The cell it is on (a block's letter there takes `text`).
    pub cell: (usize, usize),
    /// How many cells wide it is: 2 on a wide (CJK) character (`cursor_cells`).
    pub(super) cells: usize,
    /// Where it is drawn, in cells (fractional mid-glide).
    pub at: (f32, f32),
    /// Never `Hidden`.
    pub shape: PaintShape,
    pub(super) color: Rgb,
    /// The letter's colour under a full block.
    pub text: Rgb,
    /// The breath: the cursor's opacity.
    pub alpha: f32,
    pub(super) glow: bool,
    /// `(column, row, scale, alpha)` copies under the cursor (`cursor_look::trail`).
    pub(super) trail: Vec<(f32, f32, f32, f32)>,
    /// Each spark's position (pixels from the grid's origin) and alpha.
    pub(super) sparks: Vec<((f32, f32), f32)>,
}

impl CursorLook {
    /// The still 1 px outline in the theme's cursor colour of a terminal that isn't focused
    /// in the key window.
    pub fn outline(c: CursorView, cells: usize, theme: &Theme) -> Self {
        Self {
            cell: (c.col, c.row),
            cells,
            at: (c.col as f32, c.row as f32),
            shape: PaintShape::Hollow,
            color: theme.cursor.unwrap_or(theme.foreground),
            text: theme.background,
            alpha: 1.0,
            glow: false,
            trail: Vec::new(),
            sparks: Vec::new(),
        }
    }

    /// The shape's box with its cell's top-left at `at`, scaled about its middle by `scale`
    /// (the trail's copies): a 2 px bar at the left edge, a 2 px underline at the bottom, the
    /// whole cell for a block or hollow (both halves of a wide character).
    pub fn bounds(&self, at: gpui::Point<Pixels>, m: &CellMetrics, scale: f32) -> Bounds<Pixels> {
        let (cw, lh) = (m.cell_width * self.cells as f32, m.line_height);
        match self.shape {
            PaintShape::Bar => Bounds::new(
                point(at.x, at.y + lh * (1.0 - scale) / 2.0),
                size(px(cursor_look::BAR), lh * scale),
            ),
            PaintShape::Underline => Bounds::new(
                point(
                    at.x + cw * (1.0 - scale) / 2.0,
                    at.y + lh - px(cursor_look::BAR),
                ),
                size(cw * scale, px(cursor_look::BAR)),
            ),
            _ => Bounds::new(
                point(
                    at.x + cw * (1.0 - scale) / 2.0,
                    at.y + lh * (1.0 - scale) / 2.0,
                ),
                size(cw * scale, lh * scale),
            ),
        }
    }

    /// Paint the shape in `bounds` at opacity `alpha`.
    pub(super) fn paint(&self, bounds: Bounds<Pixels>, alpha: f32, window: &mut Window) {
        let color = hsla(self.color).opacity(alpha);
        match self.shape {
            PaintShape::Hollow => {
                window.paint_quad(gpui::outline(bounds, color, gpui::BorderStyle::Solid))
            }
            _ => window.paint_quad(fill(bounds, color)),
        }
    }
}

/// The cursor's parts under the text, on cells from `origin`: its trail, its glow and a block.
pub fn paint_cursor_under(
    c: &CursorLook,
    origin: gpui::Point<Pixels>,
    m: &CellMetrics,
    window: &mut Window,
) {
    let at_cells =
        |(x, y): (f32, f32)| point(origin.x + m.cell_width * x, origin.y + m.line_height * y);
    for &(x, y, scale, alpha) in &c.trail {
        c.paint(
            c.bounds(at_cells((x, y)), m, scale),
            alpha * c.alpha,
            window,
        );
    }
    let shape = c.bounds(at_cells(c.at), m, 1.0);
    if c.glow {
        window.paint_drop_shadows(
            shape,
            Corners::default(),
            &[BoxShadow {
                color: hsla(c.color).opacity(GLOW_ALPHA * c.alpha),
                offset: point(px(0.0), px(0.0)),
                blur_radius: px(GLOW_BLUR),
                spread_radius: px(0.0),
                inset: false,
            }],
        );
    }
    if c.shape == PaintShape::Block {
        c.paint(shape, c.alpha, window);
    }
}

/// The cursor's parts over the text: any shape but a block, and its sparks.
pub fn paint_cursor_over(
    c: &CursorLook,
    origin: gpui::Point<Pixels>,
    m: &CellMetrics,
    window: &mut Window,
) {
    let at_cells =
        |(x, y): (f32, f32)| point(origin.x + m.cell_width * x, origin.y + m.line_height * y);
    if c.shape != PaintShape::Block {
        c.paint(c.bounds(at_cells(c.at), m, 1.0), c.alpha, window);
    }
    let dot = px(SPARK);
    for &((x, y), alpha) in &c.sparks {
        window.paint_quad(fill(
            Bounds::new(
                point(origin.x + px(x) - dot / 2.0, origin.y + px(y) - dot / 2.0),
                size(dot, dot),
            ),
            hsla(c.color).opacity(alpha),
        ));
    }
}
