//! M10a: `fuxx daemon`, the background service that owns the sessions (study §2.3). No GPUI.
//!
//! One process, plain threads:
//! - an accept thread on `fuxxd.sock` (M9's rules, from `private_socket`: 0700 folder, 0600
//!   socket, same-user peers only, at most 64 connections, a live socket never replaced);
//! - per connection, a reader thread that decodes frames and handles them in order, and a
//!   writer thread fed by a bounded queue. Each session the client attaches gets a forwarding
//!   thread that moves frames from that session's own bounded subscriber queue to the writer
//!   queue. Sessions never wait for a client: a slow one overflows its subscriber queue and gets
//!   `Resync` (`daemon_session`), and only its own threads wait on the writer. Each session the
//!   client sends input to gets an input thread with a bounded queue, which waits while that
//!   session's child is behind, so one stuck child never holds up input to the others;
//! - one tick thread: every 50 ms it ticks each session (status, stuck synchronized updates),
//!   forgets sessions whose `Exited` has gone out, and exits the daemon after `IDLE_EXIT` with
//!   no sessions and no connections.
//!
//! Session ids `s<N>` count up from 1 and are never reused while the daemon lives (study
//! §2.3.7 trap 1). A session's environment is the one its `Create` carries (trap 2). The last
//! `SetTheme` is kept for new sessions and for replies while no GUI is attached (trap 3).
//! Resize authority belongs to one UI client at a time: the latest to say `Hello` or `Attach`,
//! like `tmux attach -d`; scripts never resize (trap 5).
//!
//! Control comes only from the socket, never from PTY output (§2.3.8). Logging goes to stderr,
//! which is `~/Library/Logs/fuxx/daemon.log` when the GUI spawns the daemon.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::net::UnixStream;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use alacritty_terminal::vte::ansi::Rgb;
use objc2_foundation::{NSDate, NSRunLoop};
use serde_json::{Map, Value, json};

use crate::command_name::Finished;
use crate::daemon_session::{self, CreateSpec, DaemonSession, FrameReceiver, QUEUE_CAPACITY};
use crate::grid::TextScope;
use crate::session_name;
use crate::status::{self, Status};
use crate::term_colors::{self, TermColors};
use crate::term_dims::{CellPx, TermDims};
use fuxx_wire::daemon::{
    self as mux_proto, DaemonInfo, Decoder, Frame, Hello, HelloOk, IncompatibleInfo, PROTO_MAX,
    PROTO_MIN, PROTO_PROGRAMS, ProtoError, Role, SessionInfo, StopReply,
};
use fuxx_wire::private_socket::{self, Slot, SocketGuard};

/// A terminal a banner is about: session `sN` (`id`) as numbered by run `run`. Numbers start
/// again at `s1` in each run, so the run tells today's `s3` from an earlier run's. The run is
/// the background service's random instance id for a session it runs, or `this_run()` for one
/// a window runs itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Terminal {
    pub run: u64,
    pub id: u64,
}

impl Terminal {
    /// The session to show for a click, if it was numbered by `current` (the run numbering the
    /// sessions now; `None` when that isn't known). A banner from another run shows nothing.
    pub fn in_run(self, current: Option<u64>) -> Option<u64> {
        (current == Some(self.run)).then_some(self.id)
    }
}

/// What the service asks of the platform (Arch 2b): banners about its sessions, their sound,
/// clicks on them, and opening fuxx. The app implements it (`daemon_host`); tests record.
pub trait DaemonHost: Send + Sync {
    /// A banner about session `about` (may block for seconds: called off the tick thread).
    fn banner(&self, summary: &str, body: &str, about: Terminal);
    /// The banner's sound, after quit too (no window plays it: the service posts only while
    /// none is attached).
    fn banner_sound(&self);
    /// Hear clicks on this process's banners: `on_click` gets the terminal one was about.
    fn hear_clicks(&self, on_click: Box<dyn Fn(Option<Terminal>) + Send + Sync>);
    /// Open fuxx: a backup, as macOS already opens it for a click on the service's banner.
    fn open_fuxx(&self);
}

/// A host that does nothing: the service started without the app's (tests).
struct Quiet;

impl DaemonHost for Quiet {
    fn banner(&self, _: &str, _: &str, _: Terminal) {}
    fn banner_sound(&self) {}
    fn hear_clicks(&self, _: Box<dyn Fn(Option<Terminal>) + Send + Sync>) {}
    fn open_fuxx(&self) {}
}

/// A host that does nothing, for a service started in a test.
#[cfg(test)]
pub(crate) fn quiet() -> Arc<dyn DaemonHost> {
    Arc::new(Quiet)
}

/// With no sessions and no clients for this long, the daemon exits.
pub const IDLE_EXIT: Duration = Duration::from_secs(60);

/// How often sessions are ticked.
const TICK: Duration = Duration::from_millis(50);

/// `Running::wait` runs the run loop in slices this long at most, checking in between whether
/// the daemon has exited.
const RUN_LOOP_SLICE: Duration = Duration::from_millis(250);
/// When the run loop has nothing to run yet and returns at once, the wait rests this long at
/// most before running it again, instead of spinning.
const RUN_LOOP_REST: Duration = Duration::from_millis(50);

/// Live connections at most; more are accepted and closed at once.
const MAX_CONNECTIONS: usize = 64;

/// Encoded frames a connection may have waiting for its writer; senders then wait.
const OUT_QUEUE: usize = 256;

/// Encoded bytes a connection may have waiting for its writer, whichever cap comes first;
/// senders then wait. Frames carry up to `pty::BATCH_MAX` (64 KiB), so the frame cap alone
/// would allow 16 MiB; this keeps the old bound (macOS returned about 1 KiB per PTY read, so
/// 256 frames held about 256 KiB) within 1 MiB. An empty queue always takes a frame.
const OUT_BYTES: usize = 1 << 20;

/// Bytes of a session's input still unwritten to its child above which the daemon stops
/// reading the sending client's frames until the child catches up.
const INPUT_BACKLOG_MAX: usize = 1 << 20;

/// Input bytes one connection may have queued for one session before its reader waits.
const SESSION_INPUT_QUEUE: usize = 16 << 20;

/// How often an idle input thread checks that its session still lives.
const INPUT_IDLE_CHECK: Duration = Duration::from_millis(200);

/// A connection's input threads, by session id.
type Inputs = Mutex<HashMap<u64, Arc<InputQueue>>>;

/// What `InputQueue::pop` found.
enum Popped {
    Input(bool, Vec<u8>),
    /// Nothing within the timeout.
    Idle,
    /// Closed and empty.
    Closed,
}

/// One connection's input for one session (`Input` and `Write`, in order), byte-bounded.
#[derive(Default)]
struct InputQueue {
    inner: Mutex<InputQueued>,
    ready: Condvar,
}

#[derive(Default)]
struct InputQueued {
    /// `(typing, bytes)`: `Input` is typing, `Write` isn't.
    items: VecDeque<(bool, Vec<u8>)>,
    bytes: usize,
    /// The connection is gone: deliver what is queued without waiting, then stop.
    closed: bool,
}

impl InputQueue {
    /// Queue input, waiting while the queue holds `SESSION_INPUT_QUEUE` bytes (one item always
    /// fits). Only the connection's reader calls it.
    fn push(&self, typing: bool, bytes: Vec<u8>) {
        let mut q = lock(&self.inner);
        while !q.items.is_empty() && q.bytes + bytes.len() > SESSION_INPUT_QUEUE && !q.closed {
            q = self.ready.wait(q).unwrap_or_else(PoisonError::into_inner);
        }
        q.bytes += bytes.len();
        q.items.push_back((typing, bytes));
        self.ready.notify_all();
    }

    /// The next input, waiting up to `timeout` for one.
    fn pop(&self, timeout: Duration) -> Popped {
        let deadline = Instant::now() + timeout;
        let mut q = lock(&self.inner);
        loop {
            if let Some((typing, bytes)) = q.items.pop_front() {
                q.bytes -= bytes.len();
                self.ready.notify_all();
                return Popped::Input(typing, bytes);
            }
            if q.closed {
                return Popped::Closed;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Popped::Idle;
            }
            q = self
                .ready
                .wait_timeout(q, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    fn is_empty(&self) -> bool {
        lock(&self.inner).items.is_empty()
    }

    fn close(&self) {
        lock(&self.inner).closed = true;
        self.ready.notify_all();
    }

    fn closed(&self) -> bool {
        lock(&self.inner).closed
    }
}

/// Hand a connection's input to one session (`id`) in order. Backpressure is per session:
/// while the session holds more than `INPUT_BACKLOG_MAX` unwritten bytes, wait (this queue then
/// fills, and only then the connection's reader). The wait ends early if the session ends, the
/// daemon exits or the connection closes. Nothing is dropped while the session lives.
///
/// Returns once the session has ended (checked every `INPUT_IDLE_CHECK` while idle) or the
/// queue is closed and empty, taking its entry out of `inputs`: threads never pile up on a
/// long-lived connection.
fn deliver_input(
    queue: &Arc<InputQueue>,
    session: &Weak<DaemonSession>,
    shared: &Shared,
    inputs: &Inputs,
    id: u64,
) {
    let live = || session.upgrade().filter(|s| s.info().alive);
    loop {
        let (typing, bytes) = match queue.pop(INPUT_IDLE_CHECK) {
            Popped::Input(typing, bytes) => (typing, bytes),
            Popped::Closed => break,
            Popped::Idle if live().is_some() => continue,
            Popped::Idle => break,
        };
        let Some(session) = live() else {
            break; // ended: nothing can take it
        };
        while session.input_backlog() > INPUT_BACKLOG_MAX
            && !shared.closing()
            && !queue.closed()
            && session.info().alive
        {
            std::thread::sleep(Duration::from_millis(10));
        }
        deliver_now(&session, typing, &bytes);
    }
    // A push racing this sees the queue closed and starts over (`queue_input`).
    queue.close();
    let mut inputs = lock(inputs);
    if inputs.get(&id).is_some_and(|q| Arc::ptr_eq(q, queue)) {
        inputs.remove(&id);
    }
}

/// Input straight to the session: `Input` counts as typing, `Write` doesn't.
fn deliver_now(session: &DaemonSession, typing: bool, bytes: &[u8]) {
    if typing {
        session.input(bytes);
    } else {
        session.write(bytes);
    }
}

/// A connection must say `Hello` within this.
const HELLO_TIMEOUT: Duration = Duration::from_secs(5);

/// How long a reply may take to reach the socket before the connection is closed anyway.
const FLUSH: Duration = Duration::from_secs(1);

const VERSION: &str = env!("CARGO_PKG_VERSION");

macro_rules! log {
    ($($arg:tt)*) => {
        eprintln!("[fuxx daemon] {}", format_args!($($arg)*))
    };
}

/// A new session's `FUXX_SESSION`: `s<id>` while the GUI serves scripting (`FUXX_SOCKET` is
/// in its env), else none (M9: the two go together).
fn session_env(env: &mut BTreeMap<String, String>, id: u64) {
    if env.contains_key("FUXX_SOCKET") {
        env.insert("FUXX_SESSION".into(), format!("s{id}"));
    } else {
        env.remove("FUXX_SESSION");
    }
}

/// `~/Library/Application Support/fuxx/fuxxd.sock`: beside M9's `fuxx.sock`, not instead of it.
pub fn socket_path(home: &Path) -> PathBuf {
    home.join("Library/Application Support/fuxx/fuxxd.sock")
}

/// `~/Library/Logs/fuxx/`: where `daemon.log` and the window's `fuxx.log` go.
pub fn logs_dir(home: &Path) -> PathBuf {
    home.join("Library/Logs/fuxx")
}

/// `~/Library/Logs/fuxx/daemon.log`: the spawned daemon's stdout and stderr.
#[allow(dead_code)] // used by the GUI's spawn from M10a Task 5
pub fn log_path(home: &Path) -> PathBuf {
    logs_dir(home).join("daemon.log")
}

/// The daemon socket: `FUXX_DAEMON_SOCKET` when set and non-empty, else the one under home.
pub fn client_socket_path(env_socket: Option<&str>, home: Option<&Path>) -> Option<PathBuf> {
    match env_socket.filter(|s| !s.is_empty()) {
        Some(socket) => Some(PathBuf::from(socket)),
        None => home.map(socket_path),
    }
}

fn color_hex(c: Rgb) -> Value {
    json!(format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b))
}

/// A theme as `SetTheme`'s palette: `#rrggbb` strings; the optional colours may be `null`.
#[allow(dead_code)] // used by the GUI client from M10a Task 5
pub fn theme_to_wire(theme: &TermColors) -> Value {
    let optional = |c: Option<Rgb>| c.map_or(Value::Null, color_hex);
    json!({
        "background": color_hex(theme.background),
        "foreground": color_hex(theme.foreground),
        "cursor": optional(theme.cursor),
        "cursor_text": optional(theme.cursor_text),
        "selection_background": optional(theme.selection_background),
        "selection_foreground": optional(theme.selection_foreground),
        "palette": theme.palette.iter().map(|&c| color_hex(c)).collect::<Vec<_>>(),
    })
}

/// `SetTheme`'s palette as a theme. Absent keys keep the default theme's value; a colour that
/// doesn't parse, or a palette without exactly 16 colours, refuses the whole thing.
pub fn theme_from_wire(palette: &Value) -> Option<TermColors> {
    let empty = Map::new();
    let map = palette.as_object().unwrap_or(&empty);
    let color = |v: &Value| v.as_str().and_then(term_colors::parse_color);
    let mut t = TermColors::default();
    for (key, slot) in [
        ("background", &mut t.background),
        ("foreground", &mut t.foreground),
    ] {
        if let Some(v) = map.get(key) {
            *slot = color(v)?;
        }
    }
    for (key, slot) in [
        ("cursor", &mut t.cursor),
        ("cursor_text", &mut t.cursor_text),
        ("selection_background", &mut t.selection_background),
        ("selection_foreground", &mut t.selection_foreground),
    ] {
        match map.get(key) {
            None | Some(Value::Null) => {}
            Some(v) => *slot = Some(color(v)?),
        }
    }
    if let Some(v) = map.get("palette") {
        let colors = v.as_array()?;
        if colors.len() != t.palette.len() {
            return None;
        }
        for (slot, v) in t.palette.iter_mut().zip(colors) {
            *slot = color(v)?;
        }
    }
    palette.is_object().then_some(t)
}

/// `ReadText`'s scope: `screen`, `all`, or `last:N` (the last N non-blank lines).
fn text_scope(scope: &str) -> Option<TextScope> {
    match scope {
        "screen" => Some(TextScope::Screen),
        "all" => Some(TextScope::All),
        _ => scope
            .strip_prefix("last:")?
            .parse()
            .ok()
            .map(TextScope::Last),
    }
}

/// A random id for one daemon run. std's `RandomState` is keyed from the OS's randomness
/// (and differs for each one made), so no extra dependency is needed.
fn new_instance() -> u64 {
    use std::hash::BuildHasher;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::collections::hash_map::RandomState::new().hash_one((now, std::process::id()))
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What every thread of the daemon shares.
struct Shared {
    sessions: Mutex<BTreeMap<u64, Arc<DaemonSession>>>,
    /// The next session's number; never goes back.
    next_id: AtomicU64,
    next_conn: AtomicU64,
    /// The connection allowed to resize (0: none).
    resize_owner: AtomicU64,
    /// The last `SetTheme`.
    theme: Mutex<Option<TermColors>>,
    /// Open connections, counted by `private_socket::accept_loop`.
    live: Arc<AtomicUsize>,
    /// Every open connection's socket, to close them when the daemon exits.
    conns: Mutex<HashMap<u64, Arc<UnixStream>>>,
    /// The exit is decided: no new connections or sessions. Set under the table lock.
    closing: AtomicBool,
    /// The tick thread should end the daemon now (`Stop` once it has replied, or the owner of
    /// `Running` let go).
    quit: AtomicBool,
    started: Instant,
    /// Random, for this run: tells this daemon from any other (a pid can be reused).
    instance: u64,
    /// A connection that hasn't said `Hello` within this is closed.
    hello_timeout: Duration,
    /// Input threads running, across connections (for tests: they end with their session).
    input_threads: AtomicUsize,
    /// Connections that said `Hello` as `Ui`: while any is open, the GUI does the notifying.
    ui_clients: AtomicUsize,
    /// The windows attached, and a banner click held for the next one (M11c).
    windows: Mutex<Windows>,
    /// Banners, their sound and clicks, and opening fuxx.
    host: Arc<dyn DaemonHost>,
}

/// What a click on one of the service's banners does (`ServiceShow::click`).
#[derive(Debug, PartialEq, Eq)]
enum ClickAction {
    /// Send `Show` for this session to every window attached.
    Show(u64),
    /// No window is attached: the click is held for the next one, and fuxx is opened.
    Open,
    /// A window is attached and the banner names no session: nothing to send (macOS brings
    /// fuxx forward by itself).
    Nothing,
}

/// The rule for clicks on the service's banners (pure): with a window attached, the session is
/// shown at once; with none, it is held (a later click replaces it) until the next window says
/// `Hello`, which takes it once.
#[derive(Debug, Default)]
struct ServiceShow {
    /// The session a click with no window attached asked to show.
    held: Option<u64>,
}

impl ServiceShow {
    /// A click on a banner about `terminal`, with or without a window `attached`.
    fn click(&mut self, terminal: Option<u64>, attached: bool) -> ClickAction {
        match (attached, terminal) {
            (true, Some(id)) => ClickAction::Show(id),
            (true, None) => ClickAction::Nothing,
            (false, _) => {
                self.held = terminal;
                ClickAction::Open
            }
        }
    }

    /// A window said `Hello`: the session to show it, once.
    fn hello(&mut self) -> Option<u64> {
        self.held.take()
    }
}

/// The windows attached (UI connections, by connection id) and the click rule, under one lock
/// so a click and a window's `Hello` never miss each other.
#[derive(Default)]
struct Windows {
    show: ServiceShow,
    outs: HashMap<u64, Out>,
}

impl Shared {
    fn session(&self, id: u64) -> Option<Arc<DaemonSession>> {
        lock(&self.sessions).get(&id).cloned()
    }

    fn all(&self) -> Vec<Arc<DaemonSession>> {
        lock(&self.sessions).values().cloned().collect()
    }

    fn closing(&self) -> bool {
        self.closing.load(Ordering::Acquire)
    }

    /// A click on one of the service's banners about `clicked` (M11c): its session shown in
    /// every window attached, or held for the next one, which macOS is opening (`open_fuxx` is a
    /// backup). A banner from another run of the service names no session of this one: fuxx
    /// only comes forward. Never waits: a window whose queue is full misses it.
    fn banner_clicked(&self, clicked: Option<Terminal>) {
        let terminal = clicked.and_then(|t| t.in_run(Some(self.instance)));
        let mut windows = lock(&self.windows);
        let attached = !windows.outs.is_empty();
        match windows.show.click(terminal, attached) {
            ClickAction::Show(id) => {
                for (conn, out) in &windows.outs {
                    if !out.try_send(&Frame::Show { id }) {
                        log!("connection {conn}: couldn't send it s{id} to show");
                    }
                }
            }
            ClickAction::Open => {
                drop(windows);
                if let Some(id) = terminal {
                    log!("a banner click: s{id} held for the next window");
                }
                self.host.open_fuxx();
            }
            ClickAction::Nothing => {}
        }
    }

    /// Window connection `conn` said `Hello` (its `HelloOk` is queued): from now on it is sent
    /// banner clicks, and a click held meanwhile goes to it now, once.
    fn window_attached(&self, conn: u64, out: &Out) {
        let mut windows = lock(&self.windows);
        windows.outs.insert(conn, out.clone());
        if let Some(id) = windows.show.hello() {
            // A fuxx with "Keep running after quit" off only looks at the service (`probe_service`)
            // and drops it; it says so in its own log.
            if out.try_send(&Frame::Show { id }) {
                log!("connection {conn}: given the held banner click (s{id})");
            } else {
                log!("connection {conn}: couldn't send it s{id} to show");
            }
        }
    }

    /// Add a new session, with the last theme. Refused (handing the session back) once the
    /// daemon has decided to exit: every exit decision is taken under the table lock, so a
    /// session is either in the table before it (and counted) or refused after it.
    fn insert(&self, id: u64, session: Arc<DaemonSession>) -> Result<(), Arc<DaemonSession>> {
        let mut table = lock(&self.sessions);
        if self.closing() {
            return Err(session);
        }
        table.insert(id, session.clone());
        // The theme is read after inserting, under the table lock (`SetTheme` takes table,
        // then theme): a racing `SetTheme` either sees the new session or stored its theme
        // before we read it.
        if let Some(theme) = *lock(&self.theme) {
            session.set_theme(theme);
        }
        Ok(())
    }

    /// Decide to exit if there are no sessions and no connections, atomically with `insert`.
    fn quit_if_idle(&self) -> bool {
        let table = lock(&self.sessions);
        let idle = table.is_empty() && self.live.load(Ordering::Acquire) == 0;
        if idle {
            self.closing.store(true, Ordering::Release);
        }
        idle
    }

    /// `Stop`: decide to exit unless sessions live and it isn't `force`, atomically with
    /// `insert` (the caller sets `quit` once it has replied). Returns whether it is exiting, the sessions (to hang up when exiting), and
    /// their entries.
    fn quit_for_stop(&self, force: bool) -> (bool, Vec<Arc<DaemonSession>>, Vec<SessionInfo>) {
        let table = lock(&self.sessions);
        let sessions: Vec<_> = table.values().cloned().collect();
        let infos = sessions.iter().map(|s| s.info()).collect();
        let exiting = sessions.is_empty() || force;
        if exiting {
            self.closing.store(true, Ordering::Release);
        }
        (exiting, sessions, infos)
    }
}

/// A daemon serving in this process. Dropping it stops the daemon and waits for it.
pub struct Running {
    tick: Option<JoinHandle<()>>,
    shared: Arc<Shared>,
}

impl Running {
    /// The last `SetTheme` (tests).
    #[cfg(test)]
    pub(crate) fn theme(&self) -> Option<TermColors> {
        *lock(&self.shared.theme)
    }

    /// Hear clicks on the service's own banners (M11c; from the app bundle and on the main
    /// thread only, otherwise nothing happens): each shows its session in a window, now or
    /// after the next window's `Hello`. macOS reports them while `wait` runs the run loop.
    pub fn hear_banner_clicks(&self) {
        let shared = Arc::downgrade(&self.shared);
        self.shared.host.hear_clicks(Box::new(move |terminal| {
            if let Some(shared) = shared.upgrade() {
                shared.banner_clicked(terminal);
            }
        }));
    }

    /// Block until the daemon exits (idle, or `Stop`), running this thread's run loop meanwhile
    /// in slices of at most `RUN_LOOP_SLICE`. On the service's main thread that is the main run
    /// loop, where macOS reports clicks on its banners (M11c Task 0).
    pub fn wait(mut self) {
        if let Some(tick) = self.tick.take() {
            while !tick.is_finished() {
                run_loop_slice(RUN_LOOP_SLICE);
            }
            let _ = tick.join();
        }
    }

    /// A click on one of the service's banners about `terminal`, as the delegate reports it
    /// (tests elsewhere; the delegate itself only runs from the app bundle).
    #[cfg(test)]
    pub(crate) fn click_banner(&self, terminal: Option<u64>) {
        let run = self.shared.instance;
        self.shared
            .banner_clicked(terminal.map(|id| Terminal { run, id }));
    }

    #[allow(dead_code)] // tests; the in-process daemon of M10a Task 5's tests
    pub fn is_finished(&self) -> bool {
        self.tick.as_ref().is_none_or(JoinHandle::is_finished)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.shared.closing.store(true, Ordering::Release);
        self.shared.quit.store(true, Ordering::Release);
        if let Some(tick) = self.tick.take() {
            let _ = tick.join();
        }
    }
}

/// Run this thread's run loop for up to `slice`. With nothing to run yet it returns at once;
/// then rest (at most `RUN_LOOP_REST`) instead of spinning.
fn run_loop_slice(slice: Duration) {
    let started = Instant::now();
    objc2::rc::autoreleasepool(|_| {
        let until = NSDate::dateWithTimeIntervalSinceNow(slice.as_secs_f64());
        NSRunLoop::currentRunLoop().runUntilDate(&until);
    });
    let left = slice.saturating_sub(started.elapsed());
    if !left.is_zero() {
        std::thread::sleep(left.min(RUN_LOOP_REST));
    }
}

/// Bind `path` and serve until stopped or idle for `idle_exit`. `AddrInUse` when a daemon
/// already listens there.
pub fn start(path: &Path, idle_exit: Duration, host: Arc<dyn DaemonHost>) -> io::Result<Running> {
    start_with(
        path,
        Tuning {
            idle_exit,
            host,
            ..Tuning::default()
        },
    )
}

/// `start` that keeps ended sessions listed, so a test that attaches just as a session ends
/// still finds it (tests in other modules; `Tuning` is private).
#[cfg(test)]
pub(crate) fn start_unreaped(path: &Path) -> io::Result<Running> {
    start_with(
        path,
        Tuning {
            reap: false,
            ..Tuning::default()
        },
    )
}

/// The daemon's timings; tests shorten them.
struct Tuning {
    idle_exit: Duration,
    hello_timeout: Duration,
    /// False keeps ended sessions listed (tests only).
    reap: bool,
    host: Arc<dyn DaemonHost>,
}

impl Default for Tuning {
    fn default() -> Self {
        Tuning {
            idle_exit: IDLE_EXIT,
            hello_timeout: HELLO_TIMEOUT,
            reap: true,
            host: Arc::new(Quiet),
        }
    }
}

fn start_with(path: &Path, tuning: Tuning) -> io::Result<Running> {
    let listener = private_socket::bind(path)?;
    let stop = Arc::new(AtomicBool::new(false));
    let guard = SocketGuard::new(path, stop.clone());
    let shared = Arc::new(Shared {
        sessions: Mutex::default(),
        next_id: AtomicU64::new(1),
        next_conn: AtomicU64::new(1),
        resize_owner: AtomicU64::new(0),
        theme: Mutex::default(),
        live: Arc::new(AtomicUsize::new(0)),
        conns: Mutex::default(),
        closing: AtomicBool::new(false),
        quit: AtomicBool::new(false),
        started: Instant::now(),
        instance: new_instance(),
        hello_timeout: tuning.hello_timeout,
        input_threads: AtomicUsize::new(0),
        ui_clients: AtomicUsize::new(0),
        windows: Mutex::default(),
        host: tuning.host,
    });
    let accepting = shared.clone();
    std::thread::Builder::new()
        .name("fuxx-daemon-accept".into())
        .spawn(move || {
            let live = accepting.live.clone();
            let accepting = &accepting;
            private_socket::accept_loop(
                listener,
                stop,
                live,
                MAX_CONNECTIONS,
                "daemon",
                || !accepting.closing(),
                |stream, slot| serve(stream, slot, accepting.clone()),
            );
        })?;
    let ticking = shared.clone();
    let tick = std::thread::Builder::new()
        .name("fuxx-daemon-tick".into())
        .spawn(move || tick_loop(&ticking, guard, tuning.idle_exit, tuning.reap))?;
    Ok(Running {
        tick: Some(tick),
        shared,
    })
}

/// The notification text for a status change, if the daemon should send one: only while no UI
/// is attached (the GUI keeps its own focus-aware notifications), and by the same rule as the
/// GUI's with the window out of sight.
fn daemon_should_notify(ui_attached: bool, old: Status, new: Status) -> Option<&'static str> {
    if ui_attached || !status::should_notify(old, new, false, false) {
        return None;
    }
    status::message(new)
}

/// "fuxx — <name>": the name the GUI shows (user name, then title, then the running command, then preset).
fn notification_summary(info: &SessionInfo, command: Option<&str>) -> String {
    let name = session_name::auto_name(
        Some(&info.name),
        info.title.as_deref(),
        command,
        info.preset.as_deref(),
    );
    format!("fuxx — {name}")
}

/// The banner's summary and body. A command that ended: `fuxx — <its short form>` (else
/// `command`) and how it ended; otherwise the session's name (with the running command) and
/// `message`.
fn daemon_banner(
    info: &SessionInfo,
    running: Option<&str>,
    ended: Option<&Finished>,
    message: &str,
) -> (String, String) {
    match ended {
        Some(fin) => (format!("fuxx — {}", fin.name()), fin.words()),
        None => (notification_summary(info, running), message.to_owned()),
    }
}

/// Every `TICK` until asked to quit or idle: tick the sessions, forget the ones that ended.
/// Then end every session and connection and remove the socket.
fn tick_loop(shared: &Shared, guard: SocketGuard, idle_exit: Duration, reap: bool) {
    let mut idle_since: Option<Instant> = None;
    // The last status seen per session. A session's first sighting only records it, so a
    // daemon that just started (or a new session) never bursts notifications.
    let mut seen: HashMap<u64, Status> = HashMap::new();
    while !shared.quit.load(Ordering::Acquire) {
        let now = Instant::now();
        let sessions = shared.all();
        for session in &sessions {
            // The returned Status frames are already queued to subscribers.
            if catch_unwind(AssertUnwindSafe(|| session.tick(now))).is_err() {
                log!("s{}: tick panicked", session.id());
            }
            let info = session.info();
            let Some(new) = Status::parse(&info.status) else {
                continue;
            };
            let Some(old) = seen.insert(session.id(), new) else {
                continue;
            };
            let ui_attached = shared.ui_clients.load(Ordering::Acquire) > 0;
            if let Some(body) = daemon_should_notify(ui_attached, old, new) {
                // Only a Done takes the ending: a Waiting banner (the status sampled before an
                // end mark landed) leaves it for the Done tick after it.
                let ended = (new == Status::Done)
                    .then(|| session.take_ended())
                    .flatten();
                let (summary, body) =
                    daemon_banner(&info, session.command().as_deref(), ended.as_ref(), body);
                // Numbered by this run of the service.
                let about = Terminal {
                    run: shared.instance,
                    id: session.id(),
                };
                // `osascript` blocks ~100 ms: never on the tick thread.
                let host = shared.host.clone();
                std::thread::spawn(move || {
                    host.banner(&summary, &body, about);
                    // M11x: the banner's sound.
                    host.banner_sound();
                });
            }
        }
        // A session's `alive` turns false together with queueing `Exited`, so forgetting it now
        // loses nothing: its subscribers still drain their queues.
        let ended: Vec<u64> = sessions
            .iter()
            .filter(|s| reap && !s.info().alive)
            .map(|s| s.id())
            .collect();
        drop(sessions);
        for id in &ended {
            seen.remove(id);
        }
        if !ended.is_empty() {
            let removed: Vec<_> = {
                let mut table = lock(&shared.sessions);
                ended.iter().filter_map(|id| table.remove(id)).collect()
            };
            for session in removed {
                log!("s{} ended", session.id());
            }
        }
        let idle = lock(&shared.sessions).is_empty() && shared.live.load(Ordering::Acquire) == 0;
        match (idle, idle_since) {
            (false, _) => idle_since = None,
            (true, None) => idle_since = Some(now),
            (true, Some(since)) if now.duration_since(since) >= idle_exit => {
                if shared.quit_if_idle() {
                    log!("idle for {idle_exit:?} with no sessions and no clients; exiting");
                    shared.quit.store(true, Ordering::Release);
                    break;
                }
                idle_since = None;
            }
            (true, Some(_)) => {}
        }
        std::thread::sleep(TICK);
    }
    // Stop accepting first (the socket goes), then end the sessions; dropping one ends its
    // child. `closing`, set with the table locked, keeps any new one out.
    drop(guard);
    let sessions = {
        let mut table = lock(&shared.sessions);
        shared.closing.store(true, Ordering::Release);
        std::mem::take(&mut *table)
    };
    std::thread::scope(|scope| {
        for (_, session) in sessions {
            scope.spawn(move || drop(session));
        }
    });
    for (_, stream) in lock(&shared.conns).drain() {
        let _ = stream.shutdown(std::net::Shutdown::Both);
    }
    log!("stopped");
}

/// The sending side of a connection's writer queue.
#[derive(Clone)]
struct Out {
    queue: SyncSender<Vec<u8>>,
    /// Frames queued but not yet written.
    pending: Arc<AtomicUsize>,
    /// The writer has stopped (the client went away).
    closed: Arc<AtomicBool>,
    /// Encoded bytes queued but not yet written (see `OUT_BYTES`).
    bytes: Arc<OutBytes>,
}

/// The encoded bytes in a connection's writer queue, and the wake-up for senders waiting on
/// `OUT_BYTES`.
#[derive(Default)]
struct OutBytes {
    queued: Mutex<usize>,
    room: Condvar,
}

impl OutBytes {
    /// The writer is done with `len` bytes (written, or it gave up): wake the waiting senders.
    fn taken(&self, len: usize) {
        let mut queued = lock(&self.queued);
        *queued = queued.saturating_sub(len);
        drop(queued);
        self.room.notify_all();
    }
}

/// A connection's writer queue: the senders' side and the writer's.
fn out_queue() -> (Out, Receiver<Vec<u8>>) {
    let (queue, frames) = sync_channel::<Vec<u8>>(OUT_QUEUE);
    let out = Out {
        queue,
        pending: Arc::new(AtomicUsize::new(0)),
        closed: Arc::new(AtomicBool::new(false)),
        bytes: Arc::default(),
    };
    (out, frames)
}

impl Out {
    /// Queue `frame`, waiting while the queue is full (`OUT_QUEUE` frames or `OUT_BYTES`).
    /// False once the connection is gone.
    fn send(&self, frame: &Frame) -> bool {
        let bytes = mux_proto::encode(frame);
        let len = bytes.len();
        self.pending.fetch_add(1, Ordering::AcqRel);
        if self.reserve(len, true) {
            if self.queue.send(bytes).is_ok() {
                return true;
            }
            self.bytes.taken(len);
        }
        self.pending.fetch_sub(1, Ordering::AcqRel);
        false
    }

    /// Queue `frame` unless the queue is full. False if it wasn't queued.
    fn try_send(&self, frame: &Frame) -> bool {
        let bytes = mux_proto::encode(frame);
        let len = bytes.len();
        self.pending.fetch_add(1, Ordering::AcqRel);
        if self.reserve(len, false) {
            if self.queue.try_send(bytes).is_ok() {
                return true;
            }
            self.bytes.taken(len);
        }
        self.pending.fetch_sub(1, Ordering::AcqRel);
        false
    }

    /// Count `len` more bytes queued once they fit in `OUT_BYTES`, waiting for the writer if
    /// `wait`. An empty queue always takes them, so no frame waits forever. False if they
    /// weren't counted: the writer has stopped, or the queue is full and `!wait`.
    fn reserve(&self, len: usize, wait: bool) -> bool {
        let mut queued = lock(&self.bytes.queued);
        while *queued > 0 && *queued + len > OUT_BYTES {
            if !wait || self.closed.load(Ordering::Acquire) {
                return false;
            }
            // Timed, so a writer that stopped without a wake-up is still noticed.
            queued = self
                .bytes
                .room
                .wait_timeout(queued, Duration::from_millis(100))
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        *queued += len;
        true
    }

    /// Wait up to `timeout` for everything queued to be written.
    fn flushed(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        while self.pending.load(Ordering::Acquire) > 0 {
            if self.closed.load(Ordering::Acquire) || Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        true
    }
}

/// Start the writer and reader threads for one accepted connection.
fn serve(stream: UnixStream, slot: Slot, shared: Arc<Shared>) {
    let id = shared.next_conn.fetch_add(1, Ordering::AcqRel);
    let stream = Arc::new(stream);
    let (out, frames) = out_queue();
    let (socket, pending, closed) = (stream.clone(), out.pending.clone(), out.closed.clone());
    let bytes = out.bytes.clone();
    let writer = std::thread::Builder::new()
        .name("fuxx-daemon-write".into())
        .spawn(move || {
            // `slot` counts the connection as open until the writer is done.
            let _slot = slot;
            write_loop(&socket, &frames, &pending, &closed, &bytes);
        });
    if writer.is_err() {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("fuxx-daemon-read".into())
        .spawn(move || {
            // Registered here, so a failed spawn leaves no entry; `Connection::drop` removes it.
            lock(&shared.conns).insert(id, stream.clone());
            let mut conn = Connection {
                id,
                shared,
                stream,
                out,
                role: None,
                proto: PROTO_MIN,
                attached: HashMap::new(),
                inputs: Arc::default(),
            };
            // An exit decided before we registered won't shut this socket: leave at once.
            if !conn.shared.closing() && catch_unwind(AssertUnwindSafe(|| conn.run())).is_err() {
                log!("connection {id}: handler panicked; closing it");
            }
            // `conn` drops here, panic or not: detach, give up authority, close.
        });
    if spawned.is_err() {
        log!("connection {id}: no thread for it");
    }
}

/// Write queued frames until every sender is gone or the socket fails, freeing their room in
/// `queued` as they go.
fn write_loop(
    socket: &UnixStream,
    frames: &Receiver<Vec<u8>>,
    pending: &AtomicUsize,
    closed: &AtomicBool,
    queued: &OutBytes,
) {
    for bytes in frames {
        if (&*socket).write_all(&bytes).is_err() {
            closed.store(true, Ordering::Release);
            queued.taken(bytes.len());
            let _ = socket.shutdown(std::net::Shutdown::Both);
            return;
        }
        pending.fetch_sub(1, Ordering::AcqRel);
        queued.taken(bytes.len());
    }
    closed.store(true, Ordering::Release);
    queued.taken(0);
}

/// Move one session's frames to the connection's writer until the session lets go of this
/// subscriber or the connection is gone. Returns whether `Exited` went out. `ExitCode` goes
/// only to a connection at protocol `PROTO_PROGRAMS` or later (`exit_codes`).
fn forward(frames: &FrameReceiver, out: &Out, exit_codes: bool) -> bool {
    let mut exited = false;
    while let Ok(frame) = frames.recv() {
        if !exit_codes && matches!(frame, Frame::ExitCode { .. }) {
            continue;
        }
        exited |= matches!(frame, Frame::Exited { .. });
        if !out.send(&frame) {
            break;
        }
    }
    exited
}

/// One client connection, handled on its reader thread.
struct Connection {
    id: u64,
    shared: Arc<Shared>,
    stream: Arc<UnixStream>,
    out: Out,
    /// Set by `Hello`.
    role: Option<Role>,
    /// The protocol version agreed in `Hello`.
    proto: u32,
    /// The forwarding thread per attached session.
    attached: HashMap<u64, (Weak<DaemonSession>, JoinHandle<bool>)>,
    /// The input queue per session this client sent input to (`deliver_input` drains it, and
    /// takes its entry out when it ends).
    inputs: Arc<Inputs>,
}

impl Connection {
    fn run(&mut self) {
        let mut decoder = Decoder::new();
        let mut buf = vec![0u8; 64 * 1024];
        // Until `Hello`, reads time out at this deadline: a silent client can't hold a slot (and
        // keep the daemon from its idle exit). `hello` clears the timeout.
        let hello_by = Instant::now() + self.shared.hello_timeout;
        loop {
            if self.role.is_none() {
                let left = hello_by.saturating_duration_since(Instant::now());
                if left.is_zero() || self.stream.set_read_timeout(Some(left)).is_err() {
                    log!("connection {}: no Hello in time; closing it", self.id);
                    return;
                }
            }
            let n = match (&*self.stream).read(&mut buf) {
                Ok(0) => return,
                Ok(n) => n,
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(e)
                    if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut)
                        && self.role.is_none() =>
                {
                    continue; // the deadline check above closes it
                }
                Err(_) => return,
            };
            decoder.push(&buf[..n]);
            while let Some(result) = decoder.next() {
                let keep = match result {
                    Ok(frame) => self.handle(frame),
                    Err(e @ ProtoError::BadLength(_)) => {
                        log!("connection {}: {e}; closing it", self.id);
                        false
                    }
                    Err(e) => self.error(None, e.to_string()) && self.role.is_some(),
                };
                if !keep {
                    return;
                }
            }
        }
    }

    fn send(&self, frame: &Frame) -> bool {
        self.out.send(frame)
    }

    fn error(&self, id: Option<u64>, message: impl Into<String>) -> bool {
        self.send(&Frame::Error {
            id,
            message: message.into(),
        })
    }

    /// Handle one frame; false closes the connection.
    fn handle(&mut self, frame: Frame) -> bool {
        let Some(role) = self.role else {
            return match frame {
                Frame::Hello(hello) => self.hello(&hello),
                _ => {
                    self.error(None, "the first frame must be Hello");
                    false
                }
            };
        };
        match frame {
            Frame::Hello(_) => self.error(None, "Hello was already sent"),
            Frame::List => {
                let sessions = self.shared.all().iter().map(|s| s.info()).collect();
                self.send(&Frame::Sessions(sessions))
            }
            Frame::Create(create) => self.create(create),
            Frame::Attach { id } => self.attach(role, id),
            Frame::Detach { id } => {
                self.detach(id);
                // An idle input thread isn't needed until the next input.
                let idle = lock(&self.inputs).get(&id).is_some_and(|q| q.is_empty());
                if idle {
                    self.drop_input(id);
                }
                true
            }
            Frame::Input { id, bytes } => {
                self.queue_input(id, true, bytes);
                true
            }
            Frame::Write { id, bytes } => {
                self.queue_input(id, false, bytes);
                true
            }
            Frame::Resize(r) => {
                let owner = self.shared.resize_owner.load(Ordering::Acquire);
                if role == Role::Ui
                    && owner == self.id
                    && let Some(session) = self.shared.session(r.id)
                {
                    let dims = TermDims {
                        cols: r.cols.into(),
                        rows: r.rows.into(),
                    };
                    let cell = CellPx {
                        width: r.cell_w,
                        height: r.cell_h,
                    };
                    session.resize(dims, cell);
                }
                true
            }
            Frame::SetTheme { palette } => match theme_from_wire(&palette) {
                Some(theme) => {
                    // Table, then theme: the same order as `Shared::insert`.
                    let table = lock(&self.shared.sessions);
                    *lock(&self.shared.theme) = Some(theme);
                    for session in table.values() {
                        session.set_theme(theme);
                    }
                    true
                }
                None => self.error(None, "SetTheme: not a palette"),
            },
            Frame::SetMeta(meta) => {
                if let Some(session) = self.shared.session(meta.id) {
                    session.set_meta(&meta);
                }
                true
            }
            Frame::Close { id } => {
                self.drop_input(id);
                if let Some(session) = self.shared.session(id) {
                    session.close();
                }
                true
            }
            Frame::ReadText(r) => {
                let Some(scope) = text_scope(&r.scope) else {
                    let shown: String = r.scope.chars().take(64).collect();
                    return self.error(Some(r.id), format!("unknown scope {shown:?}"));
                };
                match self.shared.session(r.id) {
                    Some(session) => self.send(&Frame::Text(mux_proto::Text {
                        id: r.id,
                        text: session.text(scope),
                    })),
                    None => self.error(Some(r.id), format!("no session s{}", r.id)),
                }
            }
            Frame::Info => {
                // Counted first: no lock may be held across a send, which can wait on a client
                // that doesn't read.
                let sessions = lock(&self.shared.sessions).len() as u64;
                self.send(&Frame::DaemonInfo(DaemonInfo {
                    pid: std::process::id(),
                    version: VERSION.into(),
                    proto: PROTO_MAX,
                    uptime_secs: self.shared.started.elapsed().as_secs(),
                    sessions,
                    instance: Some(self.shared.instance),
                }))
            }
            Frame::Stop { force } => self.stop(force),
            // Daemon-to-client kinds, and kinds from a newer client: ignored.
            _ => true,
        }
    }

    /// Pass input to session `id` through this connection's input thread for it (started on
    /// first use), so a session whose child is behind holds up only its own input. This waits
    /// only when that session's queue is full (`SESSION_INPUT_QUEUE`).
    fn queue_input(&mut self, id: u64, typing: bool, bytes: Vec<u8>) {
        // A closed queue's thread has ended (or is ending): start over.
        let current = lock(&self.inputs).get(&id).filter(|q| !q.closed()).cloned();
        let queue = match current {
            Some(queue) => queue,
            None => {
                let Some(session) = self.shared.session(id).filter(|s| s.info().alive) else {
                    // Gone or ended: nothing can take it, and no thread is kept for it.
                    return self.drop_input(id);
                };
                let queue = Arc::new(InputQueue::default());
                let (draining, shared, weak, inputs) = (
                    queue.clone(),
                    self.shared.clone(),
                    Arc::downgrade(&session),
                    self.inputs.clone(),
                );
                self.shared.input_threads.fetch_add(1, Ordering::AcqRel);
                let spawned = std::thread::Builder::new()
                    .name("fuxx-daemon-input".into())
                    .spawn(move || {
                        deliver_input(&draining, &weak, &shared, &inputs, id);
                        shared.input_threads.fetch_sub(1, Ordering::AcqRel);
                    });
                if spawned.is_err() {
                    self.shared.input_threads.fetch_sub(1, Ordering::AcqRel);
                    log!("connection {}: no input thread for s{id}", self.id);
                    return deliver_now(&session, typing, &bytes);
                }
                lock(&self.inputs).insert(id, queue.clone());
                queue
            }
        };
        queue.push(typing, bytes);
    }

    /// Stop this connection's input thread for session `id`; it hands over what is queued
    /// without waiting, then ends.
    fn drop_input(&mut self, id: u64) {
        let queue = lock(&self.inputs).remove(&id);
        if let Some(queue) = queue {
            queue.close();
        }
    }

    fn hello(&mut self, hello: &Hello) -> bool {
        match mux_proto::negotiate(hello.proto_min, hello.proto_max) {
            Ok(proto) => {
                if self.stream.set_read_timeout(None).is_err() {
                    return false;
                }
                self.role = Some(hello.role);
                self.proto = proto;
                if hello.role == Role::Ui {
                    self.shared.ui_clients.fetch_add(1, Ordering::AcqRel);
                    self.shared.resize_owner.store(self.id, Ordering::Release);
                }
                let ok = self.send(&Frame::HelloOk(HelloOk {
                    proto,
                    daemon_version: VERSION.into(),
                    pid: std::process::id(),
                    instance: Some(self.shared.instance),
                }));
                // After the HelloOk: a banner click held for it follows it.
                if ok && hello.role == Role::Ui {
                    self.shared.window_attached(self.id, &self.out);
                }
                ok
            }
            Err(e) => {
                log!("connection {}: {e}", self.id);
                self.send(&Frame::Incompatible(IncompatibleInfo {
                    proto_min: PROTO_MIN,
                    proto_max: PROTO_MAX,
                }));
                false
            }
        }
    }

    fn create(&mut self, create: mux_proto::Create) -> bool {
        if self.shared.closing() {
            return self.error(None, "the daemon is exiting");
        }
        // Numbered before spawning, so a failed spawn still never reuses its number.
        let id = self.shared.next_id.fetch_add(1, Ordering::AcqRel);
        // The `program` as sent, or with none the login shell from the client's env; the env
        // is used as sent, except `FUXX_SESSION`: only the daemon knows the id.
        let mut spec = CreateSpec::from(create);
        session_env(&mut spec.env, id);
        match DaemonSession::spawn(id, spec) {
            Ok(session) => match self.shared.insert(id, Arc::new(session)) {
                Ok(()) => {
                    log!("s{id} created");
                    self.send(&Frame::Created { id })
                }
                Err(_) => self.error(None, "the daemon is exiting"),
            },
            Err(e) => self.error(None, format!("couldn't start a session: {e}")),
        }
    }

    /// Snapshot, then the session's frames. A UI client attaching takes resize authority.
    fn attach(&mut self, role: Role, id: u64) -> bool {
        if role == Role::Ui {
            self.shared.resize_owner.store(self.id, Ordering::Release);
        }
        let Some(session) = self.shared.session(id) else {
            return self.send(&Frame::Exited { id });
        };
        // Attaching again: let the old stream finish first, so it can't follow the new snapshot.
        self.detach(id);
        self.attached.retain(|_, (_, thread)| !thread.is_finished());
        let (sub, frames) = daemon_session::subscriber(self.id, QUEUE_CAPACITY);
        let snapshot = session.attach(sub);
        if !self.send(&Frame::Snapshot(snapshot)) {
            session.detach(self.id);
            return false;
        }
        let (out, exit_codes) = (self.out.clone(), self.exit_codes());
        let thread = std::thread::Builder::new()
            .name("fuxx-daemon-forward".into())
            .spawn(move || forward(&frames, &out, exit_codes));
        match thread {
            Ok(thread) => {
                self.attached.insert(id, (Arc::downgrade(&session), thread));
            }
            Err(e) => {
                session.detach(self.id);
                return self.error(Some(id), format!("couldn't attach: {e}"));
            }
        }
        // A child that ended before we subscribed sent its `ExitCode` and `Exited` to nobody:
        // stop the stream (it has nothing more to come) and send them, unless the stream just
        // did.
        if !session.info().alive {
            let exited = self.detach(id);
            if !exited {
                let code = session.exit_code();
                if self.exit_codes() && !self.send(&Frame::ExitCode { id, code }) {
                    return false;
                }
                return self.send(&Frame::Exited { id });
            }
        }
        true
    }

    /// Whether this client takes `ExitCode` frames (an older one doesn't know the kind).
    fn exit_codes(&self) -> bool {
        self.proto >= PROTO_PROGRAMS
    }

    /// Stop the session's stream to this client, after what it already queued. Returns
    /// whether that stream sent `Exited`.
    fn detach(&mut self, id: u64) -> bool {
        let Some((session, thread)) = self.attached.remove(&id) else {
            return false;
        };
        if let Some(session) = session.upgrade() {
            session.detach(self.id);
        }
        thread.join().unwrap_or(false)
    }

    /// Refuse while sessions live, unless `force`: then hang each one up. Then exit.
    fn stop(&mut self, force: bool) -> bool {
        let (exiting, sessions, infos) = self.shared.quit_for_stop(force);
        if !exiting {
            return self.send(&Frame::StopReply(StopReply {
                stopping: false,
                sessions: infos,
            }));
        }
        // `close` is the hang-up: SIGHUP to the child's process group, as closing a terminal
        // window does, then a kill after a short grace.
        std::thread::scope(|scope| {
            for session in &sessions {
                scope.spawn(|| session.close());
            }
        });
        log!(
            "stop requested ({} session(s) hung up); exiting",
            sessions.len()
        );
        drop(sessions);
        self.send(&Frame::StopReply(StopReply {
            stopping: true,
            sessions: infos,
        }));
        // Only now let the tick thread end the daemon, which closes every connection.
        self.out.flushed(FLUSH);
        self.shared.quit.store(true, Ordering::Release);
        true
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        if self.role == Some(Role::Ui) {
            self.shared.ui_clients.fetch_sub(1, Ordering::AcqRel);
            lock(&self.shared.windows).outs.remove(&self.id);
        }
        // Input threads hand over what is queued without waiting, then end.
        for (_, queue) in lock(&self.inputs).drain() {
            queue.close();
        }
        for (_, (session, _thread)) in self.attached.drain() {
            // Not joined: a forwarder may be waiting on a client that stopped reading; it ends
            // once the socket is shut below.
            if let Some(session) = session.upgrade() {
                session.detach(self.id);
            }
        }
        let _ = self.shared.resize_owner.compare_exchange(
            self.id,
            0,
            Ordering::AcqRel,
            Ordering::Acquire,
        );
        lock(&self.shared.conns).remove(&self.id);
        // Let a last reply (Incompatible, an error) reach the client before closing.
        self.out.flushed(FLUSH);
        let _ = self.stream.shutdown(std::net::Shutdown::Both);
    }
}

/// Why a daemon command failed.
#[derive(Debug)]
pub enum DaemonError {
    /// Nothing answers at the socket. Exit code 3.
    NotRunning(String),
    /// It answered, but not as expected.
    Failed(String),
}

impl std::fmt::Display for DaemonError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotRunning(m) | Self::Failed(m) => f.write_str(m),
        }
    }
}

/// A blocking client, for `fuxx daemon status|stop` (and tests).
pub struct Client {
    stream: UnixStream,
    decoder: Decoder,
}

impl Client {
    /// Connect and say `Hello` as `role`.
    pub fn connect(path: &Path, role: Role) -> Result<(Client, HelloOk), DaemonError> {
        let stream = UnixStream::connect(path).map_err(|e| {
            DaemonError::NotRunning(format!(
                "the fuxx daemon isn't running ({}: {e})",
                path.display()
            ))
        })?;
        let mut client = Client {
            stream,
            decoder: Decoder::new(),
        };
        let failed = |e: io::Error| DaemonError::Failed(format!("daemon handshake: {e}"));
        client
            .send(&Frame::Hello(Hello {
                proto_min: PROTO_MIN,
                proto_max: PROTO_MAX,
                app_version: VERSION.into(),
                role,
            }))
            .map_err(failed)?;
        match client.recv(Duration::from_secs(5)).map_err(failed)? {
            Frame::HelloOk(ok) => Ok((client, ok)),
            Frame::Incompatible(i) => Err(DaemonError::Failed(format!(
                "the running daemon speaks protocol {}..={}, this fuxx {PROTO_MIN}..={PROTO_MAX}",
                i.proto_min, i.proto_max
            ))),
            other => Err(DaemonError::Failed(format!(
                "unexpected handshake reply {other:?}"
            ))),
        }
    }

    pub fn send(&mut self, frame: &Frame) -> io::Result<()> {
        self.stream.write_all(&mux_proto::encode(frame))
    }

    /// The next frame, waiting up to `timeout`.
    pub fn recv(&mut self, timeout: Duration) -> io::Result<Frame> {
        let deadline = Instant::now() + timeout;
        let mut buf = [0u8; 64 * 1024];
        loop {
            if let Some(result) = self.decoder.next() {
                return result.map_err(io::Error::other);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(io::Error::new(
                    ErrorKind::TimedOut,
                    "no reply from the daemon",
                ));
            }
            self.stream.set_read_timeout(Some(left))?;
            match self.stream.read(&mut buf) {
                Ok(0) => {
                    return Err(io::Error::new(
                        ErrorKind::UnexpectedEof,
                        "the daemon closed the connection",
                    ));
                }
                Ok(n) => self.decoder.push(&buf[..n]),
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    return Err(io::Error::new(
                        ErrorKind::TimedOut,
                        "no reply from the daemon",
                    ));
                }
                Err(e) => return Err(e),
            }
        }
    }

    /// Send `frame` and return the first reply `pick` accepts (other frames are skipped).
    fn request<T>(
        &mut self,
        frame: &Frame,
        mut pick: impl FnMut(Frame) -> Option<T>,
    ) -> Result<T, DaemonError> {
        let lost = |e: io::Error| DaemonError::Failed(format!("lost the daemon: {e}"));
        self.send(frame).map_err(lost)?;
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.recv(left).map_err(lost)? {
                Frame::Error { message, .. } => return Err(DaemonError::Failed(message)),
                frame => {
                    if let Some(found) = pick(frame) {
                        return Ok(found);
                    }
                }
            }
        }
    }
}

/// Ask the daemon at `path` about itself.
pub fn info(path: &Path) -> Result<DaemonInfo, DaemonError> {
    let (mut client, _) = Client::connect(path, Role::Script)?;
    client.request(&Frame::Info, |f| match f {
        Frame::DaemonInfo(info) => Some(info),
        _ => None,
    })
}

/// Ask the daemon at `path` to exit (see `Connection::stop`).
pub fn stop(path: &Path, force: bool) -> Result<StopReply, DaemonError> {
    let (mut client, _) = Client::connect(path, Role::Script)?;
    client.request(&Frame::Stop { force }, |f| match f {
        Frame::StopReply(reply) => Some(reply),
        _ => None,
    })
}

/// `s3 (name)`, or `s3` when it has no name.
fn label(info: &SessionInfo) -> String {
    if info.name.is_empty() {
        format!("s{}", info.id)
    } else {
        format!("s{} ({})", info.id, info.name)
    }
}

/// `2h 3m 4s`, leading zero units dropped.
fn duration_text(secs: u64) -> String {
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    match (h, m) {
        (0, 0) => format!("{s}s"),
        (0, _) => format!("{m}m {s}s"),
        _ => format!("{h}h {m}m {s}s"),
    }
}

/// What `fuxx daemon status` prints.
fn render_info(info: &DaemonInfo) -> String {
    format!(
        "fuxx daemon is running\n  pid       {}\n  version   {}\n  protocol  {}\n  uptime    {}\n  sessions  {}",
        info.pid,
        info.version,
        info.proto,
        duration_text(info.uptime_secs),
        info.sessions
    )
}

/// `fuxx daemon run`: serve in the foreground until stopped or idle. Exit code.
pub fn run_command(path: &Path, host: Arc<dyn DaemonHost>) -> i32 {
    match start(path, IDLE_EXIT, host) {
        Ok(running) => {
            log!(
                "listening on {} (pid {}, version {VERSION}, protocol {PROTO_MIN}..={PROTO_MAX})",
                path.display(),
                std::process::id()
            );
            running.hear_banner_clicks();
            running.wait();
            0
        }
        Err(e) => {
            eprintln!("fuxx daemon: {e}");
            1
        }
    }
}

/// `fuxx daemon status`. Exit code: 0 running, 3 not running.
pub fn status_command(path: &Path) -> i32 {
    match info(path) {
        Ok(info) => {
            println!("{}", render_info(&info));
            0
        }
        Err(e @ DaemonError::NotRunning(_)) => {
            eprintln!("fuxx: {e}");
            3
        }
        Err(e) => {
            eprintln!("fuxx: {e}");
            1
        }
    }
}

/// `fuxx daemon stop [--force]`. Exit code: 0 stopped, 1 refused, 3 not running.
pub fn stop_command(path: &Path, force: bool) -> i32 {
    match stop(path, force) {
        Ok(reply) if reply.stopping => {
            // Wait (briefly) until it is really gone, so a following `status` agrees.
            let deadline = Instant::now() + Duration::from_secs(5);
            while UnixStream::connect(path).is_ok() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(50));
            }
            match reply.sessions.len() {
                0 => println!("fuxx daemon stopped"),
                n => println!("fuxx daemon stopped ({n} session(s) hung up)"),
            }
            0
        }
        Ok(reply) => {
            let names: Vec<String> = reply.sessions.iter().map(label).collect();
            eprintln!(
                "fuxx: the daemon still has {} live session(s): {}\n(close them first, or use `fuxx daemon stop --force` to hang them up)",
                names.len(),
                names.join(", ")
            );
            1
        }
        Err(e @ DaemonError::NotRunning(_)) => {
            eprintln!("fuxx: {e}");
            3
        }
        Err(e) => {
            eprintln!("fuxx: {e}");
            1
        }
    }
}

#[cfg(test)]
#[path = "daemon_tests.rs"]
mod tests;
