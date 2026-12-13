//! Command blocks (M11l): where each command, its output and its end are, kept **inside the
//! grid** as a hidden hyperlink ("tag") on column 0 of the command row's logical-line start.
//!
//! `alacritty_terminal` carries a cell's hyperlink through scrolling, the scrollback cap (the
//! evicted row is reset), reflow (cells move whole, and a logical line's first cell stays in
//! column 0), `ESC [2J` (rows pushed into scrollback) and `vt_snapshot`, and drops it on
//! `ESC [3J`, `ESC c` and any write to the cell. So a tag needs no side table that could drift.
//!
//! The tag's counts are **logical lines**: a row and its soft-wrapped continuations
//! (`WRAPLINE` on the row above's last cell) count as one, so they stay right at any width.
//!
//! `advance` replaces a bare `Processor::advance`: it splits the bytes at the end of each OSC
//! 133 mark (`shell_marks`), so the screen is exactly where the mark was sent when it is
//! applied. Nothing is written on the alternate screen or while a synchronized update is
//! being buffered.
//!
//! `advance` also returns the marks it applied (none of those it dropped), in order, as
//! `command_name::CommandMark`s: a prompt, a command's start and its end. A start carries only
//! the command's **short form**, never the full line, so the line stays in the tag and no mark,
//! and no event made from one, can hold more of it.

use std::collections::hash_map::RandomState;
use std::fmt::Write as _;
use std::hash::{BuildHasher, Hasher};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::{Dimensions, Grid};
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::cell::{Cell, Flags, Hyperlink};
use alacritty_terminal::term::{Term, TermMode};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

use crate::command_name::{CommandMark, short_form};
use crate::grid::BlockView;
use crate::shell_marks::{Mark, MarkScanner, percent_decode};
use crate::term_dims::TermDims;

/// Every tag's URI starts with this (`links.rs` ignores such hyperlinks).
pub const URI_PREFIX: &str = "fuxx-block:";
/// The longest command kept in a tag, in bytes of UTF-8; a longer one is left out (`t=1`).
pub const CMD_CAP: usize = 2048;
/// The most prompt lines above the command row a tag records.
pub const PROMPT_LINES_CAP: u8 = 8;
/// How far up from the cursor a `C` mark looks for its prompt's tag.
pub const C_SCAN_ROWS: usize = 500;

const ID_PREFIX: &str = "fuxx-block-";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockState {
    /// A prompt is shown; nothing has run from it yet.
    Prompt,
    Running,
    Done,
}

impl BlockState {
    fn word(self) -> &'static str {
        match self {
            BlockState::Prompt => "prompt",
            BlockState::Running => "running",
            BlockState::Done => "done",
        }
    }

    fn from_word(word: &str) -> Option<Self> {
        match word {
            "prompt" => Some(BlockState::Prompt),
            "running" => Some(BlockState::Running),
            "done" => Some(BlockState::Done),
            _ => None,
        }
    }
}

/// One command's record, as kept in its tag.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag {
    pub id: String,
    pub state: BlockState,
    /// Logical lines of prompt above the command row (`p`, at most `PROMPT_LINES_CAP`).
    pub prompt_lines: u8,
    /// Logical lines from the command row to the first output row (`c`, set at C).
    pub cmd_lines: Option<u32>,
    /// Logical lines of output (`o`, set at D).
    pub out_lines: Option<u32>,
    /// The exit code (`x`, set at D; none when unknown).
    pub exit: Option<i32>,
    /// The command line (`cmd`), at most `CMD_CAP` bytes.
    pub cmd: Option<String>,
    /// The command was longer than `CMD_CAP` and left out (`t=1`).
    pub truncated: bool,
    /// When the command started, Unix seconds (`t0`, set at C; M11ab's card header).
    pub t0: Option<u64>,
    /// How long it ran, milliseconds (`ms`, set at D by the tagger that saw its C).
    pub ms: Option<u64>,
    /// Where the typing starts, set at B: rows below the tag's row (a wrapped prompt puts B a
    /// row down) and the column (`br`, `bc`; M11ab rework: it moves with the text, unlike the
    /// tagger's cursor point).
    pub input: Option<(u8, u16)>,
}

/// The tag as a hyperlink: `fuxx-block:?v=1&s=…&p=…[&c=…][&o=…][&x=…][&cmd=…][&t=1][&t0=…][&ms=…]`, bytes
/// 0x21–0x7E only and never `;`, so `vt_snapshot` writes it and `vte` reads it back unchanged.
pub fn encode(tag: &Tag) -> Hyperlink {
    let mut uri = format!(
        "{URI_PREFIX}?v=1&s={}&p={}",
        tag.state.word(),
        tag.prompt_lines.min(PROMPT_LINES_CAP)
    );
    if let Some(c) = tag.cmd_lines {
        let _ = write!(uri, "&c={c}");
    }
    if let Some(o) = tag.out_lines {
        let _ = write!(uri, "&o={o}");
    }
    if let Some(x) = tag.exit {
        let _ = write!(uri, "&x={x}");
    }
    if let Some(cmd) = &tag.cmd {
        uri.push_str("&cmd=");
        for b in cmd.bytes() {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                uri.push(b as char);
            } else {
                let _ = write!(uri, "%{b:02X}");
            }
        }
    }
    if tag.truncated {
        uri.push_str("&t=1");
    }
    if let Some(t0) = tag.t0 {
        let _ = write!(uri, "&t0={t0}");
    }
    if let Some(ms) = tag.ms {
        let _ = write!(uri, "&ms={ms}");
    }
    if let Some((rows, col)) = tag.input {
        let _ = write!(uri, "&br={rows}&bc={col}");
    }
    Hyperlink::new(Some(&tag.id), uri)
}

/// The tag a hyperlink carries, if it is one of ours (any other link, another version, or a
/// malformed one gives none). A `cmd` that doesn't decode is read as absent.
pub fn decode(link: &Hyperlink) -> Option<Tag> {
    let query = link.uri().strip_prefix(URI_PREFIX)?.strip_prefix('?')?;
    let mut version = false;
    let mut tag = Tag {
        id: link.id().to_string(),
        state: BlockState::Prompt,
        prompt_lines: 0,
        cmd_lines: None,
        out_lines: None,
        exit: None,
        cmd: None,
        truncated: false,
        t0: None,
        ms: None,
        input: None,
    };
    let (mut br, mut bc) = (None, None);
    let mut state = None;
    for pair in query.split('&') {
        let (key, value) = pair.split_once('=')?;
        match key {
            "v" => version = value == "1",
            "s" => state = Some(BlockState::from_word(value)?),
            "p" => {
                let p = value.parse::<u32>().ok()?;
                tag.prompt_lines = p.min(u32::from(PROMPT_LINES_CAP)) as u8;
            }
            "c" => tag.cmd_lines = Some(value.parse().ok()?),
            "o" => tag.out_lines = Some(value.parse().ok()?),
            "x" => tag.exit = Some(value.parse().ok()?),
            "cmd" => tag.cmd = percent_decode(value.as_bytes()),
            "t" => tag.truncated = value == "1",
            "t0" => tag.t0 = Some(value.parse().ok()?),
            "ms" => tag.ms = Some(value.parse().ok()?),
            "br" => br = Some(value.parse().ok()?),
            "bc" => bc = Some(value.parse().ok()?),
            _ => {}
        }
    }
    if !version {
        return None;
    }
    tag.input = br.zip(bc);
    tag.state = state?;
    Some(tag)
}

/// What the tagger knows of the shell between marks (note 63, Settled 4). `C` and `D` work
/// from scans of the grid, never from this alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ShellState {
    /// Nothing known yet (a new terminal, a reattach, after a command finished).
    Unknown,
    /// Between A and the next C: `lfs` counts the prompt's lines from A to B (line feeds, less
    /// those a cursor-up took back); `seq` is where that count is in an escape sequence;
    /// `input_start` is the cursor at B (none until B); `redraws`: the shell redraws this prompt
    /// after a resize (its A didn't say `redraw=0`), so `resize` may empty it first.
    Prompt {
        lfs: usize,
        seq: Seq,
        input_start: Option<Point>,
        redraws: bool,
    },
    /// After C: `since` is when this tagger saw it (none when the C came before a reattach),
    /// so D can stamp the duration (M11ab).
    Running { since: Option<Instant> },
}

/// The time a mark arrives (M11ab): the wall clock for the tag's `t0`, and a steady instant
/// for its duration. Tests pass their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Now {
    pub unix: u64,
    pub at: Instant,
}

impl Now {
    pub fn current() -> Self {
        Now {
            unix: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs()),
            at: Instant::now(),
        }
    }
}

/// Where the prompt's line count is in an escape sequence, carried from one read to the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Seq {
    Ground,
    /// After `ESC`.
    Esc,
    /// In a CSI (`ESC [`): its parameter so far, and `plain` while it is digits only (no
    /// private marker, second parameter or intermediate byte).
    Csi {
        n: u16,
        plain: bool,
    },
}

/// Writes the tags for one terminal; lives next to its `Term`.
pub struct Tagger {
    state: ShellState,
    /// The next id's number. The first is random (see `Tagger::new`), so two taggers' ids
    /// don't collide in practice (a window's replica and the background service's session)
    /// and a program can't guess them.
    next_id: u64,
    /// The first id's number: this tagger issued `first_id..next_id` (see `issued`).
    first_id: u64,
    /// The last D, with the tagger `Unknown`, found no running tag to finish. Another D before
    /// any A, B or C is skipped without scanning, so a storm of D marks (hostile output) costs
    /// nothing.
    d_missed: bool,
    /// Where a width change emptied the live prompt (`resize`): its first row, counted from
    /// the top of the scrollback so a scroll doesn't move it. The shell's next A finds the
    /// prompt there; see `PromptStart`.
    emptied: Option<i64>,
}

impl Tagger {
    /// A tagger knowing nothing yet. Its ids start at a random number: the clock's
    /// nanoseconds hashed with a std `RandomState` (keyed from the OS's randomness, no crate),
    /// never the clock itself, which a local program can learn (the shell's start time) and
    /// macOS keeps to the microsecond.
    pub fn new() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let mut hasher = RandomState::new().build_hasher();
        hasher.write_u128(nanos);
        let seed = hasher.finish();
        Tagger {
            state: ShellState::Unknown,
            next_id: seed,
            first_id: seed,
            d_missed: false,
            emptied: None,
        }
    }

    /// A prompt is shown and the cursor at its end is known (B seen, no C since).
    pub fn prompt_ready(&self) -> bool {
        self.input_start().is_some()
    }

    /// The first row of the shown prompt, when the shell redraws it after a resize: between its
    /// B and the next C, found from the prompt's tag (written at B on its command row, it
    /// moves with the text, unlike a point) and its prompt lines above that.
    fn redrawn_prompt_top(&self, grid: &Grid<Cell>) -> Option<Line> {
        let ShellState::Prompt {
            input_start: Some(_),
            redraws: true,
            ..
        } = self.state
        else {
            return None;
        };
        let (row, tag) = nearest_tag(grid, grid.cursor.point.line, C_SCAN_ROWS)?;
        if tag.state != BlockState::Prompt {
            return None;
        }
        let mut top = row;
        for _ in 0..tag.prompt_lines {
            if top <= grid.topmost_line() {
                break;
            }
            top = line_start(grid, top - 1);
        }
        Some(top)
    }

    /// The row a width change emptied the live prompt from (`resize`), while the shell hasn't
    /// redrawn it: within the grid, at or above the cursor.
    fn emptied_top(&self, grid: &Grid<Cell>) -> Option<Line> {
        let top = Line(i32::try_from(self.emptied? - grid.history_size() as i64).ok()?);
        (top >= grid.topmost_line() && top <= grid.cursor.point.line).then_some(top)
    }

    /// Where typing started at the shown prompt (the cursor at B).
    pub fn input_start(&self) -> Option<Point> {
        match self.state {
            ShellState::Prompt { input_start, .. } => input_start,
            _ => None,
        }
    }

    /// Whether this tagger wrote id `id` (a block of this run, not a forged or restored tag).
    /// Its ids are `first_id..next_id`, so that range is the set of ids it issued. A forged
    /// tag would have to guess a random 64-bit start (see `new`); a reattach or a
    /// snapshot starts a fresh tagger, so the blocks it brings are not this run's.
    pub fn issued(&self, id: &str) -> bool {
        let Some(n) = id
            .strip_prefix(ID_PREFIX)
            .and_then(|n| n.parse::<u64>().ok())
        else {
            return false;
        };
        // Exactly as `fresh_id` writes it (no `+`, no leading zeros).
        format!("{ID_PREFIX}{n}") == id
            && n.wrapping_sub(self.first_id) < self.next_id.wrapping_sub(self.first_id)
    }

    fn fresh_id(&mut self) -> String {
        let n = self.next_id;
        self.next_id = n.wrapping_add(1);
        format!("{ID_PREFIX}{n}")
    }

    /// Counts the lines of a prompt being drawn (between A and B): each line feed adds one,
    /// and a cursor up (`ESC [ n A`) takes back the line feeds before it. powerlevel10k starts
    /// a multi-line prompt with `\r\n ESC [ A` (room made below, then back up), so counting
    /// line feeds alone would put the prompt's top one row too high.
    fn saw(&mut self, bytes: &[u8]) {
        let ShellState::Prompt {
            lfs,
            seq,
            input_start: None,
            ..
        } = &mut self.state
        else {
            return;
        };
        for &b in bytes {
            *seq = match (*seq, b) {
                // A line feed moves the cursor even inside a sequence.
                (s, b'\n') => {
                    *lfs += 1;
                    s
                }
                (_, 0x1b) => Seq::Esc,
                // CAN and SUB cancel a sequence.
                (_, 0x18 | 0x1a) => Seq::Ground,
                (Seq::Esc, b'[') => Seq::Csi { n: 0, plain: true },
                (Seq::Csi { n, plain }, b'0'..=b'9') => Seq::Csi {
                    n: n.saturating_mul(10).saturating_add(u16::from(b - b'0')),
                    plain,
                },
                (Seq::Csi { n, .. }, 0x20..=0x3f) => Seq::Csi { n, plain: false },
                (Seq::Csi { n, plain }, 0x40..=0x7e) => {
                    if b == b'A' && plain {
                        *lfs = lfs.saturating_sub(usize::from(n.max(1)));
                    }
                    Seq::Ground
                }
                // Other control bytes inside a CSI run without ending it.
                (s @ Seq::Csi { .. }, ..0x20) => s,
                _ => Seq::Ground,
            };
        }
    }

    fn apply<L>(&mut self, term: &mut Term<L>, mark: Mark, now: Now) {
        let cursor = term.grid().cursor.point;
        if !matches!(mark, Mark::Done { .. }) {
            self.d_missed = false;
        }
        match mark {
            Mark::PromptStart { redraw } => {
                // The first redraw after a width change that emptied the prompt (your report,
                // 2026-11-21): a resize between the two pieces of the shell's previous redraw
                // left its second piece placed for a wider grid, which wrapped and moved the
                // cursor down. The rows between the emptied prompt's row and the cursor hold
                // only that piece: they're emptied and the redraw starts back on the prompt's
                // row (the shell places everything relative to where it starts). At most 4
                // rows, never across a tag.
                if let Some(abs) = self.emptied.take() {
                    let grid = term.grid_mut();
                    let top = Line((abs - grid.history_size() as i64) as i32);
                    let rows = cursor.line.0 - top.0;
                    let clear = top >= grid.topmost_line()
                        && (1..=4).contains(&rows)
                        && (top.0..cursor.line.0).all(|l| tag_at(grid, Line(l)).is_none());
                    if clear {
                        let blank = Cell::default();
                        for l in top.0..cursor.line.0 {
                            grid[Line(l)].reset(&blank);
                        }
                        grid.cursor.point.line = top;
                    }
                }
                let cursor = term.grid().cursor.point;
                // The prompt always starts a hard line. zsh's PROMPT_SP, after output without
                // a final newline, prints its EOL mark and `cols - 1` spaces, then `\r`: the
                // spaces soft-wrap the output's row, so without this the prompt and command
                // row would be a continuation of the output (B would tag the output's row and
                // the earlier block would swallow the prompt). With the cursor at column 0,
                // the row above's `WRAPLINE` is cleared. This is the only grid flag fuxx
                // writes.
                let grid = term.grid_mut();
                if cursor.column == Column(0) && cursor.line > grid.topmost_line() {
                    let last = grid.last_column();
                    grid[cursor.line - 1i32][last].flags.remove(Flags::WRAPLINE);
                }
                self.state = ShellState::Prompt {
                    lfs: 0,
                    seq: Seq::Ground,
                    input_start: None,
                    redraws: redraw,
                };
            }
            Mark::CommandStart => {
                let (lfs, redraws) = match self.state {
                    ShellState::Prompt { lfs, redraws, .. } => (lfs, redraws),
                    _ => (0, false),
                };
                let row = line_start(term.grid(), cursor.line);
                // A prompt that fills its row leaves the cursor at the margin with the wrap
                // pending: the typing starts on the next row, at column 0 (your powerlevel10k
                // prompt in a long folder, 2026-11-22). On the bottom row that row comes by a
                // scroll, which brings it to this line.
                let wraps = term.grid().cursor.input_needs_wrap;
                // The typing's row below the prompt's tag row (it moves with the text).
                let below = cursor.line.0 - row.0 + i32::from(wraps);
                let cursor = if wraps {
                    let bottom = term.grid().bottommost_line();
                    Point::new((cursor.line + 1i32).min(bottom), Column(0))
                } else {
                    cursor
                };
                // A B repeated with no redraw in between (a second integration) finds this
                // prompt's tag and keeps its id. A redraw overwrites column 0, which drops the
                // old tag, so the redrawn prompt gets a fresh id.
                let id = match tag_at(term.grid(), row) {
                    Some(old) if old.state == BlockState::Prompt => old.id,
                    _ => self.fresh_id(),
                };
                let tag = Tag {
                    id,
                    state: BlockState::Prompt,
                    prompt_lines: lfs.min(usize::from(PROMPT_LINES_CAP)) as u8,
                    cmd_lines: None,
                    out_lines: None,
                    exit: None,
                    cmd: None,
                    truncated: false,
                    t0: None,
                    ms: None,
                    input: Some((
                        below.clamp(0, 255) as u8,
                        cursor.column.0.min(usize::from(u16::MAX)) as u16,
                    )),
                };
                write_tag(term, row, &tag);
                self.state = ShellState::Prompt {
                    lfs,
                    seq: Seq::Ground,
                    input_start: Some(cursor),
                    redraws,
                };
            }
            Mark::OutputStart { cmd, truncated } => {
                self.emptied = None;
                // A second C (another integration) keeps the first one's start.
                let since = match self.state {
                    ShellState::Running { since: Some(s) } => s,
                    _ => now.at,
                };
                self.state = ShellState::Running { since: Some(since) };
                let grid = term.grid();
                let Some((row, mut tag)) = nearest_tag(grid, cursor.line, C_SCAN_ROWS) else {
                    return;
                };
                match tag.state {
                    BlockState::Prompt => {
                        tag.state = BlockState::Running;
                        tag.cmd_lines = Some(count_lines(grid, row, cursor.line));
                        tag.cmd = cmd;
                        tag.truncated = truncated;
                        tag.t0 = Some(now.unix);
                    }
                    // A second C (another integration) only fills a missing command.
                    BlockState::Running
                        if tag.cmd.is_none() && !tag.truncated && (cmd.is_some() || truncated) =>
                    {
                        tag.cmd = cmd;
                        tag.truncated = truncated;
                    }
                    _ => return,
                }
                write_tag(term, row, &tag);
            }
            Mark::Done { exit } => {
                if self.state == ShellState::Unknown && self.d_missed {
                    return;
                }
                // Right after an A (no B or C yet), a D ends nothing: shells send it before
                // the prompt starts. Ignored without a scan, so a storm of A + D pairs (which
                // clear `d_missed`) costs nothing.
                if matches!(
                    self.state,
                    ShellState::Prompt {
                        input_start: None,
                        ..
                    }
                ) {
                    return;
                }
                let since = match self.state {
                    ShellState::Running { since } => since,
                    _ => None,
                };
                self.state = ShellState::Unknown;
                let grid = term.grid();
                let rows = grid.history_size() + grid.screen_lines();
                let found = nearest_tag(grid, cursor.line, rows);
                let Some((row, mut tag)) = found.filter(|(_, t)| t.state == BlockState::Running)
                else {
                    self.d_missed = true;
                    return;
                };
                let out_start = lines_down(
                    grid,
                    row,
                    tag.cmd_lines.unwrap_or(1),
                    grid.bottommost_line(),
                );
                // Output ends above the cursor, or on its row when something is printed there
                // (output without a final newline).
                let end = cursor.line + i32::from(cursor.column > Column(0));
                tag.state = BlockState::Done;
                tag.out_lines = Some(count_lines(grid, out_start, end));
                tag.exit = exit;
                tag.ms = since.map(|s| now.at.saturating_duration_since(s).as_millis() as u64);
                write_tag(term, row, &tag);
            }
        }
    }
}

/// Feeds a terminal's raw output to its `Term`, writing the tags its OSC 133 marks call for:
/// the processor is advanced exactly to the end of each mark before the mark is applied
/// (`vte` carries its state across calls, so the screen is the same as unsplit). Returns the
/// marks it applied, in order, as `CommandMark`s (see the module doc).
pub fn advance<L: EventListener>(
    processor: &mut Processor<StdSyncHandler>,
    term: &mut Term<L>,
    tagger: &mut Tagger,
    scanner: &mut MarkScanner,
    bytes: &[u8],
) -> Vec<CommandMark> {
    advance_at(processor, term, tagger, scanner, bytes, Now::current())
}

/// `advance`, with the marks stamped at `now` (M11ab: a command's start and duration).
pub fn advance_at<L: EventListener>(
    processor: &mut Processor<StdSyncHandler>,
    term: &mut Term<L>,
    tagger: &mut Tagger,
    scanner: &mut MarkScanner,
    bytes: &[u8],
    now: Now,
) -> Vec<CommandMark> {
    // `clear`'s erase-everything pair (`shell_marks::FullClear`): the scrollback is emptied
    // again where it ends, so the screen its 2J scrolled up goes too.
    let ends = scanner.full_clear.feed(bytes);
    if ends.is_empty() {
        return advance_part(processor, term, tagger, scanner, bytes, now);
    }
    let mut applied = Vec::new();
    let mut from = 0;
    for end in ends {
        applied.extend(advance_part(
            processor,
            term,
            tagger,
            scanner,
            &bytes[from..end],
            now,
        ));
        if !term.mode().contains(TermMode::ALT_SCREEN) {
            term.grid_mut().clear_history();
        }
        from = end;
    }
    applied.extend(advance_part(
        processor,
        term,
        tagger,
        scanner,
        &bytes[from..],
        now,
    ));
    applied
}

/// `advance_at` on one part of the bytes (between full clears).
fn advance_part<L: EventListener>(
    processor: &mut Processor<StdSyncHandler>,
    term: &mut Term<L>,
    tagger: &mut Tagger,
    scanner: &mut MarkScanner,
    bytes: &[u8],
    now: Now,
) -> Vec<CommandMark> {
    let mut applied = Vec::new();
    let mut from = 0;
    for (end, mark) in scanner.feed(bytes) {
        let part = &bytes[from..end];
        processor.advance(term, part);
        tagger.saw(part);
        // On the alternate screen, or inside a synchronized update (the cursor isn't where
        // the bytes say yet), the mark is dropped.
        if !term.mode().contains(TermMode::ALT_SCREEN) && processor.sync_bytes_count() == 0 {
            let command = match &mark {
                Mark::PromptStart { .. } => Some(CommandMark::Prompt),
                Mark::CommandStart => None,
                Mark::OutputStart { cmd, .. } => Some(CommandMark::Started {
                    short: cmd.as_deref().and_then(short_form),
                }),
                Mark::Done { exit } => Some(CommandMark::Ended { exit: *exit }),
            };
            tagger.apply(term, mark, now);
            applied.extend(command);
        }
        from = end;
    }
    let rest = &bytes[from..];
    processor.advance(term, rest);
    tagger.saw(rest);
    applied
}

/// What Rerun needs to know of a terminal, read under one lock (M11l §4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RerunFacts {
    /// The block's tag was written by this terminal's tagger in this run.
    pub ours: bool,
    pub prompt_ready: bool,
    pub at_input_start: bool,
    pub bracketed: bool,
    pub alt_screen: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Ok,
    Failed(i32),
    /// Finished, exit code not reported.
    Unknown,
    Running,
}

/// One command, read from its tag. Rows are the grid's lines (negative in scrollback).
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub id: String,
    pub outcome: Outcome,
    pub prompt_top: Line,
    pub cmd_row: Line,
    /// The command line's last row (a wrapped command line runs past `cmd_row`).
    pub cmd_end: Line,
    /// First and last output rows; none when there is no output.
    pub output: Option<(Line, Line)>,
    pub cmd: Option<String>,
    /// The tag's start (Unix seconds) and duration (milliseconds), when it has them (M11ab).
    pub t0: Option<u64>,
    pub ms: Option<u64>,
}

/// Every running or finished command still in the grid, oldest first; none on the alternate
/// screen. Each block keeps to the rows between the tags around it (any tag, a prompt's too),
/// so no row is in two blocks, whatever a forged tag claims, and the walks add up to one pass
/// over the grid. Reads the whole scrollback: on a keypress or off the UI thread only.
pub fn list<L>(term: &Term<L>) -> Vec<Block> {
    segments(term)
        .into_iter()
        .filter_map(|s| match s {
            Segment::Command(b) => Some(b),
            Segment::Prompt { .. } => None,
        })
        .collect()
}

/// One tagged stretch of the grid (M11ab's card view): a command (running or finished), or a
/// prompt with no command (an empty Return, ⌃C on a half-typed line, or the prompt shown now),
/// from its prompt's top to the row above the next segment's.
#[derive(Clone, Debug, PartialEq)]
pub enum Segment {
    Prompt {
        id: String,
        /// Its tag's row (the first row of B's line).
        row: Line,
        top: Line,
        bottom: Line,
        /// Where the typing starts: its row and column (from the tag; none for an older one).
        input: Option<(Line, usize)>,
    },
    Command(Block),
}

/// Every segment still in the grid, oldest first (`list`'s blocks with the prompts between
/// them); none on the alternate screen. Reads the whole scrollback, as `list`.
pub fn segments<L>(term: &Term<L>) -> Vec<Segment> {
    if term.mode().contains(TermMode::ALT_SCREEN) {
        return Vec::new();
    }
    let grid = term.grid();
    let cursor = grid.cursor.point.line;
    let (top, bottom) = (grid.topmost_line(), grid.bottommost_line());
    let tags: Vec<(Line, Tag)> = (top.0..=bottom.0)
        .map(Line)
        .filter_map(|row| Some((row, tag_at(grid, row)?)))
        .collect();
    let mut segments = Vec::new();
    // The first row the next block may use: below the last tag and block seen.
    let mut floor = top;
    for (i, (row, tag)) in tags.iter().enumerate() {
        if tag.state == BlockState::Prompt {
            // To the row above the next segment's prompt (its tag's prompt lines above it).
            let last = tags.get(i + 1).map_or(bottom, |(next, next_tag)| {
                lines_up(grid, *next, next_tag.prompt_lines.into(), *row + 1i32) - 1i32
            });
            segments.push(Segment::Prompt {
                id: tag.id.clone(),
                row: *row,
                input: tag
                    .input
                    .map(|(r, c)| (*row + i32::from(r), usize::from(c))),
                top: lines_up(grid, *row, tag.prompt_lines.into(), floor),
                bottom: last.max(*row),
            });
            floor = *row + 1i32;
            continue;
        }
        let stop = tags.get(i + 1).map_or(bottom, |(next, next_tag)| {
            stop_before(grid, tag, *row, *next, next_tag.prompt_lines)
        });
        let (b, cmd_end) = block(grid, *row, tag.clone(), cursor, Bounds { floor, stop });
        floor = last_row(&b, cmd_end) + 1i32;
        segments.push(Segment::Command(b));
    }
    segments
}

/// A block's last row: its output's, or its command's.
fn last_row(block: &Block, cmd_end: Line) -> Line {
    block.output.map_or(cmd_end, |(_, last)| last.max(cmd_end))
}

/// Block `id`, read as `list` reads it (between the tags around it); none on the alternate
/// screen, when it is gone, or when it is only a prompt. Column-0 scans only.
fn find_block<L>(term: &Term<L>, id: &str) -> Option<Block> {
    if term.mode().contains(TermMode::ALT_SCREEN) {
        return None;
    }
    let grid = term.grid();
    let (row, tag) = find_tag(grid, id).filter(|(_, tag)| tag.state != BlockState::Prompt)?;
    let (top, bottom) = (grid.topmost_line(), grid.bottommost_line());
    let cursor = grid.cursor.point.line;
    // As `list` bounds it: below the tag above, and below that one's block if it is one.
    let above = match row > top {
        true => nearest_tag(grid, row - 1i32, (row.0 - top.0) as usize),
        false => None,
    };
    let floor = match above {
        None => top,
        Some((r, t)) if t.state == BlockState::Prompt => r + 1i32,
        Some((r, t)) => {
            let bounds = Bounds {
                floor: r,
                stop: row - 1i32,
            };
            let (b, cmd_end) = block(grid, r, t, cursor, bounds);
            last_row(&b, cmd_end) + 1i32
        }
    };
    let stop = next_tag_row(grid, row, bottom).map_or(bottom, |r| {
        let next_p = tag_at(grid, r).map_or(0, |t| t.prompt_lines);
        stop_before(grid, &tag, row, r, next_p)
    });
    Some(block(grid, row, tag, cursor, Bounds { floor, stop }).0)
}

/// Block `id`'s command line, if it is in the grid and was recorded.
pub fn block_cmd<L>(term: &Term<L>, id: &str) -> Option<String> {
    find_block(term, id)?.cmd
}

/// The top row of the prompt shown now: the newest tag's, if it is a prompt's. Looks from the
/// bottom of the screen to `C_SCAN_ROWS` above the cursor (as far as a `C` looks for its
/// prompt). Tests only, since the hairline above it went (2026-11-10).
#[cfg(test)]
pub fn live_prompt<L>(term: &Term<L>) -> Option<Line> {
    if term.mode().contains(TermMode::ALT_SCREEN) {
        return None;
    }
    let grid = term.grid();
    let bottom = grid.bottommost_line();
    let below_cursor = (bottom.0 - grid.cursor.point.line.0).max(0) as usize;
    let (row, tag) = nearest_tag(grid, bottom, below_cursor + C_SCAN_ROWS)?;
    // A prompt's lines are short: its top is never further up than a `C` would look.
    let floor = row - C_SCAN_ROWS as i32;
    (tag.state == BlockState::Prompt).then(|| lines_up(grid, row, tag.prompt_lines.into(), floor))
}

/// The output of the block `id`, lines right-trimmed and trailing empty lines dropped (empty
/// when it has none); none when no such block is in the grid.
pub fn output_text<L>(term: &Term<L>, id: &str) -> Option<String> {
    Some(text_of(term, &find_block(term, id)?))
}

/// Block `id`'s output (as `output_text`) and its outcome now, from one scan; none when no
/// such block is in the grid. (A block dropped on an agent tab is read as it is then.)
pub fn output_and_outcome<L>(term: &Term<L>, id: &str) -> Option<(String, Outcome)> {
    let block = find_block(term, id)?;
    Some((text_of(term, &block), block.outcome))
}

/// `block`'s output rows as text (see `output_text`).
fn text_of<L>(term: &Term<L>, block: &Block) -> String {
    let Some((first, last)) = block.output else {
        return String::new();
    };
    let start = Point::new(first, Column(0));
    let end = Point::new(last, term.grid().last_column());
    let raw = term.bounds_to_string(start, end);
    let mut lines: Vec<&str> = raw.split('\n').map(str::trim_end).collect();
    while lines.last() == Some(&"") {
        lines.pop();
    }
    lines.join("\n")
}

/// Rows under the viewport whose tags `visible` also reads: a block's prompt can be shown
/// while its tag (on the command row) is still just under the view.
const BELOW_VIEW: i32 = 8;

/// The blocks to draw, oldest first, in viewport rows (see `BlockView`). Reads column 0 of the viewport and `BELOW_VIEW` rows under it, plus, for the
/// `chosen` block only, the scrollback from it to the view. Nothing on the alternate screen.
///
/// Every walk is bounded by the view: a block's rows stop at the next tag found (of any state)
/// or one row past the view's bottom, which then means "continues below" (rows above the view
/// likewise stop one row above its top). So a frame's work is the viewport's, whatever forged
/// tags claim. A block whose command row is under the view shows no output rows.
pub fn visible<L>(term: &Term<L>, chosen: Option<&str>) -> Vec<BlockView> {
    if term.mode().contains(TermMode::ALT_SCREEN) {
        return Vec::new();
    }
    let grid = term.grid();
    let (top, bottom) = (grid.topmost_line(), grid.bottommost_line());
    let offset = grid.display_offset() as i32;
    let view_top = Line(-offset);
    let view_bottom = view_top + (grid.screen_lines() as i32 - 1);
    // One row past the view, where there is one.
    let below = (view_bottom + 1i32).min(bottom);
    let above = (view_top - 1i32).max(top);
    let last = (view_bottom + BELOW_VIEW).min(bottom);
    // Every tag in range (a prompt's bounds the block above it), plus the chosen block's.
    let mut tags: Vec<(Line, Tag)> = (view_top.0..=last.0)
        .map(Line)
        .filter_map(|row| Some((row, tag_at(grid, row)?)))
        .collect();
    let mut chosen_outside = None;
    if let Some(id) = chosen
        && !tags.iter().any(|(_, tag)| tag.id == id)
        && let Some(hit) = find_tag(grid, id).filter(|(_, tag)| tag.state != BlockState::Prompt)
    {
        chosen_outside = Some(hit.0);
        tags.push(hit);
        tags.sort_by_key(|(row, _)| *row);
    }
    let cursor = grid.cursor.point.line;
    let mut blocks = Vec::new();
    // The first row the next block may use: below the last tag and block seen (above the view,
    // one row past its top; the chosen block outside it, its own prompt as far as it goes).
    let mut floor = match chosen_outside {
        Some(row) if row < view_top => top,
        _ => above,
    };
    for (i, (row, tag)) in tags.iter().enumerate() {
        let row = *row;
        if tag.state == BlockState::Prompt {
            floor = row + 1i32;
            continue;
        }
        // The next tag's row and prompt lines.
        let next = match chosen_outside == Some(row) && row < view_top {
            // Above the view: the next tag between it and the view's bottom.
            true => next_tag_row(grid, row, below)
                .map(|r| (r, tag_at(grid, r).map_or(0, |t| t.prompt_lines))),
            false => tags.get(i + 1).map(|(r, t)| (*r, t.prompt_lines)),
        };
        let stop = next.map_or(below, |(r, next_p)| {
            stop_before(grid, tag, row, r, next_p).min(below)
        });
        let floor_here = match chosen_outside == Some(row) && row > last {
            // Under the range read: the rows between are unread, so its prompt goes no further
            // up than a `C` would look.
            true => floor.max(row - C_SCAN_ROWS as i32),
            false => floor,
        };
        let (b, cmd_end) = block(
            grid,
            row,
            tag.clone(),
            cursor,
            Bounds {
                floor: floor_here,
                stop,
            },
        );
        floor = (last_row(&b, cmd_end) + 1i32).max(above);
        blocks.push(BlockView {
            chosen: chosen == Some(b.id.as_str()),
            id: b.id,
            outcome: b.outcome,
            prompt: (b.prompt_top.0 + offset, cmd_end.0 + offset),
            cmd_row: b.cmd_row.0 + offset,
            cmd: b.cmd,
            output: b
                .output
                .map(|(first, last)| (first.0 + offset, last.0 + offset)),
        });
    }
    blocks
}

/// The rows a block's walks may cover: from `floor` down to `stop`, inclusive.
#[derive(Clone, Copy)]
struct Bounds {
    floor: Line,
    stop: Line,
}

/// The last row the block tagged `tag` on `row` may use, with the next tag on `next` (its
/// prompt `next_p` logical lines): the row above that tag; for a running command, the row above
/// that tag's prompt. A running command's output runs to the cursor, so one stranded without a
/// `D` would otherwise take the next block's prompt rows.
fn stop_before(grid: &Grid<Cell>, tag: &Tag, row: Line, next: Line, next_p: u8) -> Line {
    match tag.state {
        BlockState::Running => lines_up(grid, next, next_p.into(), row + 1i32) - 1i32,
        BlockState::Done | BlockState::Prompt => next - 1i32,
    }
}

/// The block tagged on `row`, and the last row of its command, within `bounds` (rows past them
/// are clamped to them).
fn block(grid: &Grid<Cell>, row: Line, tag: Tag, cursor: Line, bounds: Bounds) -> (Block, Line) {
    let Bounds { floor, stop } = bounds;
    let out_start = lines_down(grid, row, tag.cmd_lines.unwrap_or(1), stop);
    let cmd_end = (out_start - 1i32).min(stop).max(row);
    let (outcome, output) = match tag.state {
        // A running command's output so far ends on the cursor's row.
        BlockState::Running | BlockState::Prompt => {
            let end = cursor.min(stop);
            (
                Outcome::Running,
                (out_start <= end).then_some((out_start, end)),
            )
        }
        BlockState::Done => {
            let outcome = match tag.exit {
                Some(0) => Outcome::Ok,
                Some(x) => Outcome::Failed(x),
                None => Outcome::Unknown,
            };
            let output = match tag.out_lines {
                Some(o) if o > 0 && out_start <= stop => {
                    let last = lines_down(grid, out_start, o - 1, stop).min(stop);
                    Some((out_start, line_end(grid, last, stop)))
                }
                _ => None,
            };
            (outcome, output)
        }
    };
    let block = Block {
        id: tag.id,
        outcome,
        prompt_top: lines_up(grid, row, tag.prompt_lines.into(), floor),
        cmd_row: row,
        cmd_end,
        output,
        cmd: tag.cmd,
        t0: tag.t0,
        ms: tag.ms,
    };
    (block, cmd_end)
}

/// The id of the tag on `row` (none off the grid or untagged): M11ab's card cache checks its
/// newest card is still where it was (the scrollback cap moves every row when it rotates).
pub fn tag_id_at<L>(term: &Term<L>, row: Line) -> Option<String> {
    let grid = term.grid();
    if row < grid.topmost_line() || row > grid.bottommost_line() {
        return None;
    }
    tag_at(grid, row).map(|t| t.id)
}

/// The tag on column 0 of `row`, if any.
fn tag_at(grid: &Grid<Cell>, row: Line) -> Option<Tag> {
    decode(&grid[row][Column(0)].hyperlink()?)
}

fn write_tag<L>(term: &mut Term<L>, row: Line, tag: &Tag) {
    term.grid_mut()[row][Column(0)].set_hyperlink(Some(encode(tag)));
}

/// `term` resized to `dims`. A width change at a live prompt of a shell that redraws it (any A
/// but one saying `redraw=0`, kitty's rule) empties the prompt first, from its first row
/// to the screen's bottom (text, colours and soft wraps): reflowing it would move the cursor off
/// the prompt's first row (a right prompt reaching the last column wraps), and zsh, which
/// redraws from where it thinks the prompt starts, left a copy of it behind on every step of a
/// resize (your report, 2026-11-20; Powerlevel10k's "horrific mess when resizing"). Blank rows
/// don't reflow, so the cursor keeps its distance from the prompt's start, and the shell's
/// redraw lands on it. kitty and Ghostty do the same. Every Term that resizes goes through
/// here (the local terminal, a window's replica and the background service's session), so a
/// replica stays the daemon's copy.
pub fn resize<L: EventListener>(term: &mut Term<L>, tagger: &mut Tagger, dims: TermDims) {
    let mut emptied = None;
    // The live prompt's top: from its tag, or, when an earlier width change emptied it (tag
    // and all) and the shell hasn't redrawn it yet, where that one left it: emptied again,
    // those rows never reflow, so the spot stays true for the redraw.
    let top = (dims.columns() != term.columns())
        .then(|| {
            tagger
                .redrawn_prompt_top(term.grid())
                .or_else(|| tagger.emptied_top(term.grid()))
        })
        .flatten();
    if let Some(top) = top {
        let blank = Cell::default();
        let bottom = term.grid().bottommost_line();
        let above = term.grid().cursor.point.line.0 - top.0;
        let grid = term.grid_mut();
        for line in top.0..=bottom.0 {
            grid[Line(line)].reset(&blank);
        }
        emptied = Some(above);
    } else if dims.columns() != term.columns() {
        // A width change with no live prompt to keep: nothing is remembered past it.
        tagger.emptied = None;
    }
    term.resize(dims);
    // Blank rows don't reflow, so the cursor keeps its distance below the emptied top.
    if let Some(above) = emptied {
        let grid = term.grid();
        let top = i64::from(grid.cursor.point.line.0 - above);
        tagger.emptied = Some(top + grid.history_size() as i64);
    }
}

/// The tag whose id is `id`, anywhere in the grid (column 0 of every row; only the matching
/// one is decoded).
fn find_tag(grid: &Grid<Cell>, id: &str) -> Option<(Line, Tag)> {
    (grid.topmost_line().0..=grid.bottommost_line().0)
        .map(Line)
        .find_map(|row| {
            let link = grid[row][Column(0)].hyperlink()?;
            if link.id() != id {
                return None;
            }
            Some((row, decode(&link)?))
        })
}

/// The row of the first tag below `row`, looking no further than `last`.
fn next_tag_row(grid: &Grid<Cell>, row: Line, last: Line) -> Option<Line> {
    (row.0 + 1..=last.0)
        .map(Line)
        .find(|&r| tag_at(grid, r).is_some())
}

/// The nearest tag at or above `from`, looking at most `rows` rows (and not past the top).
fn nearest_tag(grid: &Grid<Cell>, from: Line, rows: usize) -> Option<(Line, Tag)> {
    let lowest = (from.0 - rows as i32 + 1).max(grid.topmost_line().0);
    (lowest..=from.0)
        .rev()
        .map(Line)
        .find_map(|row| Some((row, tag_at(grid, row)?)))
}

/// `row` soft-wraps into the row below it.
fn wraps(grid: &Grid<Cell>, row: Line) -> bool {
    grid[row][grid.last_column()]
        .flags
        .contains(Flags::WRAPLINE)
}

/// The first row of the logical line `row` is in.
fn line_start(grid: &Grid<Cell>, mut row: Line) -> Line {
    while row > grid.topmost_line() && wraps(grid, row - 1) {
        row -= 1;
    }
    row
}

/// The last row of the logical line `row` is in, going no lower than `stop` (or the grid's
/// bottom).
fn line_end(grid: &Grid<Cell>, mut row: Line, stop: Line) -> Line {
    let stop = stop.min(grid.bottommost_line());
    while row < stop && wraps(grid, row) {
        row += 1;
    }
    row
}

/// The first row `n` logical lines below the one at `row`; one past `stop` (or past the grid)
/// when that runs further.
fn lines_down(grid: &Grid<Cell>, mut row: Line, n: u32, stop: Line) -> Line {
    let stop = stop.min(grid.bottommost_line());
    for _ in 0..n {
        if row > stop {
            break;
        }
        row = line_end(grid, row, stop) + 1;
    }
    row
}

/// The first row `n` logical lines above the one at `row`, going no higher than `floor` (or
/// the grid's top).
fn lines_up(grid: &Grid<Cell>, mut row: Line, n: u32, floor: Line) -> Line {
    let floor = floor.max(grid.topmost_line());
    for _ in 0..n {
        if row <= floor {
            break;
        }
        row = (row - 1i32).max(floor);
        while row > floor && wraps(grid, row - 1i32) {
            row -= 1;
        }
    }
    row
}

/// Logical lines in the rows `from..to`, the first counted wherever it starts.
fn count_lines(grid: &Grid<Cell>, from: Line, to: Line) -> u32 {
    if from >= to {
        return 0;
    }
    let starts = (from.0 + 1..to.0)
        .filter(|&l| !wraps(grid, Line(l - 1)))
        .count();
    1 + starts as u32
}

#[cfg(test)]
#[path = "blocks_tests.rs"]
mod tests;
