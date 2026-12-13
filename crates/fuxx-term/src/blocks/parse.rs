//! Tagging blocks as output arrives (Arch 2b split): the shell's marks turned into tags written
//! into the grid (`Tagger`, `advance`), and the tags kept right across a resize.

use super::*;

/// What the tagger knows of the shell between marks (note 63, Settled 4). `C` and `D` work
/// from scans of the grid, never from this alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ShellState {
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
pub(super) enum Seq {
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
    pub(super) state: ShellState,
    /// The next id's number. The first is random (see `Tagger::new`), so two taggers' ids
    /// don't collide in practice (a window's replica and the background service's session)
    /// and a program can't guess them.
    pub(super) next_id: u64,
    /// The first id's number: this tagger issued `first_id..next_id` (see `issued`).
    pub(super) first_id: u64,
    /// The last D, with the tagger `Unknown`, found no running tag to finish. Another D before
    /// any A, B or C is skipped without scanning, so a storm of D marks (hostile output) costs
    /// nothing.
    pub(super) d_missed: bool,
    /// Where a width change emptied the live prompt (`resize`): its first row, counted from
    /// the top of the scrollback so a scroll doesn't move it. The shell's next A finds the
    /// prompt there; see `PromptStart`.
    pub(super) emptied: Option<i64>,
}

impl Default for Tagger {
    fn default() -> Self {
        Self::new()
    }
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

    pub(super) fn fresh_id(&mut self) -> String {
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

    #[allow(
        clippy::too_many_lines,
        reason = "moved as is in Arch 2b; splitting it is a logic change, not part of the move"
    )]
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
pub(super) fn advance_part<L: EventListener>(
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
