//! The sizes and places of the column's items, what of the typing row shows, and the terminal's own
//! size in a pane. Must not: read the terminal.

use alacritty_terminal::index::Line;
use gpui::{Bounds, Pixels, Size, point, px, size};

use fuxx_term::grid::CellView;
use fuxx_term::term_dims::TermDims;
use fuxx_ui::components::folder_tab::{EDGE, OUTER_INSET, TAB_PAD, TAB_RISE};
use fuxx_ui::theme::tokens::size as ui_size;

use super::{Card, FOLD_OVER, Item, shown};
use crate::blocks::right_run;

/// The rework's sizes (note 88 "Rework"), points: a 1 pt edge; the card surface's padding and
/// the gap above its output; the composer: the context row, the inner box 3 pt in from the outer
/// box's sides and bottom (5 until the chores after the rework), its padding.
pub const SURF_PAD_TOP: f32 = 8.0;
pub const SURF_PAD_X: f32 = 12.0;
pub const SURF_PAD_BOTTOM: f32 = 10.0;
pub const OUT_GAP: f32 = 4.0;
/// From the composer's top to its inner box: the tab's rise, the box's edge, and the box's gap
/// (`OUTER_INSET`), so the gap on top matches the sides (your report, 2026-11-22).
pub const CTX_ROW: f32 = TAB_RISE + OUTER_INSET;
/// The cells `❯ ` takes in front of the typing: the rows under the first hang this far in.
pub const INDENT_COLS: usize = 2;
pub const INNER_PAD_X: f32 = 14.0;
pub const INNER_PAD_Y: f32 = 12.0;
/// The composer's height beside its rows: the outer box's edges, the context row, the inner
/// box's edges and padding, and its inset at the bottom.
pub const COMPOSER_FRAME: f32 = EDGE + CTX_ROW + 2.0 * INNER_PAD_Y + OUTER_INSET + EDGE;

/// A card's header line (UI text), points.
pub const HEADER_H: f32 = 18.0;
/// Between items, points.
pub const CARD_GAP: f32 = 14.0;

/// A card's height: its header, its command's lines, and its panel (the rows shown, the fold
/// row when the output is long enough to fold, its padding and edge).
pub fn card_height(card: &Card, unfolded: bool, line_h: f32) -> f32 {
    let cmd_lines = match &card.cmd {
        Some(cmd) => cmd.lines().count().max(1),
        None => (card.cmd_rows.1.0 - card.cmd_rows.0.0 + 1).max(1) as usize,
    };
    let mut height = SURF_PAD_TOP + HEADER_H + cmd_lines as f32 * line_h + SURF_PAD_BOTTOM;
    if let Some(output) = card.output {
        let lines = (output.1.0 - output.0.0 + 1).max(0) as usize;
        let s = shown(output, unfolded);
        let rows = (s.bottom.0 - s.top.0 + 1).max(0) as usize + usize::from(lines > FOLD_OVER);
        height += OUT_GAP + rows as f32 * line_h;
    }
    height
}

/// An item's height.
pub fn item_height(item: &Item, unfolded: bool, line_h: f32) -> f32 {
    let rows = |top: Line, bottom: Line| (bottom.0 - top.0 + 1).max(0) as f32 * line_h;
    match item {
        Item::Card(card) => card_height(card, unfolded, line_h),
        Item::Earlier { top, bottom } | Item::Loose { top, bottom } => rows(*top, *bottom),
        Item::Live { top, bottom, .. } => COMPOSER_FRAME + rows(*top, *bottom),
    }
}

/// An item placed in the column: its top from the column's top, and its height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub top: f32,
    pub height: f32,
}

/// Every item placed top to bottom, `CARD_GAP` apart (`unfolded`: a card id is unfolded), and
/// the column's whole height.
pub fn layout(items: &[Item], unfolded: &dyn Fn(&str) -> bool, line_h: f32) -> (Vec<Placed>, f32) {
    let mut top = 0.0;
    let mut placed = Vec::with_capacity(items.len());
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            top += CARD_GAP;
        }
        let open = matches!(item, Item::Card(c) if unfolded(&c.id));
        let height = item_height(item, open, line_h);
        placed.push(Placed { top, height });
        top += height;
    }
    (placed, top)
}

/// Where the first live row is drawn from (rework): `from` the column the typing starts at (0
/// when unknown), and `cut` where your prompt's right-hand part starts (a run after two blank
/// cells reaching the line's end, as zsh right-aligns it), when there is one past `from`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Crop {
    pub from: usize,
    pub cut: Option<usize>,
}

pub fn crop(line: &[CellView], input_col: Option<usize>, cursor_col: Option<usize>) -> Crop {
    let blank = |c: &CellView| (c.ch == ' ' || c.ch == '\0') && !c.spacer;
    let from = input_col.unwrap_or(0).min(line.len());
    let end = line.iter().rposition(|c| !blank(c));
    let at_edge = end.is_some_and(|e| e + 2 >= line.len());
    // Nothing you typed is cut (review #3): the cursor must be on this row (the typing hasn't
    // wrapped on), and the right part start past it.
    let cut = right_run(line, blank)
        .filter(|&start| at_edge && start > from && cursor_col.is_some_and(|c| start > c));
    Crop { from, cut }
}

/// Which of `rows` rows (the first at `top`, `line_h` apart) touch the `clip` span (`top`,
/// `bottom`): only those are read and painted.
pub fn visible_rows(
    top: f32,
    rows: usize,
    line_h: f32,
    clip: (f32, f32),
) -> std::ops::Range<usize> {
    let first = ((clip.0 - top) / line_h).floor().max(0.0) as usize;
    let end = ((clip.1 - top) / line_h).ceil().max(0.0) as usize;
    first.min(rows)..end.min(rows)
}

/// The right-hand part a crop cut at `cut`: its first column and its cells' text, kept so it
/// stays cut while zsh keeps it with a single blank before it (`remembered_cut`).
pub fn seen_right_side(line: &[CellView], cut: Option<usize>) -> Option<(usize, String)> {
    let start = cut?;
    Some((start, line.get(start..)?.iter().map(|c| c.ch).collect()))
}

/// Where to cut a typing row by the right-hand part `seen` for this prompt: its column while the
/// cursor is on the row left of it and the cells from there are exactly what was seen.
pub fn remembered_cut(
    line: &[CellView],
    cursor_col: Option<usize>,
    seen: &(usize, String),
) -> Option<usize> {
    let (start, text) = seen;
    let now: String = line.get(*start..)?.iter().map(|c| c.ch).collect();
    (cursor_col.is_some_and(|c| c < *start) && now == *text).then_some(*start)
}

/// The composer tab's width for a row of pills `pills_w` wide in a box `box_w` wide: its edges
/// and `TAB_PAD` round the pills, never wider than the box less 48; none without pills.
pub fn composer_tab(pills_w: f32, box_w: f32) -> Option<f32> {
    (pills_w > 0.0).then(|| (2.0 * EDGE + 2.0 * TAB_PAD + pills_w).min(box_w - 48.0))
}

/// The scroll for a column that grew from `old_total` to `total` (final review #4): scrolled up,
/// it grows by as much, so what you read stays put; at the bottom it stays at the bottom.
pub fn keep_view(scroll: f32, old_total: f32, total: f32) -> f32 {
    if scroll <= 0.0 || old_total <= 0.0 {
        return scroll;
    }
    (scroll + total - old_total).max(0.0)
}

/// Shift+Page Up (`up`) / Down in card view (final review #6): a view's height, within
/// `0..=max`.
pub fn page(scroll: f32, view: f32, max: f32, up: bool) -> f32 {
    let step = if up { view } else { -view };
    (scroll + step).clamp(0.0, max.max(0.0))
}

/// The scroll (from the column's bottom) that shows a card at `top`, `height` tall, in a
/// column `total` tall seen through a view `view` tall, now scrolled `scroll`: unchanged when
/// it's in view, else its top at the view's top (as far as the column goes).
pub fn reveal(top: f32, height: f32, total: f32, view: f32, scroll: f32) -> f32 {
    let (shown_top, shown_bottom) = (total - view - scroll, total - scroll);
    if top >= shown_top && top + height <= shown_bottom {
        return scroll;
    }
    (total - view - top).clamp(0.0, (total - view).max(0.0))
}

/// The space inside a terminal's padding (16 px sides, 12 px top and bottom; 12 and 10 in a
/// split). The grid is fitted into it (`GridLayout::fit`); the padding is painted with the
/// background.
pub fn inset(bounds: Bounds<Pixels>, split: bool) -> Bounds<Pixels> {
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

/// The terminal's size in card view (note 88 §4, Settled 4): the live box's inside at its
/// tallest, the pane less its padding (`inset`), the chips row, and the box's
/// edge and padding on each side.
pub fn card_dims(pane: Size<Pixels>, split: bool, cell_w: f32, line_h: f32) -> TermDims {
    let (pad_x, pad_y) = if split {
        ui_size::SPLIT_TERMINAL_PADDING
    } else {
        ui_size::TERMINAL_PADDING
    };
    let side = 2.0 * (EDGE + OUTER_INSET + INNER_PAD_X);
    let w = f32::from(pane.width) - 2.0 * pad_x - side;
    let h = f32::from(pane.height) - 2.0 * pad_y - COMPOSER_FRAME;
    TermDims {
        // Less the `❯ ` the typing rows hang under, so a row shifted by it still fits.
        cols: ((w / cell_w).floor().max(0.0) as usize)
            .saturating_sub(INDENT_COLS)
            .max(2),
        rows: ((h / line_h).floor().max(0.0) as usize).max(1),
    }
}

#[cfg(test)]
#[path = "layout_tests.rs"]
mod tests;
