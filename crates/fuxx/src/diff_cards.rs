//! Diff mode's cards (M11ah): the changed rows grouped with `CONTEXT` unchanged lines around
//! them, two runs whose context would touch sharing a card; the unchanged stretches between
//! (and before the first, after the last) folded from `FOLD_MIN` lines; each card's title.
//! Worked out off the UI thread with the diff. Pure: no GPUI.

use std::collections::HashMap;
use std::ops::Range;
use std::time::{Duration, Instant};

use similar::{ChangeTag, InlineChangeMode, InlineChangeOptions, TextDiff};

use crate::code_outline::{Outline, part_words};
use crate::diff_view::{DiffRow, RowKind};
use crate::file_tab::{LONG_LINE, thousands};

/// The unchanged lines a card keeps above and below its changes (git's usual context).
pub const CONTEXT: usize = 3;
/// An unchanged stretch folds from this many lines (a shorter one is just shown).
pub const FOLD_MIN: usize = 8;

const TOP_LEVEL: &str = "Top level";
const NEW_FILE: &str = "New file";
const DELETED_FILE: &str = "Deleted file";

/// Which changes a card holds: its lane mark's colour (green, red, blue).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardKind {
    Added,
    Removed,
    Both,
}

/// A diff that is the whole file: every row added, or every row removed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whole {
    New,
    Deleted,
}

/// A card: its rows (the changes with their context), the changed rows' span (first to last
/// change), how many rows it adds and removes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub rows: Range<usize>,
    pub changed: Range<usize>,
    pub added: usize,
    pub removed: usize,
    pub kind: CardKind,
}

/// A run of `FOLD_MIN` or more unchanged rows outside the cards, folded to one row, and the
/// new-file line it starts on (1-based; a shown one is kept over a reload by it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stretch {
    pub rows: Range<usize>,
    pub new_start: Option<usize>,
}

/// A diff's rows grouped: its cards and its foldable stretches, in order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Grouped {
    pub cards: Vec<Card>,
    pub stretches: Vec<Stretch>,
    pub whole: Option<Whole>,
}

fn is_change(row: &DiffRow) -> bool {
    matches!(row.kind, RowKind::Added | RowKind::Removed)
}

/// `rows` grouped into cards (each run of changed rows with `CONTEXT` unchanged rows around it,
/// runs whose context would touch in one card) and the stretches of `FOLD_MIN` or more rows
/// left between them. A whole new or deleted file is one card with nothing folded.
pub fn group(rows: &[DiffRow]) -> Grouped {
    let whole = if rows.is_empty() {
        None
    } else if rows.iter().all(|r| r.kind == RowKind::Added) {
        Some(Whole::New)
    } else if rows.iter().all(|r| r.kind == RowKind::Removed) {
        Some(Whole::Deleted)
    } else {
        None
    };
    let mut cards: Vec<Card> = Vec::new();
    let mut i = 0;
    while i < rows.len() {
        if !is_change(&rows[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < rows.len() && is_change(&rows[i]) {
            i += 1;
        }
        let context = start.saturating_sub(CONTEXT)..(i + CONTEXT).min(rows.len());
        match cards.last_mut() {
            Some(card) if context.start <= card.rows.end => {
                card.rows.end = context.end;
                card.changed.end = i;
            }
            _ => cards.push(Card {
                rows: context,
                changed: start..i,
                added: 0,
                removed: 0,
                kind: CardKind::Both,
            }),
        }
    }
    for card in &mut cards {
        let changed = &rows[card.changed.clone()];
        card.added = changed.iter().filter(|r| r.kind == RowKind::Added).count();
        card.removed = changed
            .iter()
            .filter(|r| r.kind == RowKind::Removed)
            .count();
        card.kind = match (card.added, card.removed) {
            (_, 0) => CardKind::Added,
            (0, _) => CardKind::Removed,
            _ => CardKind::Both,
        };
    }
    // The rows outside the cards, folded where long enough.
    let mut stretches = Vec::new();
    let mut from = 0;
    let ends = cards
        .iter()
        .map(|c| c.rows.clone())
        .chain(std::iter::once(rows.len()..rows.len()));
    for card in ends {
        let gap = from..card.start;
        if gap.len() >= FOLD_MIN {
            stretches.push(Stretch {
                new_start: rows[gap.clone()].iter().find_map(|r| r.new),
                rows: gap,
            });
        }
        from = card.end;
    }
    Grouped {
        cards,
        stretches,
        whole,
    }
}

/// A card's title row: the block its first change is in, its counts, and (not for a whole
/// file) the new file's lines it shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardTitle {
    pub name: String,
    pub added: usize,
    pub removed: usize,
    pub lines: Option<(usize, usize)>,
}

impl CardTitle {
    /// What goes between the name and the counts: " · " for a whole file ("New file · +120"),
    /// else a wider space.
    pub fn separator(&self) -> &'static str {
        if self.lines.is_none() {
            " \u{b7} "
        } else {
            "  "
        }
    }

    /// The added count (`+12`; none when nothing is added).
    pub fn added_words(&self) -> Option<String> {
        (self.added > 0).then(|| format!("+{}", thousands(self.added)))
    }

    /// The removed count (`−3`; none when nothing is removed).
    pub fn removed_words(&self) -> Option<String> {
        (self.removed > 0).then(|| format!("\u{2212}{}", thousands(self.removed)))
    }

    /// The counts together: `+12 −3`.
    #[cfg(test)]
    pub fn counts_words(&self) -> String {
        [self.added_words(), self.removed_words()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// `lines 40–58` (none for a whole file).
    pub fn lines_words(&self) -> Option<String> {
        self.lines
            .map(|(a, b)| format!("lines {}\u{2013}{}", thousands(a), thousands(b)))
    }
}

/// The name of the block holding `line` (0-based) of a side: its opener's words, "Top level"
/// outside any block (or with no outline).
fn block_name(side: Option<(&Outline, &[&str])>, line: usize, markdown: bool) -> String {
    side.and_then(|(outline, lines)| {
        let block = outline.titled(line)?;
        let start = outline.blocks[block].start;
        Some(part_words(lines.get(start)?, markdown))
    })
    .unwrap_or_else(|| TOP_LEVEL.to_string())
}

/// The innermost named block of the card's first change (new side; an only-removing card: old side),
/// "Top level" outside any; a whole new or deleted file: "New file" / "Deleted file".
pub fn title(
    card: &Card,
    rows: &[DiffRow],
    whole: Option<Whole>,
    new: Option<(&Outline, &[&str])>,
    old: Option<(&Outline, &[&str])>,
    markdown: bool,
) -> CardTitle {
    let (added, removed) = (card.added, card.removed);
    let name = match whole {
        Some(Whole::New) => {
            return CardTitle {
                name: NEW_FILE.to_string(),
                added,
                removed,
                lines: None,
            };
        }
        Some(Whole::Deleted) => {
            return CardTitle {
                name: DELETED_FILE.to_string(),
                added,
                removed,
                lines: None,
            };
        }
        None => {
            let changed = &rows[card.changed.clone()];
            match changed
                .iter()
                .find_map(|r| r.new.filter(|_| r.kind == RowKind::Added))
            {
                Some(n) => block_name(new, n - 1, markdown),
                None => match changed.iter().find_map(|r| r.old) {
                    Some(n) => block_name(old, n - 1, markdown),
                    None => TOP_LEVEL.to_string(),
                },
            }
        }
    };
    let shown = &rows[card.rows.clone()];
    let first = shown.iter().find_map(|r| r.new);
    let last = shown.iter().rev().find_map(|r| r.new);
    CardTitle {
        name,
        added,
        removed,
        lines: first.zip(last),
    }
}

/// A folded stretch's row: `⋯ 36 unchanged lines — click to show`.
pub fn unchanged_words(n: usize) -> String {
    format!(
        "\u{22ef} {} unchanged line{} \u{2014} click to show",
        thousands(n),
        if n == 1 { "" } else { "s" }
    )
}

/// Word marks give up after this long (the whole diff's, not each pair's).
pub const WORD_LIMIT: Duration = Duration::from_millis(50);

/// A card's rows side by side: a Same row with itself; each run of Removed rows then Added rows zipped in
/// order, the shorter side padded with None.
pub fn pair(rows: &[DiffRow], range: Range<usize>) -> Vec<(Option<usize>, Option<usize>)> {
    let mut out = Vec::new();
    let mut i = range.start;
    while i < range.end {
        if !is_change(&rows[i]) {
            out.push((Some(i), Some(i)));
            i += 1;
            continue;
        }
        let (mut removed, mut added) = (Vec::new(), Vec::new());
        while i < range.end && is_change(&rows[i]) {
            if rows[i].kind == RowKind::Removed {
                removed.push(i);
            } else {
                added.push(i);
            }
            i += 1;
        }
        for k in 0..removed.len().max(added.len()) {
            out.push((removed.get(k).copied(), added.get(k).copied()));
        }
    }
    out
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The emphasised byte ranges of one side of a diff: `parts` are the inline change's (emphasised,
/// text) pieces in order, each range grown to the whole word it touches (the diff is by characters,
/// so `old` -> `fresh` is not cut mid-word), touching ranges merged.
fn grown_ranges<'a>(line: &str, parts: impl Iterator<Item = (bool, &'a str)>) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = Vec::new();
    let mut at = 0;
    for (emphasised, text) in parts {
        let end = at + text.len();
        if emphasised && !text.is_empty() {
            let (mut from, mut to) = (at, end);
            if text.chars().next().is_some_and(is_word_char) {
                from = line[..from]
                    .char_indices()
                    .rev()
                    .take_while(|(_, c)| is_word_char(*c))
                    .last()
                    .map_or(from, |(i, _)| i);
            }
            if text.chars().next_back().is_some_and(is_word_char) {
                to += line[to..]
                    .char_indices()
                    .take_while(|(_, c)| is_word_char(*c))
                    .last()
                    .map_or(0, |(i, c)| i + c.len_utf8());
            }
            match out.last_mut() {
                Some(last) if from <= last.end => last.end = last.end.max(to),
                _ => out.push(from..to),
            }
        }
        at = end;
    }
    out
}

/// The changed words of each paired Removed / Added row (doc row -> byte ranges in its line), each
/// pair diffed alone by characters (`min_ratio(0.5)`: a pair sharing less than half is left
/// unmarked) and the changes grown to whole words; a pair with a line over `LONG_LINE` cells
/// skipped. None: gave up (`limit` over, whole diff's).
pub fn word_marks(
    rows: &[DiffRow],
    lines: &[&str],
    widths: &[usize],
    cards: &[Card],
    limit: Duration,
) -> Option<HashMap<usize, Vec<Range<usize>>>> {
    let deadline = Instant::now() + limit;
    let mut options = InlineChangeOptions::new();
    options.mode(InlineChangeMode::Chars).min_ratio(0.5);
    let mut marks = HashMap::new();
    for card in cards {
        for (r, a) in pair(rows, card.rows.clone()) {
            let (Some(r), Some(a)) = (r, a) else {
                continue;
            };
            if rows[r].kind != RowKind::Removed || rows[a].kind != RowKind::Added {
                continue;
            }
            if Instant::now() >= deadline {
                return None;
            }
            let (old, new) = (lines[r], lines[a]);
            if widths[r] > LONG_LINE || widths[a] > LONG_LINE {
                continue;
            }
            let diff = TextDiff::configure()
                .newline_terminated(false)
                .diff_lines(old, new);
            let (mut old_parts, mut new_parts) = (Vec::new(), Vec::new());
            for op in diff.ops() {
                for change in
                    diff.iter_inline_changes_with_options_deadline(op, options, Some(deadline))
                {
                    let side = match change.tag() {
                        ChangeTag::Delete => &mut old_parts,
                        ChangeTag::Insert => &mut new_parts,
                        ChangeTag::Equal => continue,
                    };
                    side.extend(change.values().iter().copied());
                }
            }
            for (row, line, parts) in [(r, old, old_parts), (a, new, new_parts)] {
                let ranges = grown_ranges(line, parts.into_iter());
                if !ranges.is_empty() {
                    marks.insert(row, ranges);
                }
            }
        }
    }
    (Instant::now() < deadline).then_some(marks)
}

#[cfg(test)]
#[path = "diff_cards_tests.rs"]
mod tests;
