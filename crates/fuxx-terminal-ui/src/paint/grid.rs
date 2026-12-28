//! A terminal's screen painted: where the grid lies in its pane, its cells and cursor, and the command blocks' bars
//! beside it. Must not: hold a terminal or a view.

use super::lines::{paint_line_backgrounds, paint_line_text};
use crate::blocks as block_view;
use crate::blocks::{BAR_END_GAP, BAR_RADIUS, GUTTER_BAR, GUTTER_BAR_ACTIVE, GutterHit};
use alacritty_terminal::index::{Point, Side};
use fuxx_term::grid;
use fuxx_term::grid::GridSnapshot;
use fuxx_term::mouse;
use fuxx_term::term_dims::TermDims;
use fuxx_ui::components::cell_metrics::CellMetrics;
use fuxx_ui::components::cursor_look::PaintShape;
use fuxx_ui::components::text_cursor::{CursorLook, paint_cursor_over, paint_cursor_under};
use fuxx_ui::theme::tokens::size as ui_size;
use fuxx_ui::theme::{Theme, UiColors, hsla, mix};
use gpui::{App, Bounds, Corners, Pixels, Window, fill, point, px, size};

/// The space inside a terminal's padding (16 px sides, 12 px top and bottom; 12 and 10 in a
/// split). The grid is fitted into it (`GridLayout::fit`); the padding is painted with the
/// background.
pub(crate) fn inset(bounds: Bounds<Pixels>, split: bool) -> Bounds<Pixels> {
    let (x, y) = if split {
        ui_size::SPLIT_TERMINAL_PADDING
    } else {
        ui_size::TERMINAL_PADDING
    };
    let (x, y) = (px(x), px(y));
    Bounds::new(
        bounds.origin + point(x, y),
        size(
            (bounds.size.width - x * 2.0).max(px(0.0)),
            (bounds.size.height - y * 2.0).max(px(0.0)),
        ),
    )
}

/// Where the grid was last painted, for turning mouse positions into grid points.
#[derive(Clone, Copy)]
pub(crate) struct GridLayout {
    pub(crate) origin: gpui::Point<Pixels>,
    pub(crate) cell_width: Pixels,
    pub(crate) line_height: Pixels,
    pub(crate) dims: TermDims,
}

impl GridLayout {
    /// The grid that fits `area` (see `inset`): as many whole cells as fit, with the pixels left
    /// over shared evenly on either side.
    pub(crate) fn fit(area: Bounds<Pixels>, cell_width: Pixels, line_height: Pixels) -> Self {
        let dims = dims_for(area, cell_width, line_height);
        let spare_x = (area.size.width - cell_width * dims.cols as f32).max(px(0.0));
        let spare_y = (area.size.height - line_height * dims.rows as f32).max(px(0.0));
        Self {
            origin: area.origin + point(spare_x / 2.0, spare_y / 2.0),
            cell_width,
            line_height,
            dims,
        }
    }

    /// The grid point and cell side under a window position; `display_offset` is the live
    /// scrollback offset. Always in range: clamped to `dims`.
    pub(crate) fn grid_point(
        &self,
        pos: gpui::Point<Pixels>,
        display_offset: usize,
    ) -> (Point, Side) {
        let rel = pos - self.origin;
        mouse::grid_point(
            f32::from(rel.x),
            f32::from(rel.y),
            f32::from(self.cell_width),
            f32::from(self.line_height),
            self.dims,
            display_offset,
        )
    }
}

/// The terminal's size for a pane of `bounds` (M11ab): in card view the live box's inside at
/// its tallest (`cards::card_dims`), otherwise the cells that fit inside the padding.
pub(crate) fn pane_dims(
    cards: bool,
    bounds: Bounds<Pixels>,
    split: bool,
    cell_width: Pixels,
    line_height: Pixels,
) -> TermDims {
    if cards {
        crate::cards::card_dims(
            bounds.size,
            split,
            f32::from(cell_width),
            f32::from(line_height),
        )
    } else {
        GridLayout::fit(inset(bounds, split), cell_width, line_height).dims
    }
}

/// How many whole cells fit in `area` (at least 2 columns and 1 row).
pub(crate) fn dims_for(area: Bounds<Pixels>, cell_width: Pixels, line_height: Pixels) -> TermDims {
    TermDims {
        cols: ((area.size.width / cell_width).floor() as usize).max(2),
        rows: ((area.size.height / line_height).floor() as usize).max(1),
    }
}

/// What the last paint drew of the command blocks (M11l), for the hover, the chip and gutter
/// presses: the bars' hit areas, the blocks they belong to, and where the gutter and the grid
/// are (window points). Empty with `command-blocks` off and on the alternate screen.
#[derive(Default)]
pub(crate) struct GutterPaint {
    /// The bars drawn; each `id_index` points into `blocks`.
    pub(crate) hits: Vec<GutterHit>,
    /// The frame's blocks (taken from its snapshot), the top of each one's command row, where
    /// its chip opens, and the column of a right prompt on that row (`block_view::right_run`).
    pub(crate) blocks: Vec<grid::BlockView>,
    pub(crate) cmd_tops: Vec<Pixels>,
    pub(crate) runs: Vec<Option<usize>>,
    /// A cell's width and a row's height.
    pub(crate) cell: (Pixels, Pixels),
    /// The gutter strip: from the pane's left edge to the grid's.
    pub(crate) strip: (Pixels, Pixels),
    pub(crate) pane: Bounds<Pixels>,
    pub(crate) grid: Bounds<Pixels>,
}

impl GutterPaint {
    /// The block whose bar is under window position `pos`, if any.
    pub(crate) fn hit(&self, pos: gpui::Point<Pixels>) -> Option<&grid::BlockView> {
        if pos.x < self.strip.0 || pos.x >= self.strip.1 {
            return None;
        }
        let hit = block_view::hit_at(&self.hits, f32::from(pos.y))?;
        self.blocks.get(hit.id_index)
    }

    /// Block `id`, if its bar was drawn, its command row's top and that row's right prompt.
    pub(crate) fn drawn(&self, id: &str) -> Option<(&grid::BlockView, Pixels, Option<usize>)> {
        self.hits
            .iter()
            .map(|h| h.id_index)
            .find(|&i| self.blocks[i].id == id)
            .map(|i| (&self.blocks[i], self.cmd_tops[i], self.runs[i]))
    }
}

/// The command blocks a frame draws (M11l), taken from its snapshot: in viewport rows.
pub(crate) struct BlockMarks<'a> {
    pub(crate) blocks: Vec<grid::BlockView>,
    /// Each block's right prompt on its command row (`block_view::right_run`), when the row
    /// is in view.
    pub(crate) runs: Vec<Option<usize>>,
    /// The grid's columns and rows.
    pub(crate) dims: (usize, usize),
    pub(crate) split: bool,
    pub(crate) hovered: Option<&'a str>,
}

impl BlockMarks<'_> {
    /// Paint the bars in the left padding, and say where they are. `bounds` is the pane, `origin` the grid's first cell.
    pub(crate) fn paint(
        self,
        ui: &UiColors,
        m: &CellMetrics,
        bounds: Bounds<Pixels>,
        origin: gpui::Point<Pixels>,
        window: &mut Window,
    ) -> GutterPaint {
        let (cols, rows) = self.dims;
        let grid = Bounds::new(
            origin,
            size(m.cell_width * cols as f32, m.line_height * rows as f32),
        );
        let row_y = |r: i32| origin.y + m.line_height * r as f32;
        let centre = origin.x - px(block_view::gutter_x(self.split));
        let mut painted = GutterPaint {
            strip: (bounds.left(), origin.x),
            pane: bounds,
            grid,
            runs: self.runs,
            cell: (m.cell_width, m.line_height),
            ..GutterPaint::default()
        };
        for (i, b) in self.blocks.iter().enumerate() {
            painted.cmd_tops.push(row_y(b.cmd_row));
            let Some((top, bottom)) = block_view::bar_rows(b, rows) else {
                continue;
            };
            let active = b.chosen || self.hovered == Some(b.id.as_str());
            let width = px(if active {
                GUTTER_BAR_ACTIVE
            } else {
                GUTTER_BAR
            });
            let color = match b.chosen {
                true => ui.accent,
                false => block_view::bar_color(b.outcome, ui),
            };
            let (y0, y1) = (row_y(top), row_y(bottom + 1));
            let bar = Bounds::new(
                point(centre - width / 2.0, y0 + px(BAR_END_GAP)),
                size(width, (y1 - y0 - px(2.0 * BAR_END_GAP)).max(px(0.0))),
            );
            window.paint_quad(fill(bar, hsla(color)).corner_radii(px(BAR_RADIUS)));
            painted.hits.push(GutterHit {
                id_index: i,
                top: f32::from(y0),
                bottom: f32::from(y1),
            });
        }
        painted.blocks = self.blocks;
        painted
    }
}

/// Paint `snap` with its first cell at `origin`, over `bounds` (the whole pane, padding
/// included) filled with the theme background, and `cursor` over it: its trail and glow under
/// the text, a block under its letter (which takes the block's text colour), any other shape
/// over the text, then the sparks. `under_text` paints over the cells' backgrounds, before the
/// cursor and the text.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_grid(
    mut snap: GridSnapshot,
    theme: &Theme,
    m: &CellMetrics,
    bounds: Bounds<Pixels>,
    origin: gpui::Point<Pixels>,
    cursor: Option<CursorLook>,
    under_text: impl FnOnce(&mut Window),
    window: &mut Window,
    cx: &mut App,
) {
    // Its bottom corners rounded with the card's (M11i; `CARD_RADIUS`, 14 since M11al): the
    // padding keeps the cells out of them, so nothing square shows past the card's edge. A
    // pane away from the card's corners rounds too, onto the card's own colour (§3.4).
    let corner = px(ui_size::CARD_RADIUS);
    window.paint_quad(fill(bounds, hsla(theme.background)).corner_radii(Corners {
        bottom_left: corner,
        bottom_right: corner,
        ..Corners::default()
    }));

    // A block on its cell: the letter there turns the block's text colour, as much as the
    // block shows through its breath.
    if let Some(c) = &cursor
        && c.shape == PaintShape::Block
        && c.at == (c.cell.0 as f32, c.cell.1 as f32)
        && let Some(cell) = snap
            .lines
            .get_mut(c.cell.1)
            .and_then(|l| l.get_mut(c.cell.0))
    {
        cell.fg = mix(cell.fg, c.text, c.alpha);
    }

    paint_line_backgrounds(&snap.lines, theme, m, origin, window);
    // Over the cells' backgrounds, under the cursor and the text (M11l's command blocks).
    under_text(window);

    if let Some(c) = &cursor {
        paint_cursor_under(c, origin, m, window);
    }

    paint_line_text(&snap.lines, m, origin, window, cx);

    if let Some(c) = &cursor {
        paint_cursor_over(c, origin, m, window);
    }
}

#[cfg(test)]
#[path = "grid_tests.rs"]
mod tests;
