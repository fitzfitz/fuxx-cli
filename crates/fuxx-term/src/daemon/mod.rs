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
use crate::daemon_session::{CreateSpec, DaemonSession};
use crate::frame_queue::{self, FrameReceiver, QUEUE_CAPACITY};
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
    #[cfg(any(test, feature = "test-support"))]
    pub fn theme(&self) -> Option<TermColors> {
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

mod client;
mod conn;
mod input;
mod notify;

#[cfg(test)]
pub(crate) use client::info;
#[cfg(test)]
use client::*;
pub use client::{status_command, stop_command};
use conn::*;
use input::*;
#[cfg(any(test, feature = "test-support"))]
pub use notify::quiet;
use notify::*;
pub use notify::{DaemonHost, Terminal};

#[cfg(test)]
mod tests;
