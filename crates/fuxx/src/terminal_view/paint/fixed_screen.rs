//! A fixed screen painted the way a pane draws its own (the Preferences preview). Must not: run a program.

use super::grid::{GridLayout, paint_grid};
use fuxx_term::grid::GridSnapshot;
use fuxx_term::term_dims::TermDims;
use fuxx_terminal_ui::cards::inset;
use fuxx_ui::components::cell_metrics::CellMetrics;
use fuxx_ui::components::text_cursor::{CursorLook, cursor_cells};
use fuxx_ui::theme::Theme;
use fuxx_ui::typeface::Typeface;
use gpui::{App, Bounds, Pixels, Window};

/// Paint a fixed screen over `bounds` the way a pane draws its own: the configured font and
/// size, the pane's padding, and `theme`'s colours. `screen` makes it for the grid that fits
/// (see `grid::fixed_screen`). The Preferences preview.
pub fn paint_fixed_screen(
    theme: &Theme,
    bounds: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
    screen: impl FnOnce(TermDims) -> GridSnapshot,
) {
    let metrics = CellMetrics::measure(Typeface::get(cx), window);
    let grid = GridLayout::fit(
        inset(bounds, false),
        metrics.cell_width,
        metrics.line_height,
    );
    let snap = screen(grid.dims);
    let look = snap
        .cursor
        .filter(|c| c.row < snap.rows && c.col < snap.cols)
        .map(|c| CursorLook::outline(c, cursor_cells(&snap.lines[c.row], c.col), theme));
    paint_grid(
        snap,
        theme,
        &metrics,
        bounds,
        grid.origin,
        look,
        |_| {},
        window,
        cx,
    );
}
