//! A render-ready copy of the terminal screen, plus the batching that turns a line of cells
//! into a few background rectangles and text runs.
//!
//! Everything here is plain data (no GPUI), so the tricky parts of rendering are unit-tested.
//! The GPUI view only paints what these functions return.

use alacritty_terminal::event::{EventListener, VoidListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::selection::SelectionRange;
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::color::Colors;
use alacritty_terminal::term::{Term, TermMode};
use alacritty_terminal::vte::ansi::{CursorShape, Processor, Rgb, StdSyncHandler};

use crate::blocks::Outcome;
use crate::colors;
use crate::term_colors::TermColors;
use crate::term_dims::TermDims;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellView {
    pub ch: char,
    pub fg: Rgb,
    pub bg: Rgb,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    /// Right half of a wide (CJK/emoji) glyph: draws nothing itself.
    pub spacer: bool,
    /// A wide glyph's left half (its right half is the next cell, a spacer).
    pub wide: bool,
}

impl CellView {
    pub fn blank(theme: &TermColors) -> CellView {
        CellView {
            ch: ' ',
            fg: theme.foreground,
            bg: theme.background,
            bold: false,
            italic: false,
            underline: false,
            spacer: false,
            wide: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CursorView {
    pub row: usize,
    pub col: usize,
    pub shape: CursorShape,
    /// The style's blinking flag (the breathing glow follows it, M11f).
    pub blinking: bool,
}

#[derive(Clone, Debug)]
pub struct GridSnapshot {
    pub cols: usize,
    pub rows: usize,
    /// `lines[row][col]`, viewport coordinates (row 0 = top of the visible screen).
    pub lines: Vec<Vec<CellView>>,
    /// `None` when the program hid the cursor.
    pub cursor: Option<CursorView>,
    /// The screen as the cursor's glide tells screens apart (M11f): the alternate screen or
    /// not, and how far the view is scrolled back.
    pub alt_screen: bool,
    pub display_offset: usize,
    /// How many times the screen was cleared (`TerminalCore::snapshot` fills it in; 0 here).
    pub clears: u64,
    /// The command blocks shown (M11l), oldest first; `TerminalCore::snapshot_with_blocks`
    /// fills them in (empty here, and on the alternate screen).
    pub blocks: Vec<BlockView>,
}

/// One command block as the view draws it. Rows are viewport rows (row 0 = top of the visible
/// screen), inclusive, and may lie above row 0 or below the last row.
#[derive(Clone, Debug, PartialEq)]
pub struct BlockView {
    pub id: String,
    pub outcome: Outcome,
    /// The prompt's rows and the command's, top to bottom.
    pub prompt: (i32, i32),
    /// The command's first row (the tag's), where the chip opens.
    pub cmd_row: i32,
    /// The command line the shell reported, if any: what the chip shows.
    pub cmd: Option<String>,
    /// The output's rows; none when there is no output.
    pub output: Option<(i32, i32)>,
    /// The block the user picked (drawn whole, found anywhere in scrollback).
    pub chosen: bool,
}

/// The last `n` non-blank lines of the *live* screen (top to bottom), trailing spaces trimmed.
/// Used by the status heuristics to look for a question near the bottom of the screen. Reads
/// `grid()[Line(r)]` directly, which is always the live screen whatever the display offset, so
/// scrolling back through history doesn't change the agent's status.
pub fn screen_tail_text<L: EventListener>(term: &Term<L>, n: usize) -> String {
    let mut tail: Vec<String> = (0..term.screen_lines())
        .rev()
        .map(|r| {
            (0..term.columns())
                .map(|c| term.grid()[Line(r as i32)][Column(c)].c)
                .collect::<String>()
                .trim_end()
                .to_string()
        })
        .filter(|text| !text.is_empty())
        .take(n)
        .collect();
    tail.reverse();
    tail.join("\n")
}

/// How much of a terminal's text to read out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextScope {
    /// The live screen.
    Screen,
    /// The last n non-blank lines of history + screen.
    Last(usize),
    /// History, then the screen.
    All,
}

/// Plain text of the terminal, one line per logical line: wrapped rows are joined, wide-char
/// spacers skipped, trailing spaces trimmed, and blank lines at either end dropped. `Last(n)`
/// walks up from the bottom and stops after n non-blank lines, so it never copies all history.
pub fn text_lines<L: EventListener>(term: &Term<L>, scope: TextScope) -> String {
    let grid = term.grid();
    let cols = term.columns();
    let top = match scope {
        TextScope::Screen => 0,
        _ => -(grid.history_size() as i32),
    };
    let limit = match scope {
        TextScope::Last(n) => Some(n),
        _ => None,
    };
    let wraps = |row: i32| {
        grid[Line(row)][Column(cols - 1)]
            .flags
            .contains(Flags::WRAPLINE)
    };
    // Logical lines, bottom first.
    let mut lines: Vec<String> = Vec::new();
    let mut found = 0;
    let mut end = term.screen_lines() as i32 - 1;
    while end >= top && limit.is_none_or(|n| found < n) {
        let mut start = end;
        while start > top && wraps(start - 1) {
            start -= 1;
        }
        let mut text = String::new();
        for row in start..=end {
            let cells = &grid[Line(row)];
            for c in 0..cols {
                let cell = &cells[Column(c)];
                if cell
                    .flags
                    .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
                {
                    continue;
                }
                text.push(cell.c);
                if let Some(extra) = cell.zerowidth() {
                    text.extend(extra);
                }
            }
        }
        let text = text.trim_end();
        if !text.is_empty() {
            found += 1;
        }
        if !text.is_empty() || limit.is_none() {
            lines.push(text.to_string());
        }
        end = start - 1;
    }
    lines.reverse();
    let first = lines
        .iter()
        .position(|l| !l.is_empty())
        .unwrap_or(lines.len());
    let last = lines
        .iter()
        .rposition(|l| !l.is_empty())
        .map_or(first, |i| i + 1);
    lines[first..last].join("\n")
}

/// One cell as the view draws it: its colours resolved (dim, inverse, the selection over them),
/// a tab or hidden text as a blank (shared by `snapshot` and M11ab's `lines_snapshot`).
fn cell_view(
    cell: &Cell,
    point: Point,
    overrides: &Colors,
    selection: Option<SelectionRange>,
    theme: &TermColors,
) -> CellView {
    let flags = cell.flags;
    let mut fg = colors::resolve(cell.fg, overrides, theme);
    let mut bg = colors::resolve(cell.bg, overrides, theme);
    if flags.contains(Flags::DIM) {
        fg = colors::dim(fg);
    }
    if flags.contains(Flags::INVERSE) {
        std::mem::swap(&mut fg, &mut bg);
    }
    // After the inverse swap, so a selection always shows.
    if selection.is_some_and(|range| range.contains(point)) {
        match theme.selection_background {
            Some(selected_bg) => {
                bg = selected_bg;
                // A foreground set for it wins; else the glyph keeps its colour where it reads
                // on the selection (batch 3, chore 3), from a table made once per theme.
                fg = match theme.selection_foreground {
                    Some(selected_fg) => selected_fg,
                    None => crate::term_colors::selected_ink(theme, fg),
                };
            }
            // Unset (a theme `resolve` didn't settle): swap the window's colors (as Ghostty
            // does), so gray text stays readable.
            None => {
                bg = theme.foreground;
                fg = theme.selection_foreground.unwrap_or(theme.background);
            }
        }
    }
    CellView {
        // A tab (HT leaves '\t' in the cell it starts from, for copy) draws as a blank:
        // shaped as text it gets a tab-stop advance and pushes the rest off the grid.
        ch: if flags.contains(Flags::HIDDEN) || cell.c == '\t' {
            ' '
        } else {
            cell.c
        },
        fg,
        bg,
        bold: flags.contains(Flags::BOLD),
        italic: flags.contains(Flags::ITALIC),
        underline: flags.intersects(Flags::ALL_UNDERLINES),
        spacer: flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER),
        wide: flags.contains(Flags::WIDE_CHAR),
    }
}

/// Grid lines `top..=bottom` (scrollback lines negative), clamped to the grid, each as the view
/// draws it, as `snapshot` draws the screen's (M11ab: a card's output, the live box's rows).
/// Call while holding the `Term`'s lock.
pub fn lines_snapshot<L: EventListener>(
    term: &Term<L>,
    theme: &TermColors,
    top: Line,
    bottom: Line,
) -> Vec<Vec<CellView>> {
    let grid = term.grid();
    let (top, bottom) = (
        top.max(grid.topmost_line()),
        bottom.min(grid.bottommost_line()),
    );
    let content = term.renderable_content();
    let (overrides, selection) = (content.colors, content.selection);
    let cols = term.columns();
    (top.0..=bottom.0)
        .map(|l| {
            let row = &grid[Line(l)];
            (0..cols)
                .map(|c| {
                    let point = Point::new(Line(l), Column(c));
                    cell_view(&row[Column(c)], point, overrides, selection, theme)
                })
                .collect()
        })
        .collect()
}

/// Copy the visible screen out of the `Term` (call while holding its lock, then release it).
pub fn snapshot<L: EventListener>(term: &Term<L>, theme: &TermColors) -> GridSnapshot {
    let rows = term.screen_lines();
    let cols = term.columns();
    let content = term.renderable_content();
    let overrides = content.colors;
    let selection = content.selection;
    // Grid lines are negative when scrolled back; viewport row = line + display_offset.
    let offset = content.display_offset as i32;
    let mut lines = vec![vec![CellView::blank(theme); cols]; rows];

    for indexed in content.display_iter {
        let row = indexed.point.line.0 + offset;
        let col = indexed.point.column.0;
        if row < 0 || row as usize >= rows || col >= cols {
            continue;
        }
        lines[row as usize][col] =
            cell_view(indexed.cell, indexed.point, overrides, selection, theme);
    }

    let c = content.cursor;
    let cursor_row = c.point.line.0 + offset;
    let cursor = (c.shape != CursorShape::Hidden
        && cursor_row >= 0
        && (cursor_row as usize) < rows)
        .then(|| CursorView {
            row: cursor_row as usize,
            col: c.point.column.0,
            shape: c.shape,
            blinking: term.cursor_style().blinking,
        });

    GridSnapshot {
        cols,
        rows,
        lines,
        cursor,
        alt_screen: term.mode().contains(TermMode::ALT_SCREEN),
        display_offset: content.display_offset,
        clears: 0,
        blocks: Vec::new(),
    }
}

/// A screen showing `text` as a program would print it to a `dims` terminal, for previews.
/// Lines too long for it are cut at its edge, not wrapped; once it is full it scrolls, as a
/// terminal does.
pub fn fixed_screen(text: &str, dims: TermDims, theme: &TermColors) -> GridSnapshot {
    // Printed on a wide screen and then cropped, so a cut line just stops (with auto-wrap off,
    // a terminal would overprint its last column with the rest of the line).
    let wide = TermDims {
        cols: dims.cols.max(FIXED_SCREEN_COLS),
        rows: dims.rows,
    };
    let mut term = Term::new(crate::terminal::term_config(), &wide, VoidListener);
    let mut processor: Processor<StdSyncHandler> = Processor::new();
    // Auto-wrap off (DECAWM) for lines wider still.
    processor.advance(&mut term, b"\x1b[?7l");
    processor.advance(&mut term, text.as_bytes());
    let mut snap = snapshot(&term, theme);
    for line in &mut snap.lines {
        line.truncate(dims.cols);
    }
    snap.cols = dims.cols;
    snap.cursor = snap.cursor.filter(|c| c.col < dims.cols);
    snap
}

/// How wide `fixed_screen` prints before cropping.
const FIXED_SCREEN_COLS: usize = 200;

/// A horizontal span of cells sharing a non-default background color.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BgRect {
    pub col: usize,
    pub cells: usize,
    pub color: Rgb,
}

/// A horizontal span of cells drawn with one text style (shaped as one GPUI line).
#[derive(Clone, Debug, PartialEq)]
pub struct TextSpan {
    pub col: usize,
    pub cells: usize,
    pub text: String,
    pub fg: Rgb,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
}

/// Merge adjacent same-colored backgrounds; the default background is painted once for the
/// whole view, so it's skipped here.
pub fn bg_rects(line: &[CellView], default_bg: Rgb) -> Vec<BgRect> {
    let mut out: Vec<BgRect> = Vec::new();
    for (col, cell) in line.iter().enumerate() {
        if cell.bg == default_bg {
            continue;
        }
        match out.last_mut() {
            Some(r) if r.color == cell.bg && r.col + r.cells == col => r.cells += 1,
            _ => out.push(BgRect {
                col,
                cells: 1,
                color: cell.bg,
            }),
        }
    }
    out
}

/// Group contiguous same-style cells into spans. Spaces extend a span but never start one,
/// so blank areas cost nothing; wide-glyph spacers are skipped (and so end the span).
pub fn text_spans(line: &[CellView]) -> Vec<TextSpan> {
    let mut out: Vec<TextSpan> = Vec::new();
    for (col, cell) in line.iter().enumerate() {
        if cell.spacer {
            continue;
        }
        let continues = |s: &TextSpan| {
            s.col + s.cells == col
                && s.fg == cell.fg
                && s.bold == cell.bold
                && s.italic == cell.italic
                && s.underline == cell.underline
        };
        match out.last_mut() {
            Some(s) if continues(s) => {
                s.text.push(cell.ch);
                s.cells += 1;
            }
            _ if cell.ch == ' ' && !cell.underline => {}
            _ => out.push(TextSpan {
                col,
                cells: 1,
                text: cell.ch.to_string(),
                fg: cell.fg,
                bold: cell.bold,
                italic: cell.italic,
                underline: cell.underline,
            }),
        }
    }
    // Trailing spaces draw nothing (unless underlined): drop them.
    for s in &mut out {
        if !s.underline {
            let trimmed = s.text.trim_end_matches(' ').len();
            s.cells -= s.text.len() - trimmed;
            s.text.truncate(trimmed);
        }
    }
    out
}

/// Underline every visible cell from `start` to `end` inclusive, wrapping across lines.
pub fn underline_cells(snap: &mut GridSnapshot, start: Point, end: Point, display_offset: usize) {
    let offset = display_offset as i32;
    for line in start.line.0..=end.line.0 {
        let row = line + offset;
        if row < 0 || row as usize >= snap.rows {
            continue;
        }
        let from = if line == start.line.0 {
            start.column.0
        } else {
            0
        };
        let to = if line == end.line.0 {
            end.column.0
        } else {
            snap.cols.saturating_sub(1)
        };
        for cell in snap.lines[row as usize].iter_mut().take(to + 1).skip(from) {
            cell.underline = true;
        }
    }
}

#[cfg(test)]
#[path = "grid_tests.rs"]
mod tests;
