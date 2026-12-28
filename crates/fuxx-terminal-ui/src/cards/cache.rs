//! The column read from the terminal, and the segments kept so that a frame doesn't walk the
//! scrollback. Must not: place or paint anything.

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::Term;

use fuxx_term::blocks::{Block, Segment, segments, tag_id_at};

use super::{Item, column, extent};

/// What decides that the segments must be read again: a mark arrived, the screen was cleared,
/// the size or the screen changed. Plain scrolling doesn't (rows are kept from the scrollback's
/// top); the scrollback cap rotating does, found by the newest card's tag moving.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CacheKey {
    pub(crate) marks: u64,
    pub(crate) clears: u64,
    pub(crate) cols: usize,
    pub(crate) rows: usize,
    pub(crate) alt: bool,
}

/// The segments last read (note 88's constraint: no scrollback walk per frame).
#[derive(Default)]
pub(crate) struct SegmentCache {
    key: Option<CacheKey>,
    /// Rows counted from the scrollback's top (`line + history`), stable while it scrolls.
    from_top: Vec<Segment>,
    /// The newest command's id and its tag's row from the top: if the tag isn't there any
    /// more, the scrollback rotated.
    check: Option<(String, i64)>,
    /// Moves on every rebuild or shift (the column built from these segments is kept by it).
    pub(crate) generation: u64,
}

fn shift(segment: &Segment, by: i32) -> Segment {
    match segment {
        Segment::Prompt {
            id,
            row,
            top,
            bottom,
            input,
        } => Segment::Prompt {
            id: id.clone(),
            row: *row + by,
            top: *top + by,
            bottom: *bottom + by,
            input: input.map(|(line, col)| (line + by, col)),
        },
        Segment::Command(b) => Segment::Command(Block {
            prompt_top: b.prompt_top + by,
            cmd_row: b.cmd_row + by,
            cmd_end: b.cmd_end + by,
            output: b.output.map(|(s, e)| (s + by, e + by)),
            ..b.clone()
        }),
    }
}

impl SegmentCache {
    /// The grid's segments (rows as the grid numbers them now), read again only when `key`
    /// changed or the scrollback rotated; and whether it read them.
    pub(crate) fn segments<L>(&mut self, term: &Term<L>, key: CacheKey) -> (Vec<Segment>, bool) {
        let rebuilt = self.refresh(term, key);
        let history = term.grid().history_size() as i64;
        let now = self
            .from_top
            .iter()
            .map(|s| shift(s, -(history as i32)))
            .collect();
        (now, rebuilt)
    }

    /// Bring the cache up to date; true when it read the whole scrollback again. At the
    /// scrollback cap every row moves up as lines rotate out: the newest card's tag is looked
    /// for above its old row, and the cache shifts by as much (final review #7) instead.
    pub(crate) fn refresh<L>(&mut self, term: &Term<L>, key: CacheKey) -> bool {
        let history = term.grid().history_size() as i64;
        let at = |from_top: i64| Line((from_top - history) as i32);
        if self.key == Some(key) {
            let Some((id, from_top)) = self.check.clone() else {
                return false;
            };
            if tag_id_at(term, at(from_top)).as_deref() == Some(id.as_str()) {
                return false;
            }
            let rows = history + term.screen_lines() as i64;
            if let Some(k) = (1..=rows)
                .find(|&k| tag_id_at(term, at(from_top - k)).as_deref() == Some(id.as_str()))
            {
                // Every row moved up by `k`: shift, and drop the segments whose top rotated out
                // (their tags went with it; what's left of them reads as earlier rows, as a
                // full read would have it).
                let by = -(k as i32);
                self.from_top = self
                    .from_top
                    .iter()
                    .map(|s| shift(s, by))
                    .filter(|s| extent(s).0.0 >= 0)
                    .collect();
                self.check = Some((id, from_top - k));
                self.generation += 1;
                return false;
            }
        }
        let rebuilt = true;
        if rebuilt {
            let segments = segments(term);
            self.check = segments.iter().rev().find_map(|s| match s {
                Segment::Command(b) => Some((b.id.clone(), i64::from(b.cmd_row.0) + history)),
                Segment::Prompt { .. } => None,
            });
            self.from_top = segments.iter().map(|s| shift(s, history as i32)).collect();
            self.key = Some(key);
            self.generation += 1;
        }
        rebuilt
    }
}

/// The screen's last row with text on it (row 0 when it's blank).
pub(super) fn last_text_row<L>(term: &Term<L>) -> Line {
    let grid = term.grid();
    (0..term.screen_lines() as i32)
        .rev()
        .map(Line)
        .find(|&row| {
            (0..term.columns()).any(|c| {
                let ch = grid[row][Column(c)].c;
                ch != ' ' && ch != '\0'
            })
        })
        .unwrap_or(Line(0))
}

/// The column for `term` now (the segments from `cache`, the cursor and the last row with text
/// on the screen).
pub(crate) fn items_for<L>(
    term: &Term<L>,
    cache: &mut SegmentCache,
    key: CacheKey,
    utc_offset: i64,
) -> Vec<Item> {
    let (segments, _) = cache.segments(term, key);
    let grid = term.grid();
    let cursor = grid.cursor.point.line;
    let last_text = last_text_row(term);
    column(
        &segments,
        grid.topmost_line(),
        cursor,
        last_text,
        utc_offset,
    )
}

#[cfg(test)]
#[path = "cache_tests.rs"]
mod tests;
