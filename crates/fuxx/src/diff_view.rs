//! A file's whole diff against the last commit as rows (M11h): the unified diff parsed into
//! numbered rows (with a gap row between hunks), the two sides rebuilt for highlighting, and the
//! dimmed colour of unchanged rows. Pure: git runs in `git_status::file_diff`; the file tab draws.

use alacritty_terminal::vte::ansi::Rgb;

use crate::git_status::{FileDiff, LineChange};
use crate::highlight::Span;
use crate::theme::mix;
use crate::ui_tokens::{MARK_MIN, TEXT_MIN, contrast, ensure_contrast};

/// What a row is: unchanged, added, removed, or the gap between two hunks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    Same,
    Added,
    Removed,
    Gap,
}

/// One row of the diff; the numbers are 1-based line numbers on each side (a Gap has neither).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiffRow {
    pub kind: RowKind,
    pub old: Option<usize>,
    pub new: Option<usize>,
}

/// A parsed diff: `text` is one line per row (`\n`-joined, no `+`/`-` prefix, a Gap's line empty).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Parsed {
    pub text: String,
    pub rows: Vec<DiffRow>,
}

/// What to show for a file's diff.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Rows(Parsed),
    /// Nothing changed (or nothing to show).
    Same,
    Binary,
}

/// Fraction of the way unchanged rows' colours move toward the background.
pub const DIM_MIX: f32 = 0.35;
pub const NO_CHANGES: &str = "No changes since the last commit.";
pub const BINARY: &str = "This file is binary: no diff to show.";
pub const NO_REPO: &str = "Not a git repository.";

/// The context lines to ask git for: every line of the file, plus one (a missing file: 1), so
/// the diff is the whole file.
pub fn context_for(disk_lines: usize) -> usize {
    disk_lines.saturating_add(1)
}

/// `-a[,b]`'s or `+c[,d]`'s start number.
fn hunk_start(part: &str) -> Option<usize> {
    let part = part.get(1..)?;
    part.split(',').next()?.parse().ok()
}

/// A unified diff as rows. Everything before the first `@@` (the `diff --git`, `index`, `---`
/// and `+++` lines) is skipped; after it every line is a row by its first character (` `, `-`,
/// `+`; a `\ No newline` marker is skipped), so a `--- x` line inside a hunk is a removed `-- x`.
/// A Gap row separates two hunks. A line's trailing CR is dropped.
pub fn parse_diff(unified: &str) -> Parsed {
    let mut lines: Vec<&str> = Vec::new();
    let mut rows: Vec<DiffRow> = Vec::new();
    let (mut old, mut new) = (1, 1);
    let mut started = false;
    for line in unified.lines() {
        if line.starts_with("@@ ") {
            let mut parts = line.split(' ').skip(1);
            let (Some(a), Some(c)) = (
                parts.next().and_then(hunk_start),
                parts.next().and_then(hunk_start),
            ) else {
                continue;
            };
            if started {
                lines.push("");
                rows.push(DiffRow {
                    kind: RowKind::Gap,
                    old: None,
                    new: None,
                });
            }
            started = true;
            (old, new) = (a, c);
            continue;
        }
        if !started {
            continue;
        }
        // `diff.suppressBlankEmpty` prints a blank context line as an empty line.
        let first = line.chars().next().unwrap_or(' ');
        let text = &line[first.len_utf8().min(line.len())..];
        let text = text.strip_suffix('\r').unwrap_or(text);
        let row = match first {
            ' ' => DiffRow {
                kind: RowKind::Same,
                old: Some(old),
                new: Some(new),
            },
            '-' => DiffRow {
                kind: RowKind::Removed,
                old: Some(old),
                new: None,
            },
            '+' => DiffRow {
                kind: RowKind::Added,
                old: None,
                new: Some(new),
            },
            _ => continue,
        };
        if row.old.is_some() {
            old += 1;
        }
        if row.new.is_some() {
            new += 1;
        }
        lines.push(text);
        rows.push(row);
    }
    Parsed {
        text: lines.join("\n"),
        rows,
    }
}

/// Every line of `text` as an Added row, numbered from 1 (a new file).
pub fn all_added(text: &str) -> Parsed {
    let lines: Vec<&str> = text.lines().collect();
    Parsed {
        text: lines.join("\n"),
        rows: (1..=lines.len())
            .map(|n| DiffRow {
                kind: RowKind::Added,
                old: None,
                new: Some(n),
            })
            .collect(),
    }
}

/// What git's answer shows: `Unified` with no rows is `Same`; `AllAdded` shows `disk_text`
/// (none, or empty: nothing to show, `Same`).
pub fn diff_outcome(diff: FileDiff, disk_text: Option<&str>) -> Outcome {
    let rows = |p: Parsed| {
        if p.rows.is_empty() {
            Outcome::Same
        } else {
            Outcome::Rows(p)
        }
    };
    match diff {
        FileDiff::Unified(u) => rows(parse_diff(&u)),
        FileDiff::AllAdded => disk_text.map_or(Outcome::Same, |t| rows(all_added(t))),
        FileDiff::Binary => Outcome::Binary,
    }
}

/// The old text (Same and Removed rows) and the new text (Same and Added), each line ending in
/// `\n`, for highlighting each side as a file.
pub fn sides(p: &Parsed) -> (String, String) {
    let (mut old, mut new) = (String::new(), String::new());
    for (line, row) in p.text.split('\n').zip(&p.rows) {
        let (on_old, on_new) = match row.kind {
            RowKind::Same => (true, true),
            RowKind::Removed => (true, false),
            RowKind::Added => (false, true),
            RowKind::Gap => (false, false),
        };
        if on_old {
            old.push_str(line);
            old.push('\n');
        }
        if on_new {
            new.push_str(line);
            new.push('\n');
        }
    }
    (old, new)
}

/// Each row's colour spans: a Removed row's from `old`, a Same or Added row's from `new` (by
/// line number); a Gap's, or a line out of range, none.
pub fn diff_spans(rows: &[DiffRow], old: &[Vec<Span>], new: &[Vec<Span>]) -> Vec<Vec<Span>> {
    rows.iter()
        .map(|row| {
            let (side, n) = match row.kind {
                RowKind::Removed => (old, row.old),
                RowKind::Same | RowKind::Added => (new, row.new),
                RowKind::Gap => return Vec::new(),
            };
            n.and_then(|n| side.get(n.checked_sub(1)?))
                .cloned()
                .unwrap_or_default()
        })
        .collect()
}

/// The first Added or Removed row.
pub fn first_change(rows: &[DiffRow]) -> Option<usize> {
    rows.iter()
        .position(|r| matches!(r.kind, RowKind::Added | RowKind::Removed))
}

/// The row to scroll to for a change bar's line: an Added or Changed line n is the row with
/// new number n, moved back over the Removed rows right before it; a deletion after line c is
/// the row after the row with new number c (c = 0: row 0). None when the line isn't there.
pub fn reveal_row(rows: &[DiffRow], change: (usize, LineChange)) -> Option<usize> {
    let (n, kind) = change;
    match kind {
        LineChange::Added | LineChange::Changed => {
            let mut at = rows.iter().position(|r| r.new == Some(n))?;
            while at > 0 && rows[at - 1].kind == RowKind::Removed {
                at -= 1;
            }
            Some(at)
        }
        LineChange::DeletedAfter if n == 0 => (!rows.is_empty()).then_some(0),
        LineChange::DeletedAfter => {
            let at = rows.iter().position(|r| r.new == Some(n))? + 1;
            (at < rows.len()).then_some(at)
        }
    }
}

/// An unchanged row's colour: `c` mixed `DIM_MIX` toward `background`, held at
/// `min(contrast(c, background), TEXT_MIN)`, never below `MARK_MIN`: dimmer, still readable.
pub fn dim(c: Rgb, background: Rgb) -> Rgb {
    let floor = contrast(c, background).clamp(MARK_MIN, TEXT_MIN);
    ensure_contrast(mix(c, background, DIM_MIX), background, floor)
}

#[cfg(test)]
#[path = "diff_view_tests.rs"]
mod tests;
