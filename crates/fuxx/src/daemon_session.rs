//! M10a: one terminal session owned by the background daemon (study §2.3.2–§2.3.4). No GPUI.
//!
//! A session owns the child's PTY, the authoritative `Term` and its parser, the notification
//! detector and the status tracker. Everything that changes the Term happens under one lock,
//! together with numbering it and queueing it to subscribers (the ordering invariant, §2.3.3):
//! - the parser thread: `Term.advance`, `seq += 1`, queue `Output{seq}`;
//! - `resize`: `Term.resize`, `seq += 1`, queue `Resized{seq}`, then resize the PTY;
//! - `attach`: encode a snapshot at the current `seq` and register the subscriber.
//!
//! So a snapshot at seq N plus the frames from N+1 rebuild the Term with no gap or overlap.
//! `Status`, `Title`, `Bell`, `ExitCode` and `Exited` go into the same queues, unnumbered.
//!
//! Query replies (DA, DSR/CPR, OSC 4/10/11/12 colours, `CSI 14 t`) are answered here, with no
//! client needed: colours from the last `set_theme` (the default theme until then), the text
//! area size from the last cell px, with `terminal::query_reply`, the rule the GUI's Local
//! backend uses too (as it uses `pty::spawn_reader` / `spawn_writer`).

use std::collections::{BTreeMap, VecDeque};
use std::ffi::OsString;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, RecvError, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::Term;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use portable_pty::CommandBuilder;

use crate::blocks::{self, Tagger};
use crate::colors;
use crate::command_name::{Change, CommandMark, CommandRun, Finished};
use crate::detector::OscDetector;
use crate::grid::{self, TextScope};
use crate::pty::{self, Pty};
use crate::shell_marks::MarkScanner;
use crate::status::{Status, StatusTracker, TAIL_LINES};
use crate::term_colors::TermColors;
use crate::term_dims::{CellPx, TermDims};
use crate::terminal::{query_reply, term_config, window_size};
use crate::vt_snapshot;
use fuxx_wire::daemon::{
    self as mux_proto, Dims, Frame, MAX_FRAME, SessionInfo, SetMeta, Snapshot,
};

/// Frames a subscriber may have queued before it is cut off with `Resync`.
#[allow(dead_code)] // used by the daemon from M10a Task 4
pub const QUEUE_CAPACITY: usize = 1024;
/// Output bytes a subscriber may have queued before it is cut off with `Resync`, whichever
/// cap comes first. Frames carry up to `pty::BATCH_MAX` (64 KiB), so the frame cap alone would
/// allow 64 MiB; this keeps the bound the frame cap gave before, when macOS returned about
/// 1 KiB per PTY read (1024 frames × about 1 KiB ≈ 1 MiB).
pub const QUEUE_BYTES: usize = 1 << 20;
/// Room left in a `Snapshot` frame for its binary header and JSON metadata (title excluded).
const SNAPSHOT_HEADROOM: usize = 64 * 1024;
/// Largest terminal a session takes, so even a snapshot with no history fits in a frame.
pub const MAX_COLS: usize = 1000;
pub const MAX_ROWS: usize = 500;
/// Longest unfinished escape sequence carried into a snapshot.
const TAIL_LIMIT: usize = 4096;

/// `dims` within `MAX_COLS` x `MAX_ROWS`.
fn clamp(dims: TermDims) -> TermDims {
    TermDims {
        cols: dims.cols.min(MAX_COLS),
        rows: dims.rows.min(MAX_ROWS),
    }
}

/// Where the output stream is, as the parser (vte) sees it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Seq {
    #[default]
    Ground,
    /// After ESC.
    Escape,
    /// After ESC and an intermediate byte (`ESC ( B`).
    EscIntermediate,
    /// After `ESC [`.
    Csi,
    /// After `ESC ]`, until BEL or ESC.
    Osc,
    /// DCS, SOS, PM or APC: until ESC.
    Str,
}

/// The raw bytes since the output stream was last between sequences: an unfinished escape
/// sequence or UTF-8 character. The parser has taken them in but not acted on them yet, so a
/// snapshot carries them at its end and a new replica's parser ends up in the same state.
///
/// Control characters inside ESC/CSI sequences are left out: the parser runs them straight
/// away, so they are already in the snapshot. An unfinished sequence longer than `TAIL_LIMIT`
/// is dropped and the scanner starts over (a replica attached during it shows the rest as text).
#[derive(Default)]
struct SequenceTail {
    seq: Seq,
    /// Continuation bytes still expected for a UTF-8 character.
    utf8_left: u8,
    tail: Vec<u8>,
}

impl SequenceTail {
    fn feed(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.byte(b);
        }
    }

    fn bytes(&self) -> &[u8] {
        &self.tail
    }

    fn byte(&mut self, b: u8) {
        match b {
            // CAN and SUB abort any sequence.
            0x18 | 0x1a => return self.reset(),
            // ESC starts a new one (and ends an OSC or DCS).
            0x1b => {
                self.reset();
                return self.enter(Seq::Escape, b);
            }
            _ => {}
        }
        match self.seq {
            Seq::Ground => self.utf8(b),
            // Executed (C0) or ignored (DEL) on the spot: not replayed.
            Seq::Escape | Seq::EscIntermediate | Seq::Csi if b < 0x20 || b == 0x7f => {}
            Seq::Escape => match b {
                b'[' => self.enter(Seq::Csi, b),
                b']' => self.enter(Seq::Osc, b),
                b'P' | b'X' | b'^' | b'_' => self.enter(Seq::Str, b),
                0x20..=0x2f => self.enter(Seq::EscIntermediate, b),
                0x30..=0x7e => self.reset(), // dispatched
                _ => self.tail.push(b),
            },
            Seq::EscIntermediate => match b {
                0x30..=0x7e => self.reset(),
                _ => self.tail.push(b),
            },
            Seq::Csi => match b {
                0x40..=0x7e => self.reset(), // the final byte
                _ => self.tail.push(b),
            },
            Seq::Osc if b == 0x07 => self.reset(),
            Seq::Osc | Seq::Str => self.tail.push(b),
        }
        if self.tail.len() > TAIL_LIMIT {
            self.reset();
        }
    }

    fn utf8(&mut self, b: u8) {
        if self.utf8_left > 0 {
            if (0x80..=0xbf).contains(&b) {
                self.tail.push(b);
                self.utf8_left -= 1;
                if self.utf8_left == 0 {
                    self.tail.clear();
                }
                return;
            }
            self.reset(); // broken: the parser already gave up on it; `b` starts afresh
        }
        self.utf8_left = match b {
            0xc2..=0xdf => 1,
            0xe0..=0xef => 2,
            0xf0..=0xf4 => 3,
            _ => return,
        };
        self.tail.push(b);
    }

    fn enter(&mut self, seq: Seq, b: u8) {
        self.seq = seq;
        self.tail.push(b);
    }

    fn reset(&mut self) {
        self.seq = Seq::Ground;
        self.utf8_left = 0;
        self.tail.clear();
    }
}

/// What a session is started with (`mux_proto::Create`, in the daemon's types).
#[allow(dead_code)] // used by the daemon from M10a Task 4
#[derive(Debug, Clone)]
pub struct CreateSpec {
    /// The program and its arguments; `None` runs the login shell from `env`'s `SHELL`.
    pub program: Option<Vec<String>>,
    /// Starting folder; `None` = `env`'s `HOME`.
    pub cwd: Option<PathBuf>,
    /// Typed into the child right after it starts, with Enter.
    pub startup: Option<String>,
    /// The child's whole environment (the GUI's, §2.3.7): the daemon's own is never used.
    pub env: BTreeMap<String, String>,
    pub dims: TermDims,
    pub cell: CellPx,
    pub name: Option<String>,
    pub project: Option<String>,
    pub preset: Option<String>,
}

impl From<mux_proto::Create> for CreateSpec {
    fn from(c: mux_proto::Create) -> Self {
        // A `Create`'s `startup` is for the login shell: with a program it is ignored.
        let startup = c.startup.filter(|_| c.program.is_none());
        CreateSpec {
            program: c.program,
            cwd: c.cwd.map(PathBuf::from),
            startup,
            env: c.env,
            dims: TermDims {
                cols: c.dims.cols.into(),
                rows: c.dims.rows.into(),
            },
            cell: CellPx {
                width: c.cell_px.w,
                height: c.cell_px.h,
            },
            name: c.name,
            project: c.project,
            preset: c.preset,
        }
    }
}

impl CreateSpec {
    fn command(&self) -> CommandBuilder {
        let mut cmd = match &self.program {
            Some(argv) => CommandBuilder::from_argv(argv.iter().map(OsString::from).collect()),
            None => CommandBuilder::new_default_prog(),
        };
        // portable-pty starts from a copy of our own environment: replace it with the GUI's.
        cmd.env_clear();
        for (key, value) in &self.env {
            cmd.env(key, value);
        }
        // As `pty::command`: our TERM, whatever the GUI was started from.
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        match (&self.cwd, self.env.get("HOME")) {
            (Some(dir), _) => cmd.cwd(dir),
            (None, Some(home)) => cmd.cwd(home),
            (None, None) => {}
        }
        cmd
    }
}

/// The sending half of one client's queue for one session: bounded, and never blocks.
pub struct Subscriber {
    id: u64,
    queue: Arc<Queue>,
}

/// The receiving half: the client sends the attach snapshot first, then these frames in order.
/// It ends (`Disconnected`) once the session lets go: after `detach`, after a `Resync`, or when
/// the session is dropped.
pub struct FrameReceiver {
    queue: Arc<Queue>,
}

struct Queue {
    capacity: usize,
    inner: Mutex<QueueInner>,
    ready: Condvar,
}

#[derive(Default)]
struct QueueInner {
    frames: VecDeque<Frame>,
    /// Output bytes in `frames` (see `QUEUE_BYTES`).
    bytes: usize,
    /// The session let go of this subscriber: nothing more will come.
    closed: bool,
    /// The receiver was dropped: the session should let go.
    receiver_gone: bool,
}

impl Queue {
    fn lock(&self) -> MutexGuard<'_, QueueInner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl QueueInner {
    fn pop(&mut self) -> Option<Frame> {
        let frame = self.frames.pop_front()?;
        self.bytes -= output_len(&frame);
        Some(frame)
    }
}

/// The output bytes `frame` carries, which is what `QUEUE_BYTES` counts.
fn output_len(frame: &Frame) -> usize {
    match frame {
        Frame::Output { bytes, .. } => bytes.len(),
        _ => 0,
    }
}

/// A subscriber queue holding at most `capacity` frames and `QUEUE_BYTES` of output, identified
/// by `id` (unique per session; attaching again with the same id replaces the old one).
#[allow(dead_code)] // used by the daemon from M10a Task 4
pub fn subscriber(id: u64, capacity: usize) -> (Subscriber, FrameReceiver) {
    let queue = Arc::new(Queue {
        capacity: capacity.max(1),
        inner: Mutex::default(),
        ready: Condvar::new(),
    });
    (
        Subscriber {
            id,
            queue: queue.clone(),
        },
        FrameReceiver { queue },
    )
}

impl Subscriber {
    #[allow(dead_code)] // used by the daemon from M10a Task 4
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Queue `frame`. False when this subscriber is done: its receiver is gone, or the queue was
    /// full (`QUEUE_CAPACITY` frames or `QUEUE_BYTES` of output, whichever first), in which
    /// case the backlog was dropped and replaced by `Resync{session}` (the client re-attaches
    /// for a fresh snapshot, so memory stays bounded and a flood skips frames).
    fn push(&self, frame: Frame, session: u64) -> bool {
        let mut q = self.queue.lock();
        if q.receiver_gone {
            return false;
        }
        let len = output_len(&frame);
        let keep = q.frames.len() < self.queue.capacity && q.bytes + len <= QUEUE_BYTES;
        if keep {
            q.bytes += len;
            q.frames.push_back(frame);
        } else {
            q.frames.clear();
            q.bytes = 0;
            q.frames.push_back(Frame::Resync { id: session });
        }
        self.queue.ready.notify_all();
        keep
    }
}

impl Drop for Subscriber {
    fn drop(&mut self) {
        self.queue.lock().closed = true;
        self.queue.ready.notify_all();
    }
}

#[allow(dead_code)] // used by the daemon from M10a Task 4
impl FrameReceiver {
    pub fn recv(&self) -> Result<Frame, RecvError> {
        let mut q = self.queue.lock();
        loop {
            if let Some(frame) = q.pop() {
                return Ok(frame);
            }
            if q.closed {
                return Err(RecvError);
            }
            q = self
                .queue
                .ready
                .wait(q)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    pub fn recv_timeout(&self, timeout: Duration) -> Result<Frame, RecvTimeoutError> {
        let Some(deadline) = Instant::now().checked_add(timeout) else {
            return self.recv().map_err(|_| RecvTimeoutError::Disconnected);
        };
        let mut q = self.queue.lock();
        loop {
            if let Some(frame) = q.pop() {
                return Ok(frame);
            }
            if q.closed {
                return Err(RecvTimeoutError::Disconnected);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(RecvTimeoutError::Timeout);
            }
            q = self
                .queue
                .ready
                .wait_timeout(q, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    pub fn try_recv(&self) -> Result<Frame, TryRecvError> {
        let mut q = self.queue.lock();
        match q.pop() {
            Some(frame) => Ok(frame),
            None if q.closed => Err(TryRecvError::Disconnected),
            None => Err(TryRecvError::Empty),
        }
    }
}

impl Drop for FrameReceiver {
    fn drop(&mut self) {
        self.queue.lock().receiver_gone = true;
    }
}

/// Collects the Term's events. It runs inside `Processor::advance` with the session lock held,
/// so it only queues; the lock holder handles them right after (`State::handle_events`).
struct Listener(Sender<Event>);

impl EventListener for Listener {
    fn send_event(&self, event: Event) {
        let _ = self.0.send(event);
    }
}

/// Metadata kept for `List` and set by `SetMeta`.
#[derive(Default)]
struct Meta {
    name: Option<String>,
    project: Option<String>,
    preset: Option<String>,
    note: Option<String>,
    progress: Option<mux_proto::Progress>,
}

/// Everything behind the session lock.
struct State {
    id: u64,
    term: Term<Listener>,
    processor: Processor<StdSyncHandler>,
    /// Writes the command-block tags (M11l), as a window's replica does with the same bytes;
    /// snapshots carry them.
    tagger: Tagger,
    /// Finds the OSC 133 marks in the output, also when one is split over two reads.
    marks: MarkScanner,
    /// What the Term raised (titles, bells, queries), drained by `handle_events`.
    events: mpsc::Receiver<Event>,
    /// Number of the last Output or Resized frame.
    seq: u64,
    subscribers: Vec<Subscriber>,
    tracker: StatusTracker,
    /// The command running at the shell prompt (short form only), from the OSC 133 marks.
    run: CommandRun,
    /// How the last command ended, while the status it settled is still Done: taken once for the
    /// banner. Any other status clears it.
    ended: Option<Finished>,
    status: Status,
    title: Option<String>,
    theme: TermColors,
    dims: TermDims,
    cell: CellPx,
    meta: Meta,
    alive: bool,
    /// The child's exit code, once it has exited by itself and it could be read.
    exit_code: Option<u32>,
    /// Unix seconds.
    created_at: u64,
    /// `None` once closed; dropping it kills the child.
    pty: Option<Pty>,
    /// To the writer thread: client input and query replies. `None` once closed.
    to_child: Option<Sender<Vec<u8>>>,
    /// Bytes sent to the writer thread and not yet written.
    backlog: Arc<AtomicUsize>,
    /// Bytes of an unfinished sequence, appended to snapshots.
    tail: SequenceTail,
}

impl State {
    /// Queue `frame` to every subscriber, letting go of those that are gone or overflowed.
    fn broadcast(&mut self, frame: Frame) {
        let id = self.id;
        self.subscribers.retain(|s| s.push(frame.clone(), id));
    }

    /// Output from the child: parse it, number it, queue it, then act on what it raised.
    fn output(&mut self, bytes: &[u8], notifications: usize, now: Instant) {
        if !self.alive {
            return; // closed: what the dying child still wrote goes nowhere
        }
        let marks = blocks::advance(
            &mut self.processor,
            &mut self.term,
            &mut self.tagger,
            &mut self.marks,
            bytes,
        );
        self.tail.feed(bytes);
        self.seq += 1;
        self.broadcast(Frame::Output {
            id: self.id,
            seq: self.seq,
            notifications: u32::try_from(notifications).unwrap_or(u32::MAX),
            bytes: bytes.to_vec(),
        });
        self.handle_events(now);
        for mark in marks {
            self.on_mark(mark, now);
        }
        if let Some(status) = self.tracker.on_output(now, notifications) {
            self.set_status(status);
        }
    }

    /// A shell mark: what runs now, and the status it settles. An end mark that settles Done
    /// keeps how the command ended, for the banner.
    fn on_mark(&mut self, mark: CommandMark, now: Instant) {
        let status = match self.run.on_mark(mark, now) {
            Some(Change::Started(_)) => self.tracker.on_command_start(now),
            Some(Change::Ended(fin)) => {
                let status = self.tracker.on_command_end(now, fin.ran);
                if status == Some(Status::Done) {
                    self.ended = Some(fin);
                }
                status
            }
            Some(Change::Cleared) | None => None,
        };
        if let Some(status) = status {
            self.set_status(status);
        }
    }

    /// Titles and bells go out as frames; queries are answered straight back to the child.
    fn handle_events(&mut self, now: Instant) {
        while let Ok(event) = self.events.try_recv() {
            match event {
                Event::Title(title) => {
                    self.title = Some(title);
                    self.broadcast_title();
                }
                Event::ResetTitle => {
                    self.title = None;
                    self.broadcast_title();
                }
                Event::Bell => {
                    self.tracker.on_bell(now);
                    self.broadcast(Frame::Bell { id: self.id });
                }
                event => {
                    let size = window_size(self.dims, self.cell);
                    let (overrides, theme) = (self.term.colors(), &self.theme);
                    let color = |index| colors::resolve_index(index, overrides, theme);
                    if let Some(reply) = query_reply(&event, color, size) {
                        self.send_to_child(reply.into_bytes());
                    }
                }
            }
        }
    }

    fn broadcast_title(&mut self) {
        let frame = Frame::Title {
            id: self.id,
            title: self.title.clone(),
        };
        self.broadcast(frame);
    }

    fn set_status(&mut self, status: Status) -> Frame {
        self.status = status;
        if status != Status::Done {
            self.ended = None;
        }
        let frame = Frame::Status {
            id: self.id,
            status: status.as_str().into(),
        };
        self.broadcast(frame.clone());
        frame
    }

    /// Apply a synchronized update (DEC 2026) the parser is still buffering. Before a snapshot
    /// this is required: the buffered bytes were already sent as Output, so a snapshot without
    /// them would leave a new replica missing the start of the update.
    fn flush_sync(&mut self, now: Instant) {
        self.processor.stop_sync(&mut self.term);
        self.handle_events(now);
    }

    /// Queue bytes for the child, counted in the backlog until the writer has written them.
    fn send_to_child(&self, bytes: Vec<u8>) {
        if let Some(to_child) = &self.to_child {
            let len = bytes.len();
            self.backlog.fetch_add(len, Ordering::Relaxed);
            if to_child.send(bytes).is_err() {
                self.backlog.fetch_sub(len, Ordering::Relaxed); // the writer is gone
            }
        }
    }

    /// The child closed the PTY: its `ExitCode`, then `Exited`. Nothing if already closed.
    fn child_exited(&mut self, code: Option<u32>) {
        if self.alive {
            self.exit_code = code;
            let frame = Frame::ExitCode { id: self.id, code };
            self.broadcast(frame);
            self.mark_exited();
        }
    }

    /// Not alive any more, and `Exited` sent: once, whether the child exited or was closed.
    fn mark_exited(&mut self) {
        if self.alive {
            self.alive = false;
            let frame = Frame::Exited { id: self.id };
            self.broadcast(frame);
        }
    }

    fn sync_deadline(&self) -> Option<Instant> {
        self.processor.sync_timeout().sync_timeout()
    }
}

fn wire_dims(dims: TermDims) -> Dims {
    Dims {
        cols: u16::try_from(dims.cols).unwrap_or(u16::MAX),
        rows: u16::try_from(dims.rows).unwrap_or(u16::MAX),
    }
}

/// One session. Dropping it kills the child, like `close`.
#[allow(dead_code)] // used by the daemon from M10a Task 4
pub struct DaemonSession {
    id: u64,
    state: Arc<FairMutex<State>>,
    /// The same counter as `State::backlog`, readable without the lock.
    backlog: Arc<AtomicUsize>,
}

#[allow(dead_code)] // used by the daemon from M10a Task 4
impl DaemonSession {
    /// Start `spec`'s program on a new PTY, as session `id`.
    pub fn spawn(id: u64, spec: CreateSpec) -> io::Result<Self> {
        if spec.dims.cols == 0 || spec.dims.rows == 0 {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "zero size"));
        }
        let dims = clamp(spec.dims);
        let (pty, reader, writer) = Pty::spawn(spec.command(), dims).map_err(io::Error::other)?;
        let exit = pty.exit_waiter();
        if spec.cell != CellPx::default() {
            let _ = pty.resize(dims, spec.cell);
        }
        let backlog = Arc::new(AtomicUsize::new(0));
        let to_child = pty::spawn_counted_writer(writer, backlog.clone())?;
        let (events_tx, events) = mpsc::channel();
        let created_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let state = Arc::new(FairMutex::new(State {
            id,
            term: Term::new(term_config(), &dims, Listener(events_tx)),
            processor: Processor::new(),
            tagger: Tagger::new(),
            marks: MarkScanner::new(),
            events,
            seq: 0,
            subscribers: Vec::new(),
            tracker: StatusTracker::new(),
            run: CommandRun::default(),
            ended: None,
            status: Status::Idle,
            title: None,
            theme: TermColors::default(),
            dims,
            cell: spec.cell,
            meta: Meta {
                name: spec.name,
                project: spec.project,
                preset: spec.preset,
                note: None,
                progress: None,
            },
            alive: true,
            exit_code: None,
            created_at,
            pty: Some(pty),
            to_child: Some(to_child),
            backlog: backlog.clone(),
            tail: SequenceTail::default(),
        }));
        if let Some(startup) = &spec.startup {
            // The program reads this as typed-ahead input once it is up.
            state
                .lock()
                .send_to_child(format!("{startup}\r").into_bytes());
        }

        let reader_state = state.clone();
        let eof_state = state.clone();
        // alacritty_terminal ignores notification OSCs, so a byte scanner watches the raw stream.
        let mut detector = OscDetector::new();
        pty::spawn_reader(
            reader,
            move |bytes| {
                let notifications = detector.feed(bytes);
                reader_state
                    .lock()
                    .output(bytes, notifications, Instant::now());
            },
            // The wait is outside the lock: nothing else waits on it.
            move || {
                let code = exit.exit_code();
                eof_state.lock().child_exited(code);
            },
        )?;
        Ok(Self { id, state, backlog })
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    /// The child's exit code: `None` while it runs, if it was closed, or if it couldn't be read.
    pub fn exit_code(&self) -> Option<u32> {
        self.state.lock().exit_code
    }

    /// Snapshot the Term and subscribe `sub`, under one lock: the snapshot is at `seq` N and
    /// `sub` gets every frame from N+1. Send the snapshot before anything from the receiver.
    /// Over `MAX_FRAME`, the oldest history lines are left out of the snapshot.
    pub fn attach(&self, sub: Subscriber) -> Snapshot {
        let mut s = self.state.lock();
        if s.sync_deadline().is_some() {
            s.flush_sync(Instant::now());
        }
        let title_room = 6 * s.title.as_ref().map_or(0, String::len); // JSON escapes
        let budget = MAX_FRAME.saturating_sub(SNAPSHOT_HEADROOM + title_room);
        let mut vt_bytes = bounded_snapshot(&mut s.term, budget);
        vt_bytes.extend_from_slice(s.tail.bytes());
        let snapshot = Snapshot {
            id: self.id,
            seq: s.seq,
            dims: wire_dims(s.dims),
            title: s.title.clone(),
            vt_bytes,
        };
        s.subscribers.retain(|old| old.id != sub.id);
        s.subscribers.push(sub);
        snapshot
    }

    /// Stop sending to subscriber `sub_id` (its receiver then ends).
    pub fn detach(&self, sub_id: u64) {
        self.state.lock().subscribers.retain(|s| s.id != sub_id);
    }

    /// Bytes from a client (keystrokes, paste, scripted send): counts as typing. Query replies
    /// never come this way; the session writes those itself.
    pub fn input(&self, bytes: &[u8]) {
        let mut s = self.state.lock();
        if let Some(status) = s.tracker.on_input(Instant::now()) {
            s.set_status(status);
        }
        s.send_to_child(bytes.to_vec());
    }

    /// Bytes from a client that aren't typing (mouse reports, `Write`): to the child like
    /// `input`, and counted in `input_backlog`, but the status tracker doesn't see them.
    pub fn write(&self, bytes: &[u8]) {
        self.state.lock().send_to_child(bytes.to_vec());
    }

    /// Resize the Term and the PTY. A change of cell count is numbered into the output stream
    /// as `Resized`, before the child can redraw for it, so replicas reflow at the same byte.
    /// Zero sizes and no-change calls are ignored; sizes over `MAX_COLS` x `MAX_ROWS` are
    /// clamped.
    pub fn resize(&self, dims: TermDims, cell: CellPx) {
        if dims.cols == 0 || dims.rows == 0 {
            return;
        }
        let dims = clamp(dims);
        let mut s = self.state.lock();
        if (s.dims, s.cell) == (dims, cell) {
            return;
        }
        if s.dims != dims {
            s.dims = dims;
            // (A live prompt the shell redraws is emptied first, as the replica does at the same
            // point, `blocks::resize`.)
            let s = &mut *s;
            crate::blocks::resize(&mut s.term, &mut s.tagger, dims);
            s.seq += 1;
            let frame = Frame::Resized(mux_proto::Resized {
                id: self.id,
                seq: s.seq,
                cols: wire_dims(dims).cols,
                rows: wire_dims(dims).rows,
            });
            s.broadcast(frame);
        }
        s.cell = cell;
        if let Some(pty) = &s.pty {
            let _ = pty.resize(dims, cell);
            // The child redraws for the new size: that output isn't work.
            s.tracker.on_resize(Instant::now());
        }
    }

    /// The colours OSC 4/10/11/12 replies use from now on.
    pub fn set_theme(&self, theme: TermColors) {
        self.state.lock().theme = theme;
    }

    /// Apply `SetMeta`: absent fields stay, `null` clears, a value sets.
    pub fn set_meta(&self, meta: &SetMeta) {
        let m = &mut self.state.lock().meta;
        if let Some(v) = &meta.name {
            m.name = v.clone();
        }
        if let Some(v) = &meta.project {
            m.project = v.clone();
        }
        if let Some(v) = &meta.preset {
            m.preset = v.clone();
        }
        if let Some(v) = &meta.note {
            m.note = v.clone();
        }
        if let Some(v) = &meta.progress {
            m.progress = v.clone();
        }
    }

    /// End the session now: `Exited` goes out (once, even if the child already exited), the
    /// writer thread's queue closes, and the child's whole process group gets SIGHUP, as when
    /// a terminal window closes. Then the child itself is killed (SIGHUP, then SIGKILL after a
    /// grace period). When it exits, macOS revokes the terminal from every process still
    /// holding it, so the reader sees EOF and ends even if a job ignored SIGHUP.
    pub fn close(&self) {
        let pty = {
            let mut s = self.state.lock();
            s.mark_exited();
            s.to_child = None;
            s.pty.take()
        };
        if let Some(pty) = pty {
            pty.hang_up();
            drop(pty); // outside the lock: the kill can wait up to ~200 ms
        }
    }

    /// Housekeeping, every 50 ms: flush a synchronized update stuck past its deadline, then
    /// re-evaluate the status. Returns the `Status` frames this queued to subscribers, so the
    /// daemon can act on them too (e.g. notify while no UI is attached).
    pub fn tick(&self, now: Instant) -> Vec<Frame> {
        let mut s = self.state.lock();
        if s.sync_deadline().is_some_and(|deadline| now >= deadline) {
            s.flush_sync(now);
        }
        let State { tracker, term, .. } = &mut *s;
        let changed = tracker.tick(now, || grid::screen_tail_text(term, TAIL_LINES));
        changed
            .map(|status| s.set_status(status))
            .into_iter()
            .collect()
    }

    /// The short form of the command running at the shell prompt now, if there is one.
    pub fn command(&self) -> Option<String> {
        self.state.lock().run.running().map(str::to_owned)
    }

    /// How the command that settled the status ended, once (for the service's banner).
    pub fn take_ended(&self) -> Option<Finished> {
        self.state.lock().ended.take()
    }

    /// The session's entry for `List`. `name` is empty until one is set.
    pub fn info(&self) -> SessionInfo {
        let s = self.state.lock();
        SessionInfo {
            id: self.id,
            name: s.meta.name.clone().unwrap_or_default(),
            project: s.meta.project.clone(),
            preset: s.meta.preset.clone(),
            title: s.title.clone(),
            status: s.status.as_str().into(),
            note: s.meta.note.clone(),
            progress: s.meta.progress.clone(),
            dims: wire_dims(s.dims),
            alive: s.alive,
            created_at: s.created_at,
        }
    }

    /// Bytes queued for the child but not yet written to it, so the daemon can push back on a
    /// client flooding `Input`. `input` itself never blocks.
    pub fn input_backlog(&self) -> usize {
        self.backlog.load(Ordering::Relaxed)
    }

    /// The authoritative Term's text, for `ReadText`.
    pub fn text(&self, scope: TextScope) -> String {
        grid::text_lines(&self.state.lock().term, scope)
    }
}

impl Drop for DaemonSession {
    fn drop(&mut self) {
        self.close();
    }
}

/// The snapshot bytes, halving the history kept until they fit in `budget`. If even the
/// screen alone doesn't fit (only possible with hostile output, e.g. thousands of combining
/// marks per cell: the clamp keeps any ordinary screen well under a frame), the snapshot is
/// just a reset: the replica starts blank and fills in as the program redraws, which beats a
/// frame the client would reject.
fn bounded_snapshot<L: EventListener>(term: &mut Term<L>, budget: usize) -> Vec<u8> {
    let mut history = vt_snapshot::history_lines(term);
    loop {
        let bytes = vt_snapshot::encode_with_history(term, history);
        if bytes.len() <= budget {
            return bytes;
        }
        if history == 0 {
            return b"\x1bc".to_vec();
        }
        history /= 2;
    }
}

#[cfg(test)]
#[path = "daemon_session_tests.rs"]
mod tests;
