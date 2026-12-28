//! What a tab in card view keeps between frames, and where the pointer is in it. Must not: read the
//! terminal or paint.

use alacritty_terminal::index::{Column, Line, Point, Side};

use fuxx_term::blocks::Outcome;
use fuxx_term::command_name::ran_label;

use super::{Item, SegmentCache};

/// What a tab in card view keeps between frames.
#[derive(Default)]
pub(crate) struct CardsState {
    pub(crate) cache: SegmentCache,
    /// The cards unfolded (by id), while the tab is open.
    pub(crate) unfolded: std::collections::HashSet<String>,
    /// How far the column is scrolled up from its bottom, points (0: stuck to the bottom).
    pub(crate) scroll: f32,
    /// The most it can scroll (the column's height less the view's), from the last frame.
    pub(crate) max_scroll: f32,
    /// From the last frame: the rows painted (to point into, M11ab Task 6), each card's hit
    /// areas, every card's place in the column, the column's and the view's heights.
    pub(crate) regions: Vec<Region>,
    pub(crate) hits: Vec<CardHit>,
    pub(crate) order: Vec<(String, f32, f32)>,
    pub(crate) total: f32,
    pub(crate) view: f32,
    /// The pane's top-left corner last frame (window points): the overlays are placed from it.
    pub(crate) origin: (f32, f32),
    /// The column last built and what it was built from (cache generation, history size,
    /// cursor row, last text row, UTC offset): rebuilt only when one moves (final review #7).
    pub(crate) items: Vec<Item>,
    pub(crate) items_key: Option<(u64, usize, i32, i32, i64)>,
    /// The column's view last frame (window points, `x, y, w, h`): hit areas are cut to it.
    pub(crate) view_rect: (f32, f32, f32, f32),
    /// The composer's top-left and width last frame (window points): its context row is
    /// placed there (rework).
    pub(crate) composer: Option<(f32, f32, f32)>,
    /// The live prompt's right-hand part as last cut: the prompt's row (from the scrollback's
    /// top), its first column and its text (`remembered_cut`).
    pub(crate) right_side: Option<(i64, (usize, String))>,
    /// The composer's pills as laid out last frame, their row's width (the tab is painted round
    /// them; 0: no pills, no tab).
    pub(crate) pills_w: f32,
    /// The composer's first row as painted last frame, as text (the scenes check what shows).
    #[cfg(feature = "ui-shots")]
    pub(crate) typed_row: String,
    /// The placeholder as drawn and its left edge (none: not drawn).
    #[cfg(feature = "ui-shots")]
    pub(crate) hint: Option<(String, f32)>,
    /// The composer's pill row's top left as laid out this frame (window points).
    #[cfg(feature = "ui-shots")]
    pub(crate) pills_at: Option<(f32, f32)>,
}

/// Rows painted this frame that the pointer can select in (window points): the first row is
/// grid line `top`, its first cell at (`x`, `y`), the rows span `y..bottom`. `key` names it
/// across frames (`live`, a card's id, `rows:<top>`); a live region takes mouse reports.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Region {
    pub(crate) key: String,
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) bottom: f32,
    pub(crate) top: Line,
    pub(crate) live: bool,
}

/// A card's hit areas this frame (window points, `x, y, width, height`): the whole card, its
/// command line (the drag handle), its fold row; and what its drag carries.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CardHit {
    pub(crate) id: String,
    pub(crate) card: (f32, f32, f32, f32),
    pub(crate) cmd: (f32, f32, f32, f32),
    pub(crate) fold: Option<(f32, f32, f32, f32)>,
    pub(crate) command: Option<String>,
    pub(crate) outcome: Outcome,
}

impl CardsState {
    /// Typing goes to the live box, so the column goes back to its bottom (note 88 §1).
    pub(crate) fn typed(&mut self) {
        self.scroll = 0.0;
    }
}

/// The grid point under `pos` in a region of rows whose first row is grid line `top`, with its
/// first cell at `origin` (window points; cells `cell` = width, height): the column clamped to
/// the grid's `cols`, the side of the cell it's on (M11ab: selecting and links in a card).
pub(crate) fn card_point(
    pos: (f32, f32),
    origin: (f32, f32),
    top: Line,
    (cell_w, line_h): (f32, f32),
    cols: usize,
) -> (Point, Side) {
    let x = (pos.0 - origin.0) / cell_w;
    let last = cols.max(1) - 1;
    let col = x.floor().clamp(0.0, last as f32) as usize;
    let side = if x < 0.0 {
        Side::Left
    } else if x >= cols as f32 || x - x.floor() >= 0.5 {
        Side::Right
    } else {
        Side::Left
    };
    let row = ((pos.1 - origin.1) / line_h).floor() as i32;
    (Point::new(top + row, Column(col)), side)
}

/// The running chip's words: `● npm test · 1m 15s` (whole seconds, M11q's `ran_label`).
pub(crate) fn running_words(short: &str, elapsed: std::time::Duration) -> String {
    format!("\u{25cf} {short} \u{b7} {}", ran_label(elapsed))
}

/// A card's hit areas cut to the column's view `(x, y, w, h)` (final review #5): none when the
/// card is out of view; an area out of view shrinks to nothing (height 0).
pub(crate) fn clip_hit(hit: &CardHit, view: (f32, f32, f32, f32)) -> Option<CardHit> {
    let (top, bottom) = (view.1, view.1 + view.3);
    let cut = |(x, y, w, h): (f32, f32, f32, f32)| {
        let (a, b) = (y.max(top), (y + h).min(bottom));
        (x, a, w, (b - a).max(0.0))
    };
    let card = cut(hit.card);
    if card.3 <= 0.0 {
        return None;
    }
    Some(CardHit {
        card,
        cmd: cut(hit.cmd),
        fold: hit.fold.map(cut).filter(|f| f.3 > 0.0),
        ..hit.clone()
    })
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
