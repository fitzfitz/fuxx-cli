//! One live terminal: an `alacritty_terminal::Term` holding its screen, fed by one of two
//! backends. No GPUI here: the view talks to it through `TerminalCore` (cheap to clone, every
//! field is an `Arc`) and an event channel.
//! - Local: a PTY child of this process, its output parsed by a parser thread.
//! - Daemon (M10a, study §2.3.2): a replica of a session the background daemon owns. It starts
//!   from the daemon's `Snapshot` and is fed its numbered `Output` and `Resized` frames, so it
//!   ends up in the daemon's state. A gap in the numbers, or a `Resync`, re-attaches for a fresh
//!   snapshot. Input and resizes go to the daemon through a per-terminal pump thread, so the UI
//!   never waits on the socket. The daemon answers terminal queries and works out status, title
//!   and exit; the replica's own query, title and bell events are dropped.
//!
//! Either way the bytes go through `blocks::advance`, which writes the command-block tags of a
//! shell's OSC 133 marks into the grid (M11l), as the background service does for its own Term.
//! The marks it returns (M11q) go out as `TermEvent::Command`, in order and ahead of the batch's
//! `Output`, past the one-wake-per-batch gate: only a command's short form is in one, and a
//! reattach snapshot sends `CommandMark::Unknown` instead (what runs is unknown until the next mark).

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Boundary, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::{Config, Term, TermMode};
use alacritty_terminal::vte::ansi::{CursorShape, CursorStyle, Processor, Rgb, StdSyncHandler};
use futures::channel::mpsc::UnboundedSender;
use portable_pty::CommandBuilder;

use crate::blocks::{self, Block, Tagger};
use crate::colors;
use crate::command_name::CommandMark;
use crate::daemon_client::{DaemonClient, SessionStream};
use crate::detector::{CwdReport, CwdReports, OscDetector};
use crate::grid::{self, GridSnapshot};
use crate::links::{Link, LinkFinder, PathFinder};
use crate::pty::{self, Pty};
use crate::shell_marks::MarkScanner;
use crate::status::Status;
use crate::term_colors::TermColors;
use crate::term_dims::{CellPx, TermDims};
use fuxx_wire::daemon::{Frame, SetMeta};

mod io;
mod replica;
mod screen;

pub use io::PumpQueue;
use io::*;
use replica::*;

/// Every terminal's default cursor style: "no program has chosen a shape". Programs can't ask
/// for a hollow block (`ESC [ n q` gives block, underline or bar), so a Term reporting this
/// shape has not been told one (or was reset with `ESC [ 0 q`), and the window draws the
/// `cursor-style` setting in its place (M11f). A program's `ESC [ ? 12 l` (curses' "cursor
/// normal") can clear its `blinking`; the shape still says "not chosen".
pub const CURSOR_UNSET: CursorStyle = CursorStyle {
    shape: CursorShape::HollowBlock,
    blinking: true,
};

/// The config every Term fuxx makes starts from, the window's and the background service's
/// alike (so a snapshot rebuilds the same): alacritty's defaults with `CURSOR_UNSET` as the
/// default cursor style.
pub fn term_config() -> Config {
    Config {
        default_cursor_style: CURSOR_UNSET,
        ..Config::default()
    }
}

/// The reply a terminal query wants written back to the child, if `event` is one: `PtyWrite`
/// (DA, DSR/CPR, ...) as is, `ColorRequest` (OSC 4/10/11/12) with `color(index)`, and
/// `TextAreaSizeRequest` (`CSI 14 t`) with `size`. Without a reply, programs that ask (shells,
/// vim, Claude Code) hang waiting.
pub fn query_reply(
    event: &Event,
    color: impl FnOnce(usize) -> Rgb,
    size: WindowSize,
) -> Option<String> {
    match event {
        Event::PtyWrite(text) => Some(text.clone()),
        Event::ColorRequest(index, format) => Some(format(color(*index))),
        Event::TextAreaSizeRequest(format) => Some(format(size)),
        _ => None,
    }
}

/// What `CSI 14 t` reports for a terminal of `dims` cells of `cell` pixels.
pub fn window_size(dims: TermDims, cell: CellPx) -> WindowSize {
    WindowSize {
        num_lines: dims.rows as u16,
        num_cols: dims.cols as u16,
        cell_width: cell.width,
        cell_height: cell.height,
    }
}

/// Everything the UI needs to hear about, in order.
#[derive(Debug)]
pub enum TermEvent {
    /// Something the `Term` raised while parsing (query replies, title, bell, ...).
    Term(Event),
    /// New output was parsed into the screen: redraw. `notifications` = OSC 9 / 99 / 777
    /// notifications in it.
    Output { notifications: usize },
    /// The child closed the PTY (it exited). `code`: its exit code, `None` when it couldn't be
    /// read (or a version-1 daemon, which doesn't send it). A child killed by a signal reads as
    /// 1 (portable-pty's rule).
    Exited { code: Option<u32> },
    /// Daemon backend: the daemon's status for this session changed.
    Status(Status),
    /// The OSC 133 marks the parser applied, reduced to the short form (M11q); never gated.
    Command(CommandMark),
    /// Daemon backend: the connection to the daemon is gone. Not an exit: the session may
    /// still run there.
    DaemonLost,
}

/// Receives `Term` events. It runs *inside* `Processor::advance` while the Term lock is held,
/// so it must never lock the Term: it only forwards into the channel.
#[derive(Clone)]
pub struct Listener {
    events: UnboundedSender<TermEvent>,
    /// A daemon replica's: the daemon answers queries and reports title and bell, so the
    /// replica's own are dropped (answering them here would answer twice).
    replica: bool,
}

impl EventListener for Listener {
    fn send_event(&self, event: Event) {
        let daemons = matches!(
            event,
            Event::PtyWrite(_)
                | Event::ColorRequest(..)
                | Event::TextAreaSizeRequest(_)
                | Event::Title(_)
                | Event::ResetTitle
                | Event::Bell
        );
        if !(self.replica && daemons) {
            let _ = self.events.unbounded_send(TermEvent::Term(event));
        }
    }
}

/// The parser lives next to the Term under one lock so a stuck synchronized update can be
/// flushed from outside the parser thread (see `flush_stale_sync`).
struct Shared {
    term: Term<Listener>,
    processor: Processor<StdSyncHandler>,
    /// When the program first printed (not a snapshot, not `show_local`'s text).
    first_output: Option<Instant>,
    /// The screen clears so far: the cursor doesn't glide over a cleared screen (M11f).
    clears: ClearCounter,
    /// Writes the command-block tags (M11l); fresh with each snapshot a replica takes.
    tagger: Tagger,
    /// Finds the OSC 133 marks in the output, also when one is split over two reads.
    marks: MarkScanner,
}

/// Counts the screen clears in a terminal's output (`ESC [ 2 J`, `ESC [ 3 J`, `ESC c`), also
/// when one is split over two reads. A fresh screen from a snapshot counts too (`bump`).
#[derive(Default)]
struct ClearCounter {
    count: u64,
    /// How much of a clear the bytes so far end with: 1 after ESC, 2 after `ESC [`, 3 after
    /// `ESC [ 2` or `ESC [ 3`.
    state: u8,
}

impl ClearCounter {
    fn feed(&mut self, bytes: &[u8]) {
        let mut i = 0;
        while i < bytes.len() {
            if self.at_rest() {
                match memchr::memchr(0x1b, &bytes[i..]) {
                    Some(skip) => i += skip,
                    None => break,
                }
            }
            let b = bytes[i];
            i += 1;
            self.state = match (self.state, b) {
                (_, 0x1b) => 1,
                (1, b'[') => 2,
                (2, b'2' | b'3') => 3,
                (1, b'c') | (3, b'J') => {
                    self.count += 1;
                    0
                }
                _ => 0,
            };
        }
    }

    /// Nothing of a clear partly matched: a byte that is not ESC changes nothing.
    fn at_rest(&self) -> bool {
        self.state == 0
    }

    fn bump(&mut self) {
        self.count += 1;
        self.state = 0;
    }
}

/// Decides which batches tell the UI about themselves (M11n). The UI redraws the whole screen
/// on any `Output`, so while one it hasn't handled yet is on its way, another plain one adds
/// nothing: the redraw it asks for reads the Term after the batches parsed so far.
/// - A batch with notifications always sends its own `Output` with its own count: the agent
///   state and the notification ring hear every one.
/// - A plain batch sends `Output { notifications: 0 }` only if no plain one is pending, and
///   makes it pending until the UI says it has heard it (`seen`).
///
/// Why no frame is ever left stale: the view calls `seen` when it starts handling an `Output`,
/// then renders, taking the Term lock. A batch parsed (lock released) before that render is in
/// it. A batch whose `after_batch` found `pending` set ran before `seen` cleared it, so its
/// parse finished before the render's lock. A batch whose `after_batch` runs after `seen`
/// finds `pending` clear and sends.
#[derive(Default)]
pub(crate) struct OutputGate {
    pending: AtomicBool,
}

impl OutputGate {
    /// The event to send for a batch just parsed with `notifications` in it, if any.
    pub(crate) fn after_batch(&self, notifications: usize) -> Option<TermEvent> {
        if notifications > 0 {
            return Some(TermEvent::Output { notifications });
        }
        // Mark it pending; send only if it wasn't.
        (!self.pending.swap(true, Ordering::AcqRel))
            .then_some(TermEvent::Output { notifications: 0 })
    }

    /// The UI has heard the last `Output`: the next batch sends one.
    pub(crate) fn seen(&self) {
        self.pending.store(false, Ordering::Release);
    }
}

#[derive(Clone)]
pub struct TerminalCore {
    shared: Arc<FairMutex<Shared>>,
    backend: Backend,
    /// The size last asked for (Daemon: the replica takes it when the daemon's `Resized`
    /// arrives).
    dims: Arc<Mutex<(TermDims, CellPx)>>,
    /// Built once: compiling the URL regex is not free.
    links: Arc<Mutex<LinkFinder>>,
    /// File paths in the output (batch 3, chore 6: ⌘-click opens them in a file tab).
    paths: Arc<Mutex<PathFinder>>,
    /// Shared by every clone, so a theme change reaches them all.
    theme: Arc<Mutex<TermColors>>,
    /// The working folder the program last reported (OSC 7) and the host it named, kept by
    /// the thread that reads its output.
    cwd: Arc<CwdCell>,
}

/// The working folder the program last reported (OSC 7), kept by the thread that reads its
/// output, and how many times it changed (a report of the same folder isn't a change).
#[derive(Default)]
pub struct CwdCell {
    report: Mutex<Option<CwdReport>>,
    changes: AtomicU64,
}

impl CwdCell {
    fn store(&self, dir: CwdReport) {
        let mut report = self.report.lock().unwrap();
        if report.as_ref() != Some(&dir) {
            *report = Some(dir);
            self.changes.fetch_add(1, Ordering::Release);
        }
    }

    fn get(&self) -> Option<CwdReport> {
        self.report.lock().unwrap().clone()
    }

    fn changes(&self) -> u64 {
        self.changes.load(Ordering::Acquire)
    }
}

impl TerminalCore {
    /// The working folder the program last reported (OSC 7), if it ever did.
    pub fn reported_cwd(&self) -> Option<CwdReport> {
        self.cwd.get()
    }

    /// How many times the reported folder has changed: a cheap way to hear of a `cd` (the
    /// sidebar looks the row up again at once, 2026-11-11).
    pub fn cwd_changes(&self) -> u64 {
        self.cwd.changes()
    }

    /// Local: the child's process id. Daemon: none (the background service runs it).
    pub fn pid(&self) -> Option<u32> {
        match &self.backend {
            Backend::Local { pid, .. } => *pid,
            Backend::Daemon(_) => None,
        }
    }

    /// When the program first printed: its own bytes (a daemon session's after the first
    /// snapshot), not text from `show_local`. `None` until then.
    pub fn first_output(&self) -> Option<Instant> {
        self.shared.lock().first_output
    }

    pub fn dims(&self) -> TermDims {
        self.dims.lock().unwrap().0
    }

    /// Cell counts and cell pixel size from the last resize, for `CSI 14 t` replies.
    pub fn window_size(&self) -> WindowSize {
        let (dims, cell) = *self.dims.lock().unwrap();
        window_size(dims, cell)
    }

    /// The reply a terminal query (`PtyWrite`, `ColorRequest`, `TextAreaSizeRequest`) wants
    /// written back to the child; `None` for any other event.
    pub fn query_reply(&self, event: &Event) -> Option<String> {
        query_reply(event, |index| self.color(index), self.window_size())
    }

    pub fn mode(&self) -> TermMode {
        *self.shared.lock().term.mode()
    }

    pub fn theme(&self) -> TermColors {
        *self.theme.lock().unwrap()
    }

    pub fn set_theme(&self, theme: TermColors) {
        *self.theme.lock().unwrap() = theme;
        if let Backend::Daemon(link) = &self.backend {
            link.send(Command::SetTheme(theme));
        }
    }

    /// Color for an OSC 4/10/11/12 query reply.
    pub fn color(&self, index: usize) -> Rgb {
        let theme = self.theme();
        colors::resolve_index(index, self.shared.lock().term.colors(), &theme)
    }
}

#[cfg(test)]
#[path = "clear_bytewise_tests.rs"]
mod clear_bytewise;

#[cfg(test)]
#[path = "clear_equivalence_tests.rs"]
mod clear_equivalence;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod daemon_tests;
