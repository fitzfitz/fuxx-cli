//! M10a: the GUI's side of the daemon socket (study §2.3.2, §2.3.5). No GPUI.
//!
//! `DaemonClient::connect_or_spawn` connects to `fuxxd.sock`, starting `fuxx daemon run`
//! detached when nothing answers. Once connected:
//! - one reader thread decodes frames. Session frames (`Snapshot`, `Output`, `Resized`,
//!   `Status`, `Title`, `Bell`, `ExitCode`, `Exited`, `Resync`) go to that session's stream
//!   (`attach`).
//!   Replies (`Sessions`, `Created`, `Text`, `Error`) go to the waiting request: the daemon
//!   answers in the order it was asked, so requests queue in send order. `Show` (a click on
//!   one of the service's banners, M11c) goes to `shows`. The reader never waits on anything
//!   but the socket;
//! - one writer thread drains a bounded queue of encoded frames onto the socket. Senders wait
//!   while it is full (the daemon pushes back on input a child doesn't read).

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::ffi::{CString, OsStr, OsString, c_char, c_int, c_void};
use std::fs;
use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};

use crate::daemon;
use crate::pty::ShellEnv;
use crate::term_colors::TermColors;
use crate::term_dims::{CellPx, TermDims};
use fuxx_wire::daemon::{
    self as mux_proto, Create, Decoder, Frame, Hello, HelloOk, PROTO_MAX, PROTO_MIN,
    PROTO_PROGRAMS, Role, SessionInfo, SetMeta,
};

/// How long `connect_or_spawn` keeps trying after starting the daemon.
pub const SPAWN_WAIT: Duration = Duration::from_secs(2);

/// How long the daemon has to answer `Hello`.
const HANDSHAKE: Duration = Duration::from_secs(5);

/// How long a request (`List`, `Create`, `ReadText`) waits for its reply.
const REQUEST: Duration = Duration::from_secs(10);

/// Encoded frames that may wait for the writer; senders then wait.
const OUT_QUEUE: usize = 256;

/// Input is sent in frames of at most this many bytes.
const INPUT_CHUNK: usize = 64 * 1024;

/// Between connect attempts while the daemon starts.
const RETRY: Duration = Duration::from_millis(25);
/// Daemons started per `connect_or_spawn` at most (a new one only after the last one exited).
const SPAWNS: usize = 3;

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Why a session with a `program` (SSH) can't start on a version-1 daemon.
const NEEDS_PROTO_2: &str = "restart the background service to use SSH sessions (fuxx daemon stop)";

macro_rules! log {
    ($($arg:tt)*) => {
        eprintln!("[fuxx] daemon client: {}", format_args!($($arg)*))
    };
}

/// One frame of a session's stream: what `attach` hands back.
pub type SessionStream = Receiver<Frame>;

/// The running daemon speaks no protocol version this fuxx does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Incompatible {
    /// The daemon's `proto_min..=proto_max`.
    pub daemon: (u32, u32),
}

impl std::fmt::Display for Incompatible {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "the running fuxx daemon speaks protocol {}..={} and this fuxx {PROTO_MIN}..={PROTO_MAX}; \
             end it with `fuxx daemon stop` (its sessions end too), then try again",
            self.daemon.0, self.daemon.1
        )
    }
}

impl std::error::Error for Incompatible {}

/// The `Incompatible` inside `e`, if that is why connecting failed.
#[cfg(test)] // the GUI shows the error's own text
pub fn incompatible(e: &io::Error) -> Option<&Incompatible> {
    e.get_ref()?.downcast_ref()
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The GUI's connection to the daemon. Share it (`Arc`); dropping the last one closes it
/// (after the writer has sent what was queued, e.g. the `Detach`es of closing views).
pub struct DaemonClient {
    out: SyncSender<Vec<u8>>,
    routes: Arc<Mutex<Routes>>,
    /// Held while queueing a request and its `pending` entry, so both are in the same order.
    requests: Mutex<()>,
    stream: Arc<UnixStream>,
    hello: HelloOk,
}

impl DaemonClient {
    /// Connect to the daemon at `socket`; when nothing answers, start `exe daemon run` detached
    /// and keep trying for `SPAWN_WAIT`.
    pub fn connect_or_spawn(socket: &Path, exe: &Path) -> io::Result<Arc<Self>> {
        let home = fuxx_base::paths::home()
            .ok_or_else(|| io::Error::new(ErrorKind::NotFound, "$HOME is unset"))?;
        Self::connect_or_spawn_with(socket, exe, &daemon::log_path(&home), SPAWN_WAIT)
    }

    /// `connect_or_spawn` with the log file and the wait spelled out (tests).
    pub fn connect_or_spawn_with(
        socket: &Path,
        exe: &Path,
        log: &Path,
        wait: Duration,
    ) -> io::Result<Arc<Self>> {
        match Self::connect(socket) {
            Err(e) if respawnable(&e) => {}
            done => return done,
        }
        let deadline = Instant::now() + wait;
        let mut spawns = 0;
        let mut started: Option<Arc<AtomicBool>> = None;
        loop {
            // Again only once the last one has exited: one started while an old daemon was
            // still exiting found the socket taken and quit. One still starting is waited for.
            if spawns < SPAWNS
                && started
                    .as_ref()
                    .is_none_or(|exited| exited.load(Ordering::Acquire))
            {
                started = Some(spawn(exe, socket, log)?);
                spawns += 1;
            }
            std::thread::sleep(RETRY);
            match Self::connect(socket) {
                Err(e) if respawnable(&e) && Instant::now() < deadline => {}
                done => return done,
            }
        }
    }

    /// Connect to a daemon already listening at `socket` and say `Hello` as the UI.
    pub fn connect(socket: &Path) -> io::Result<Arc<Self>> {
        let mut stream = UnixStream::connect(socket)?;
        let (hello, decoder) = handshake(&mut stream)?;
        let stream = Arc::new(stream);
        let routes = Arc::new(Mutex::new(Routes::default()));
        let (out, frames) = mpsc::sync_channel::<Vec<u8>>(OUT_QUEUE);
        let writing = stream.clone();
        std::thread::Builder::new()
            .name("fuxx-client-write".into())
            .spawn(move || write_loop(&writing, &frames))?;
        let (reading, routing) = (stream.clone(), routes.clone());
        std::thread::Builder::new()
            .name("fuxx-client-read".into())
            .spawn(move || read_loop(&reading, decoder, &routing))?;
        Ok(Arc::new(Self {
            out,
            routes,
            requests: Mutex::new(()),
            stream,
            hello,
        }))
    }

    /// The protocol version agreed with the daemon.
    pub fn proto(&self) -> u32 {
        self.hello.proto
    }

    /// The daemon's process id.
    pub fn pid(&self) -> u32 {
        self.hello.pid
    }

    /// The connection is gone (the daemon exited or closed it).
    pub fn is_closed(&self) -> bool {
        lock(&self.routes).closed
    }

    /// The daemon's random instance id (`None` from an older daemon).
    pub fn instance(&self) -> Option<u64> {
        self.hello.instance
    }

    /// The sessions to show for clicks on the service's banners (`Show`, M11c), each the
    /// session's id. One that came before this was called (as right after `Hello`, for a click
    /// that opened fuxx) comes first; only the latest such one is kept. A later call takes them
    /// over and the earlier stream ends; it also ends with the connection.
    pub fn shows(&self) -> UnboundedReceiver<u64> {
        let (to, shows) = unbounded();
        let mut routes = lock(&self.routes);
        if let Shows::Kept(Some(id)) = routes.shows {
            let _ = to.unbounded_send(id);
        }
        routes.shows = if routes.closed {
            Shows::Kept(None)
        } else {
            Shows::To(to)
        };
        shows
    }

    /// Every session the daemon has.
    pub fn list(&self) -> io::Result<Vec<SessionInfo>> {
        match self.request(&Frame::List, Expect::Sessions)? {
            Frame::Sessions(sessions) => Ok(sessions),
            other => Err(unexpected(&other)),
        }
    }

    /// `create` on its own thread, for callers that must not wait (the UI thread): the id
    /// arrives on the returned channel (`.await` it).
    pub fn create_in_background(
        self: &Arc<Self>,
        create: Create,
    ) -> futures::channel::oneshot::Receiver<io::Result<u64>> {
        let (done, id) = futures::channel::oneshot::channel();
        let client = self.clone();
        let spawned = std::thread::Builder::new()
            .name("fuxx-daemon-create".into())
            .spawn(move || {
                let _ = done.send(client.create(create));
            });
        if let Err(e) = spawned {
            log!("no thread to create a session: {e}");
        }
        id
    }

    /// Start a session; its id. Waits for the daemon: not on the UI thread
    /// (`create_in_background`). A `program` needs protocol 2: a version-1 daemon would ignore
    /// it and start a login shell instead, so it is refused here.
    pub fn create(&self, create: Create) -> io::Result<u64> {
        if create.program.is_some() && self.proto() < PROTO_PROGRAMS {
            return Err(io::Error::new(ErrorKind::Unsupported, NEEDS_PROTO_2));
        }
        // The session's temp folder is the daemon's until its shell claims it (an older daemon never does), so a
        // sweep never takes a live background shell's folder.
        let tmpdir = create.env.get("TMPDIR").map(std::ffi::OsStr::new);
        crate::pty::claim_temp(tmpdir, self.pid());
        match self.request(&Frame::Create(create), Expect::Created)? {
            Frame::Created { id } => Ok(id),
            other => Err(unexpected(&other)),
        }
    }

    /// Start receiving session `id`'s frames: a `Snapshot`, then everything after it. Asking
    /// again (after a `Resync` or a gap) brings a new `Snapshot` on the same stream. One stream
    /// per session: attaching again replaces it.
    #[cfg(test)] // views use `route` + `reattach`
    pub fn attach(&self, id: u64) -> (u64, SessionStream) {
        let route = self.route(id);
        self.reattach(id);
        route
    }

    /// Register session `id`'s stream without asking for it yet (no socket I/O, so fine on
    /// the UI thread); `reattach` asks. Returns the stream's token for `detach`.
    pub fn route(&self, id: u64) -> (u64, SessionStream) {
        let (tx, rx) = mpsc::channel();
        let mut routes = lock(&self.routes);
        routes.next_token += 1;
        let token = routes.next_token;
        if !routes.closed {
            routes.sessions.insert(id, (token, tx));
        }
        (token, rx)
    }

    /// Ask for a fresh `Snapshot` on session `id`'s existing stream.
    pub fn reattach(&self, id: u64) {
        self.send(&Frame::Attach { id });
    }

    /// Stop session `id`'s stream `token`; the session keeps running. A stale token (the
    /// stream was replaced by a later `attach`) does nothing.
    pub fn detach(&self, id: u64, token: u64) {
        {
            let mut routes = lock(&self.routes);
            match routes.sessions.get(&id) {
                Some((current, _)) if *current == token => {
                    routes.sessions.remove(&id);
                }
                _ => return,
            }
        }
        self.send(&Frame::Detach { id });
    }

    /// Bytes for session `id`'s program (keystrokes, paste, mouse reports).
    pub fn input(&self, id: u64, bytes: &[u8]) {
        for chunk in bytes.chunks(INPUT_CHUNK) {
            self.send(&Frame::Input {
                id,
                bytes: chunk.to_vec(),
            });
        }
    }

    /// Bytes for session `id`'s program that aren't typing (mouse reports): the daemon's
    /// status tracker doesn't count them.
    pub fn write(&self, id: u64, bytes: &[u8]) {
        for chunk in bytes.chunks(INPUT_CHUNK) {
            self.send(&Frame::Write {
                id,
                bytes: chunk.to_vec(),
            });
        }
    }

    pub fn resize(&self, id: u64, dims: TermDims, cell: CellPx) {
        let cells = |n: usize| u16::try_from(n).unwrap_or(u16::MAX);
        self.send(&Frame::Resize(mux_proto::Resize {
            id,
            cols: cells(dims.cols),
            rows: cells(dims.rows),
            cell_w: cell.width,
            cell_h: cell.height,
        }));
    }

    /// The colours the daemon answers OSC 4/10/11/12 queries with, for every session.
    pub fn set_theme(&self, theme: &TermColors) {
        self.send(&Frame::SetTheme {
            palette: daemon::theme_to_wire(theme),
        });
    }

    pub fn set_meta(&self, meta: SetMeta) {
        self.send(&Frame::SetMeta(meta));
    }

    /// End session `id` (its stream then gets `Exited`).
    pub fn close(&self, id: u64) {
        self.send(&Frame::Close { id });
    }

    /// The daemon's text of session `id`: `screen`, `all` or `last:N`.
    #[allow(dead_code)] // for scripting while the window is closed (a later step)
    pub fn read_text(&self, id: u64, scope: &str) -> io::Result<String> {
        let read = mux_proto::ReadText {
            id,
            scope: scope.into(),
        };
        match self.request(&Frame::ReadText(read), Expect::Text(id))? {
            Frame::Text(t) => Ok(t.text),
            other => Err(unexpected(&other)),
        }
    }

    /// Queue `frame` for the writer, waiting while the queue is full. False once the
    /// connection is gone.
    fn send(&self, frame: &Frame) -> bool {
        self.out.send(mux_proto::encode(frame)).is_ok()
    }

    /// Send `frame` and wait for its reply (an `Error` reply is returned as `Err`).
    fn request(&self, frame: &Frame, expect: Expect) -> io::Result<Frame> {
        let (reply, answer) = mpsc::channel();
        {
            let _order = lock(&self.requests);
            {
                let mut routes = lock(&self.routes);
                if routes.closed {
                    return Err(gone());
                }
                routes.pending.push_back(Pending { expect, reply });
            }
            if !self.send(frame) {
                return Err(gone());
            }
        }
        match answer.recv_timeout(REQUEST) {
            Ok(Frame::Error { message, .. }) => Err(io::Error::other(message)),
            Ok(frame) => Ok(frame),
            Err(mpsc::RecvTimeoutError::Timeout) => Err(io::Error::new(
                ErrorKind::TimedOut,
                "the fuxx daemon didn't answer",
            )),
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(gone()),
        }
    }
}

impl Drop for DaemonClient {
    fn drop(&mut self) {
        // The writer ends once `out` is dropped, after writing what is queued, and shuts the
        // socket; the reader then sees EOF. Shut reading now so the reader doesn't wait for it.
        let _ = self.stream.shutdown(std::net::Shutdown::Read);
    }
}

fn gone() -> io::Error {
    io::Error::new(ErrorKind::BrokenPipe, "lost the fuxx daemon")
}

fn unexpected(frame: &Frame) -> io::Error {
    io::Error::other(format!("unexpected reply from the fuxx daemon: {frame:?}"))
}

/// The environment for a new daemon session: ours (or `shell.base`) with `shell` applied (the
/// daemon never uses its own, study §2.3.7 trap 2).
pub fn create_env(shell: &ShellEnv) -> BTreeMap<String, String> {
    let mut env: BTreeMap<String, String> = match &shell.base {
        Some(base) => base.iter().cloned().collect(),
        None => std::env::vars_os()
            .map(|(k, v)| {
                (
                    k.to_string_lossy().into_owned(),
                    v.to_string_lossy().into_owned(),
                )
            })
            .collect(),
    };
    for key in &shell.remove {
        env.remove(*key);
    }
    for (key, value) in &shell.set {
        env.insert(key.clone(), value.clone());
    }
    env
}

/// Whether a failed connect means "no live daemon here, start one": nothing at the path, a
/// stale socket file, or a daemon that hung up during the handshake (it was exiting).
pub fn respawnable(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        ErrorKind::NotFound
            | ErrorKind::ConnectionRefused
            | ErrorKind::UnexpectedEof
            | ErrorKind::ConnectionReset
            | ErrorKind::BrokenPipe
    )
}

mod spawn;
mod stream;

pub use spawn::spawn_detached;
use spawn::*;
use stream::*;

#[cfg(any(test, feature = "test-support"))]
pub mod test_support;

#[cfg(test)]
mod tests;
