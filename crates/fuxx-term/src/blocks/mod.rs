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
use std::time::{Instant, UNIX_EPOCH};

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

mod drag;
mod model;
mod parse;

pub use drag::*;
pub use model::*;
pub use parse::*;

#[cfg(test)]
mod tests;
