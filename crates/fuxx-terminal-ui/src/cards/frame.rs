//! What one frame of the column paints: only the items in view, only their rows in view read. Must
//! not: paint them.

use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::Line;
use alacritty_terminal::term::Term;
use alacritty_terminal::vte::ansi::CursorShape;

use fuxx_term::blocks::Outcome;
use fuxx_term::grid::{CellView, CursorView, lines_snapshot};
use fuxx_ui::components::folder_tab::EDGE;
use fuxx_ui::icons::Icon;
use fuxx_ui::theme::Theme;

use super::cache::last_text_row;
use super::{
    CTX_ROW, CacheKey, CardsState, Crop, FOLD_OVER, HEADER_H, Header, INNER_PAD_Y, Item, OUT_GAP,
    SURF_PAD_TOP, crop, items_for, keep_view, layout, remembered_cut, seen_right_side, shown,
    visible_rows,
};

/// Rows of cells to paint, the first at `y` (window points).
#[derive(Clone, Debug)]
pub(crate) struct Rows {
    pub(crate) y: f32,
    /// The grid line of `lines[0]`.
    pub(crate) top: Line,
    pub(crate) lines: Vec<Vec<CellView>>,
}

/// One item as the view paints it this frame (window points).
#[derive(Clone, Debug)]
pub(crate) enum Draw {
    /// Earlier or loose rows.
    Plain(Rows),
    Card(CardDraw),
    Live(LiveDraw),
}

/// A card in view.
#[derive(Clone, Debug)]
pub(crate) struct CardDraw {
    pub(crate) id: String,
    pub(crate) y: f32,
    pub(crate) height: f32,
    pub(crate) outcome: Outcome,
    pub(crate) header: Header,
    /// `❯ cmd` when the shell reported it; else the command's rows as printed.
    pub(crate) cmd: Result<String, Rows>,
    pub(crate) panel: Option<Panel>,
    pub(crate) failed: bool,
}

/// The live box in view.
#[derive(Clone, Debug)]
pub(crate) struct LiveDraw {
    /// The composer's top (its outer box; the context row, then the inner box below it).
    pub(crate) y: f32,
    pub(crate) height: f32,
    /// The rows in view, with the cursor among them (rows relative to `rows.y`).
    pub(crate) rows: Rows,
    pub(crate) cursor: Option<CursorView>,
    /// At a prompt whose typing start is known: what of the first row to show (rework).
    pub(crate) crop: Option<Crop>,
}

/// A card's output panel: its box, the fold row (none when not long enough to fold), and the
/// rows in view.
#[derive(Clone, Debug)]
pub(crate) struct Panel {
    pub(crate) y: f32,
    pub(crate) fold: Option<Fold>,
    pub(crate) rows: Rows,
}

/// A fold row: its words and the chevron drawn before them (chore 30: an icon, not a glyph).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Fold {
    pub(crate) words: String,
    pub(crate) chevron: Icon,
}

/// The fold row of an output with `hidden` lines folded away (0: open, it folds back).
pub(crate) fn fold_of(hidden: usize) -> Fold {
    match hidden {
        0 => Fold {
            words: "Show less".into(),
            chevron: Icon::ChevronUp,
        },
        n => Fold {
            words: format!("{n} earlier lines"),
            chevron: Icon::ChevronRight,
        },
    }
}

/// What a frame paints (the column's height is kept in `CardsState::total`).
pub(crate) struct CardFrame {
    pub(crate) draws: Vec<Draw>,
}

/// The column for `term` this frame, placed in the view from `view_top` (window points,
/// `view_height` tall): bottom-anchored, scrolled up by `state.scroll` (clamped here), and only
/// the rows in view read.
#[expect(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "one pass over the items in view, all of it read under the terminal's lock"
)]
pub(crate) fn frame<L: EventListener>(
    term: &Term<L>,
    state: &mut CardsState,
    key: CacheKey,
    theme: &Theme,
    line_h: f32,
    (view_top, view_height): (f32, f32),
    utc_offset: i64,
    cursor_shape: Option<(CursorShape, bool)>,
) -> CardFrame {
    state.cache.refresh(term, key);
    let grid = term.grid();
    let (cursor, last_text) = (grid.cursor.point.line, last_text_row(term));
    let items_key = (
        state.cache.generation,
        grid.history_size(),
        cursor.0,
        last_text.0,
        utc_offset,
    );
    if state.items_key != Some(items_key) {
        state.items = items_for(term, &mut state.cache, key, utc_offset);
        state.items_key = Some(items_key);
    }
    let items = std::mem::take(&mut state.items);
    let unfolded = &state.unfolded;
    let (placed, total) = layout(&items, &|id| unfolded.contains(id), line_h);
    // Scrolled up, what you read stays put as the column grows (final review #4).
    state.scroll = keep_view(state.scroll, state.total, total);
    state.max_scroll = (total - view_height).max(0.0);
    state.order = items
        .iter()
        .zip(&placed)
        .filter_map(|(item, at)| match item {
            Item::Card(c) => Some((c.id.clone(), at.top, at.height)),
            _ => None,
        })
        .collect();
    state.total = total;
    state.view = view_height;
    state.scroll = state.scroll.clamp(0.0, state.max_scroll);
    let base = view_top + view_height - total + state.scroll;
    let clip = (view_top, view_top + view_height);
    let read = |top: Line, rows_y: f32, count: usize| -> Rows {
        let r = visible_rows(rows_y, count, line_h, clip);
        let lines = if r.is_empty() {
            Vec::new()
        } else {
            lines_snapshot(
                term,
                &theme.term_colors(),
                top + r.start as i32,
                top + (r.end as i32 - 1),
            )
        };
        Rows {
            y: rows_y + r.start as f32 * line_h,
            top: top + r.start as i32,
            lines,
        }
    };
    let mut draws = Vec::new();
    for (item, at) in items.iter().zip(&placed) {
        let y = base + at.top;
        if y >= clip.1 || y + at.height <= clip.0 {
            continue;
        }
        let count = |top: Line, bottom: Line| (bottom.0 - top.0 + 1).max(0) as usize;
        match item {
            Item::Earlier { top, bottom } | Item::Loose { top, bottom } => {
                draws.push(Draw::Plain(read(*top, y, count(*top, *bottom))));
            }
            Item::Card(card) => {
                let open = unfolded.contains(&card.id);
                // Inside the card's surface (rework): its padding, the header, the command.
                let cmd_y = y + SURF_PAD_TOP + HEADER_H;
                let (cmd, cmd_lines) = match &card.cmd {
                    Some(c) => (Ok(c.clone()), c.lines().count().max(1)),
                    None => {
                        let (a, b) = card.cmd_rows;
                        (Err(read(a, cmd_y, count(a, b))), count(a, b).max(1))
                    }
                };
                let panel = card.output.map(|output| {
                    let lines = count(output.0, output.1);
                    let s = shown(output, open);
                    let fold = (lines > FOLD_OVER).then(|| fold_of(s.hidden));
                    // The output under the command, in the same surface (no panel of its own).
                    let panel_y = cmd_y + cmd_lines as f32 * line_h + OUT_GAP;
                    let rows_y = panel_y + if fold.is_some() { line_h } else { 0.0 };
                    let shown_rows = count(s.top, s.bottom);
                    Panel {
                        y: panel_y,
                        fold,
                        rows: read(s.top, rows_y, shown_rows),
                    }
                });
                draws.push(Draw::Card(CardDraw {
                    id: card.id.clone(),
                    y,
                    height: at.height,
                    outcome: card.outcome,
                    header: card.header.clone(),
                    cmd,
                    panel,
                    failed: card.failed,
                }));
            }
            Item::Live {
                top,
                bottom,
                typing,
            } => {
                // In the composer's inner box: under the outer edge, the context row and the
                // inner box's edge and padding.
                let rows_y = y + EDGE + CTX_ROW + INNER_PAD_Y;
                let rows = read(*top, rows_y, count(*top, *bottom));
                let first = *top + ((rows.y - rows_y) / line_h).round() as i32;
                let point = term.grid().cursor.point;
                let row = point.line.0 - first.0;
                let cursor = cursor_shape
                    .filter(|_| row >= 0 && (row as usize) < rows.lines.len())
                    .map(|(shape, blinking)| CursorView {
                        row: row as usize,
                        col: point.column.0,
                        shape,
                        blinking,
                    });
                let on_first = (point.line == *top).then_some(point.column.0);
                let first = rows.lines.first();
                let mut cut = typing
                    .filter(|_| rows.top == *top)
                    .and_then(|col| first.map(|l| crop(l, Some(col), on_first)));
                // The right side seen for this prompt stays cut while zsh keeps it with one
                // blank before it (your report: `cd ../../hube_` then the right prompt).
                let here = i64::from(top.0) + grid.history_size() as i64;
                if let (Some(c), Some(line)) = (cut.as_mut(), first) {
                    match c.cut {
                        Some(_) => {
                            state.right_side = seen_right_side(line, c.cut).map(|s| (here, s));
                        }
                        None => {
                            c.cut = state
                                .right_side
                                .as_ref()
                                .filter(|(at, _)| *at == here)
                                .and_then(|(_, seen)| remembered_cut(line, on_first, seen));
                        }
                    }
                }
                draws.push(Draw::Live(LiveDraw {
                    y,
                    height: at.height,
                    rows,
                    cursor,
                    crop: cut,
                }));
            }
        }
    }
    state.items = items;
    CardFrame { draws }
}

#[cfg(test)]
#[path = "frame_tests.rs"]
mod tests;
