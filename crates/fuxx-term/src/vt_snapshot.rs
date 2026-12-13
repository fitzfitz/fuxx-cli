//! M10a: a `Term` as a VT byte stream. `encode` writes bytes that, fed into a fresh `Term` of the
//! same size and history limit, rebuild its screen. The daemon sends them on attach, so the
//! GUI's replica starts out identical to the authoritative Term.
//!
//! The stream, in order: `ESC c`; every row of scrollback and screen with SGR and OSC 8 runs
//! (soft wraps written as overflow, never `\r\n`, so the rebuilt Term reflows the same way);
//! the kitty keyboard flags; the saved cursor (`ESC 7`); the cursor, its pen and a pending
//! wrap. If the alt screen is up, all of that is written for the primary screen first, then
//! `CSI ?1049h`, a clear with a default pen, and the alt screen's. Last come the modes, the
//! cursor shape, and insert mode.
//!
//! Reaching the primary screen under the alt screen means swapping screens on the source Term
//! (see `encode`): that also clears its selection, marks it fully damaged and replaces its
//! kitty keyboard mode bits with the stack top. Harmless for the daemon.
//!
//! Round-trips (tested): cells (char, colours, SGR flags, underline colour, wide and
//! zero-width chars, tabs, hyperlinks), `WRAPLINE`, history, the alt screen with the primary
//! screen and its history underneath, the cursor (position, pen, pending wrap), the saved
//! cursor (position and pen), and the modes: DECCKM, keypad, mouse modes and encodings, focus,
//! bracketed paste, origin, autowrap, cursor visibility, alternate scroll, urgency hints, LNM,
//! insert, and the cursor shape.
//!
//! Does not round-trip, because alacritty_terminal 0.26 keeps it private with no getter:
//! - the **title** (and title stack) — the daemon keeps the title as session metadata;
//! - the **scroll region** — the rebuilt Term has the full screen as its region until the
//!   program sets one again;
//! - **tab stops** (default every 8 columns) and **G0–G3 charsets** (cell contents are already
//!   translated, only later output would differ);
//! - the kitty keyboard mode **stack**: only its top entry is restored, pushed with `CSI > n u`
//!   (the study said `CSI = n u`, which sets the top entry; on a fresh Term, whose stack is
//!   empty, a push is what recreates it). In fuxx this is moot: `terminal::term_config()` has
//!   `kitty_keyboard: false`, so the flags are never set.
//!
//! Also not restored: the saved cursor's pending-wrap flag and charsets; OSC 4/10/11 colour
//! changes; the scrolled-back view; a pending DEC 2026 synchronized update (that lives in the
//! `Processor`, and a fresh one has none); `WRAPLINE` on the bottom screen row (it cannot be
//! written without scrolling); and a tab in the last column of a wrapped row (written as a
//! space).

use std::io::Write;

use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::{Dimensions, Grid};
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::cell::{Cell, Flags, Hyperlink};
use alacritty_terminal::term::{Term, TermMode};
use alacritty_terminal::vte::ansi::{Color, CursorShape, CursorStyle, NamedColor};

use crate::terminal::CURSOR_UNSET;

/// Cell flags that SGR sets (the rest are layout: wraps and wide-char spacers).
const SGR_FLAGS: Flags = Flags::BOLD
    .union(Flags::DIM)
    .union(Flags::ITALIC)
    .union(Flags::ALL_UNDERLINES)
    .union(Flags::INVERSE)
    .union(Flags::HIDDEN)
    .union(Flags::STRIKEOUT);

/// DEC private modes restored with `CSI ? n h/l`, and the ANSI LNM mode (`CSI 20 h/l`).
const MODES: [(TermMode, &str); 14] = [
    (TermMode::APP_CURSOR, "?1"),
    (TermMode::ORIGIN, "?6"),
    (TermMode::LINE_WRAP, "?7"),
    (TermMode::SHOW_CURSOR, "?25"),
    (TermMode::MOUSE_REPORT_CLICK, "?1000"),
    (TermMode::MOUSE_DRAG, "?1002"),
    (TermMode::MOUSE_MOTION, "?1003"),
    (TermMode::FOCUS_IN_OUT, "?1004"),
    (TermMode::UTF8_MOUSE, "?1005"),
    (TermMode::SGR_MOUSE, "?1006"),
    (TermMode::ALTERNATE_SCROLL, "?1007"),
    (TermMode::URGENCY_HINTS, "?1042"),
    (TermMode::BRACKETED_PASTE, "?2004"),
    (TermMode::LINE_FEED_NEW_LINE, "20"),
];

/// The bytes that rebuild `term` on a fresh `Term` of the same size and history limit.
///
/// Takes `&mut` only to reach the primary screen while the alt screen is up (alacritty has no
/// getter for the inactive grid): it swaps to the primary screen and back, then puts the alt
/// grid back as it was. The Term's contents, cursors and modes are left as they were found; the
/// swap does clear any selection, mark the whole Term damaged, and reset the kitty keyboard
/// mode bits to the top of the alt screen's stack (what they already were). All harmless for
/// the daemon, which has no selection and does not render.
#[cfg(test)] // the daemon uses the capped form
pub fn encode<L: EventListener>(term: &mut Term<L>) -> Vec<u8> {
    encode_with_history(term, usize::MAX)
}

/// `encode`, keeping only the newest `history` lines of scrollback (the daemon's cap on a
/// snapshot's size). The first row kept starts a fresh line even if it continued a wrapped one.
pub fn encode_with_history<L: EventListener>(term: &mut Term<L>, history: usize) -> Vec<u8> {
    let mut enc = Encoder {
        history,
        ..Encoder::default()
    };
    enc.out.extend_from_slice(b"\x1bc");
    if term.mode().contains(TermMode::ALT_SCREEN) {
        let alt = term.grid().clone();
        term.swap_alt();
        enc.screen(term.grid());
        enc.keyboard(*term.mode());
        enc.cursors(term.grid());
        term.swap_alt();
        *term.grid_mut() = alt;
        // `?1049h` hands the alt screen the primary cursor's pen, background included: clear
        // it with a default pen so the alt grid starts out as blank as the original's.
        enc.out
            .extend_from_slice(b"\x1b[?1049h\x1b[H\x1b[0m\x1b[2J");
        enc.pen = Pen::default();
    }
    let mode = *term.mode();
    enc.screen(term.grid());
    enc.keyboard(mode);
    enc.modes(mode);
    enc.cursor_style(term.cursor_style());
    enc.cursors(term.grid());
    if mode.contains(TermMode::INSERT) {
        enc.out.extend_from_slice(b"\x1b[4h");
    }
    enc.out
}

/// How many history lines `encode` would write: the primary screen's scrollback, also while
/// the alt screen is up. The Term is left as `encode` leaves it.
pub fn history_lines<L: EventListener>(term: &mut Term<L>) -> usize {
    if !term.mode().contains(TermMode::ALT_SCREEN) {
        return term.grid().history_size();
    }
    let alt = term.grid().clone();
    term.swap_alt();
    let lines = term.grid().history_size();
    term.swap_alt();
    *term.grid_mut() = alt;
    lines
}

/// The rendition the rebuilding Term will write cells with (its cursor template).
#[derive(Clone, PartialEq)]
struct Pen {
    fg: Color,
    bg: Color,
    flags: Flags,
    underline: Option<Color>,
}

impl Default for Pen {
    fn default() -> Self {
        Pen {
            fg: Color::Named(NamedColor::Foreground),
            bg: Color::Named(NamedColor::Background),
            flags: Flags::empty(),
            underline: None,
        }
    }
}

impl Pen {
    fn of(cell: &Cell) -> Self {
        Pen {
            fg: cell.fg,
            bg: cell.bg,
            flags: cell.flags & SGR_FLAGS,
            underline: cell.underline_color(),
        }
    }
}

#[derive(Default)]
struct Encoder {
    out: Vec<u8>,
    pen: Pen,
    link: Option<Hyperlink>,
    /// Scrollback lines to write, newest first.
    history: usize,
}

impl Encoder {
    /// Every row from the top of the scrollback to the bottom of the screen. Rows that the
    /// rebuilding Term pushes off the top land in its scrollback, as they did in the original.
    fn screen(&mut self, grid: &Grid<Cell>) {
        let cols = grid.columns();
        self.out.reserve(grid.total_lines() * cols);
        let bottom = grid.bottommost_line();
        let mut prev_wrapped = false;
        let oldest = -(i32::try_from(self.history).unwrap_or(i32::MAX));
        for line in grid.topmost_line().0.max(oldest)..=bottom.0 {
            let row = &grid[Line(line)];
            let last_row = line == bottom.0;
            let wrapped = !last_row && row[Column(cols - 1)].flags.contains(Flags::WRAPLINE);
            let mut end = if wrapped {
                cols
            } else {
                (0..cols)
                    .rev()
                    .find(|&c| !is_blank(&row[Column(c)]))
                    .map_or(0, |c| c + 1)
            };
            // The row above only gets its WRAPLINE once a character overflows into this one.
            if prev_wrapped && end == 0 {
                end = 1;
            }
            for col in 0..end {
                let cell = &row[Column(col)];
                if cell
                    .flags
                    .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
                {
                    continue; // written by the wide char itself
                }
                if cell.c == '\t' && col + 1 < cols {
                    // HT stores '\t' in a blank cell and jumps to a tab stop; jump back after.
                    self.set_pen(cell);
                    let _ = write!(self.out, " \x1b[{}G\t\x1b[{}G", col + 1, col + 2);
                    self.zerowidth(cell);
                } else {
                    self.cell(cell);
                }
            }
            if wrapped {
                prev_wrapped = true;
                continue;
            }
            // Overflowing into a new bottom row scrolls with the pen's background, which may
            // have coloured the part of this row that was not written.
            if prev_wrapped && end < cols && row[Column(0)].bg != Pen::default().bg {
                self.set_pen(&Cell::default());
                self.out.extend_from_slice(b"\x1b[K");
            }
            if !last_row {
                // A linefeed that scrolls fills the new row with the pen's background.
                if self.pen.bg != Pen::default().bg {
                    self.set_pen(&Cell::default());
                }
                self.out.extend_from_slice(b"\r\n");
            }
            prev_wrapped = false;
        }
    }

    /// Kitty keyboard flags, pushed as one stack entry.
    fn keyboard(&mut self, mode: TermMode) {
        let bits = [
            TermMode::DISAMBIGUATE_ESC_CODES,
            TermMode::REPORT_EVENT_TYPES,
            TermMode::REPORT_ALTERNATE_KEYS,
            TermMode::REPORT_ALL_KEYS_AS_ESC,
            TermMode::REPORT_ASSOCIATED_TEXT,
        ];
        let flags: u8 = bits
            .iter()
            .enumerate()
            .filter(|(_, m)| mode.contains(**m))
            .map(|(i, _)| 1 << i)
            .sum();
        if flags != 0 {
            let _ = write!(self.out, "\x1b[>{flags}u");
        }
    }

    /// Modes that differ from a freshly reset Term's, except insert mode (written last, since
    /// it would shift the cells written before it).
    fn modes(&mut self, mode: TermMode) {
        let default = TermMode::default();
        for (flag, code) in MODES {
            if mode.contains(flag) != default.contains(flag) {
                let set = if mode.contains(flag) { 'h' } else { 'l' };
                let _ = write!(self.out, "\x1b[{code}{set}");
            }
        }
        if mode.contains(TermMode::APP_KEYPAD) {
            self.out.extend_from_slice(b"\x1b=");
        }
    }

    /// DECSCUSR, unless it is the marker `CURSOR_UNSET` ("no program has chosen"), which the
    /// rebuilding Term's own config (`term_config`) gives. A steady block is a program's choice
    /// like any other. The marker with its blinking stopped (`ESC [ ? 12 l`) is written as that.
    fn cursor_style(&mut self, style: CursorStyle) {
        if style == CURSOR_UNSET {
            return;
        }
        let steady = match style.shape {
            CursorShape::Block => 2,
            CursorShape::Underline => 4,
            CursorShape::Beam => 6,
            // Not settable by DECSCUSR: only the marker has this shape, here not blinking.
            CursorShape::HollowBlock => {
                self.out.extend_from_slice(b"\x1b[?12l");
                return;
            }
            CursorShape::Hidden => return, // never a Term's style, only how it renders
        };
        let _ = write!(self.out, "\x1b[{} q", steady - u8::from(style.blinking));
    }

    /// The saved cursor, then the cursor with its pen and pending wrap.
    fn cursors(&mut self, grid: &Grid<Cell>) {
        let saved = &grid.saved_cursor;
        self.set_pen(&saved.template);
        self.goto(saved.point);
        self.out.extend_from_slice(b"\x1b7");

        let cursor = &grid.cursor;
        self.goto(cursor.point);
        if cursor.input_needs_wrap && cursor.point.column == grid.last_column() {
            // Rewrite the last cell: writing into the last column is what sets a pending wrap.
            let row = &grid[cursor.point.line];
            let mut col = cursor.point.column;
            if row[col].flags.contains(Flags::WIDE_CHAR_SPACER) && col.0 > 0 {
                col -= 1;
                self.goto(Point::new(cursor.point.line, col));
            }
            let cell = &row[col];
            if cell.c == '\t' {
                self.cell(&Cell {
                    c: ' ',
                    ..cell.clone()
                });
            } else {
                self.cell(cell);
            }
        }
        self.set_pen(&cursor.template);
    }

    /// One cell: its pen, its character and its zero-width characters.
    fn cell(&mut self, cell: &Cell) {
        self.set_pen(cell);
        let mut buf = [0; 4];
        self.out
            .extend_from_slice(cell.c.encode_utf8(&mut buf).as_bytes());
        self.zerowidth(cell);
    }

    fn zerowidth(&mut self, cell: &Cell) {
        for c in cell.zerowidth().unwrap_or_default() {
            let mut buf = [0; 4];
            self.out
                .extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
        }
    }

    fn goto(&mut self, point: Point) {
        let _ = write!(
            self.out,
            "\x1b[{};{}H",
            point.line.0 + 1,
            point.column.0 + 1
        );
    }

    /// Switch SGR and the OSC 8 link to `cell`'s, writing only what changed.
    fn set_pen(&mut self, cell: &Cell) {
        let pen = Pen::of(cell);
        if pen != self.pen {
            self.sgr(&pen);
            self.pen = pen;
        }
        let link = cell.hyperlink();
        if link != self.link {
            match &link {
                Some(l) => {
                    let _ = write!(self.out, "\x1b]8;id={};{}\x1b\\", l.id(), l.uri());
                }
                None => self.out.extend_from_slice(b"\x1b]8;;\x1b\\"),
            }
            self.link = link;
        }
    }

    /// A full SGR from reset: `CSI 0 ; ... m`.
    fn sgr(&mut self, pen: &Pen) {
        const FLAGS: [(Flags, &[u8]); 11] = [
            (Flags::BOLD, b";1"),
            (Flags::DIM, b";2"),
            (Flags::ITALIC, b";3"),
            (Flags::UNDERLINE, b";4"),
            (Flags::DOUBLE_UNDERLINE, b";4:2"),
            (Flags::UNDERCURL, b";4:3"),
            (Flags::DOTTED_UNDERLINE, b";4:4"),
            (Flags::DASHED_UNDERLINE, b";4:5"),
            (Flags::INVERSE, b";7"),
            (Flags::HIDDEN, b";8"),
            (Flags::STRIKEOUT, b";9"),
        ];
        self.out.extend_from_slice(b"\x1b[0");
        for (flag, param) in FLAGS {
            if pen.flags.contains(flag) {
                self.out.extend_from_slice(param);
            }
        }
        self.colour(pen.fg, 30, 90, 38);
        self.colour(pen.bg, 40, 100, 48);
        if let Some(underline) = pen.underline {
            self.colour(underline, 0, 0, 58);
        }
        self.out.push(b'm');
    }

    /// `;` and the SGR parameter for a colour: `base + n` for the 8 named colours, `bright + n`
    /// for their bright forms, `ext;5;n` for indexed and `ext;2;r;g;b` for RGB. Default colours
    /// need none (SGR 0 already set them); the other named colours cannot come from SGR.
    fn colour(&mut self, color: Color, base: u8, bright: u8, ext: u8) {
        let _ = match color {
            Color::Spec(rgb) => write!(self.out, ";{ext};2;{};{};{}", rgb.r, rgb.g, rgb.b),
            Color::Indexed(n) => write!(self.out, ";{ext};5;{n}"),
            Color::Named(named) if base > 0 => match named as usize {
                n @ 0..=7 => write!(self.out, ";{}", base as usize + n),
                n @ 8..=15 => write!(self.out, ";{}", bright as usize + n - 8),
                _ => Ok(()),
            },
            Color::Named(_) => Ok(()),
        };
    }
}

/// A cell indistinguishable from an untouched one (layout flags aside).
fn is_blank(cell: &Cell) -> bool {
    cell.c == ' '
        && Pen::of(cell) == Pen::default()
        && cell.flags.difference(Flags::WRAPLINE).is_empty()
        && cell.zerowidth().is_none_or(<[char]>::is_empty)
        && cell.hyperlink().is_none()
}

#[cfg(test)]
#[path = "vt_snapshot_tests.rs"]
mod tests;
