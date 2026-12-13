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

/// The reply a request waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Expect {
    Sessions,
    Created,
    Text(u64),
}

impl Expect {
    /// Whether `frame` is this request's reply. An `Error` answers a `Create` (no id) or a
    /// `ReadText` (its session's id).
    ///
    /// Limitation: the daemon also sends id-less `Error`s for a bad `SetTheme` palette or a
    /// second `Hello`, and those would be taken as the pending `Create`'s reply. This client
    /// never sends either (`set_theme` always sends a valid palette).
    fn answered_by(self, frame: &Frame) -> bool {
        match (self, frame) {
            (Expect::Sessions, Frame::Sessions(_)) | (Expect::Created, Frame::Created { .. }) => {
                true
            }
            (Expect::Text(id), Frame::Text(t)) => t.id == id,
            (Expect::Created, Frame::Error { id: None, .. }) => true,
            (Expect::Text(id), Frame::Error { id: Some(e), .. }) => *e == id,
            _ => false,
        }
    }
}

struct Pending {
    expect: Expect,
    reply: Sender<Frame>,
}

/// What the reader thread routes to.
#[derive(Default)]
struct Routes {
    /// Per attached session, its stream and the token `route` gave it.
    sessions: HashMap<u64, (u64, Sender<Frame>)>,
    /// The next token.
    next_token: u64,
    /// Requests waiting for a reply, in the order they were sent.
    pending: VecDeque<Pending>,
    /// Where `Show` frames go.
    shows: Shows,
    /// The connection is gone: nothing more will be routed.
    closed: bool,
}

/// Where `Show` frames go: kept (only the latest) until something listens (`shows`), then to it.
enum Shows {
    Kept(Option<u64>),
    To(UnboundedSender<u64>),
}

impl Default for Shows {
    fn default() -> Self {
        Shows::Kept(None)
    }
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

/// Say `Hello` and read the answer. EOF here means the daemon is going away (respawnable).
fn handshake(stream: &mut UnixStream) -> io::Result<(HelloOk, Decoder)> {
    // macOS refuses socket options (EINVAL) once the peer has hung up: that is EOF too.
    let hung_up = |e: io::Error| match e.kind() {
        ErrorKind::InvalidInput => io::Error::new(
            ErrorKind::UnexpectedEof,
            "the fuxx daemon closed the connection during the handshake",
        ),
        _ => e,
    };
    stream.set_read_timeout(Some(HANDSHAKE)).map_err(hung_up)?;
    let hello = Frame::Hello(Hello {
        proto_min: PROTO_MIN,
        proto_max: PROTO_MAX,
        app_version: VERSION.into(),
        role: Role::Ui,
    });
    stream.write_all(&mux_proto::encode(&hello))?;
    let deadline = Instant::now() + HANDSHAKE;
    let mut decoder = Decoder::new();
    let mut buf = [0u8; 4096];
    loop {
        if let Some(frame) = decoder.next() {
            return match frame.map_err(io::Error::other)? {
                Frame::HelloOk(ok) => {
                    stream.set_read_timeout(None).map_err(hung_up)?;
                    Ok((ok, decoder))
                }
                Frame::Incompatible(i) => Err(io::Error::new(
                    ErrorKind::Unsupported,
                    Incompatible {
                        daemon: (i.proto_min, i.proto_max),
                    },
                )),
                other => Err(io::Error::other(format!(
                    "unexpected handshake reply from the fuxx daemon: {other:?}"
                ))),
            };
        }
        let timed_out =
            || io::Error::new(ErrorKind::TimedOut, "the fuxx daemon didn't answer Hello");
        if Instant::now() >= deadline {
            return Err(timed_out());
        }
        match stream.read(&mut buf) {
            Ok(0) => return Err(hung_up(io::Error::from(ErrorKind::InvalidInput))),
            Ok(n) => decoder.push(&buf[..n]),
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) if e.kind() == ErrorKind::WouldBlock => return Err(timed_out()),
            Err(e) => return Err(e),
        }
    }
}

/// Write queued frames until every sender is gone or the socket fails, then shut the socket.
fn write_loop(stream: &UnixStream, frames: &Receiver<Vec<u8>>) {
    for bytes in frames {
        if (&*stream).write_all(&bytes).is_err() {
            break;
        }
    }
    let _ = stream.shutdown(std::net::Shutdown::Both);
}

/// Decode frames and route them until the socket ends. Never waits on anything else: every
/// route is an unbounded channel.
fn read_loop(stream: &UnixStream, mut decoder: Decoder, routes: &Mutex<Routes>) {
    let mut buf = vec![0u8; 64 * 1024];
    'read: loop {
        while let Some(result) = decoder.next() {
            match result {
                Ok(frame) => route(routes, frame),
                Err(e @ mux_proto::ProtoError::BadLength(_)) => {
                    log!("{e}; closing the connection");
                    break 'read;
                }
                Err(e) => log!("skipped a frame: {e}"),
            }
        }
        match (&*stream).read(&mut buf) {
            Ok(0) => break,
            Ok(n) => decoder.push(&buf[..n]),
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
    // Every stream and waiting request ends: their receivers see the disconnect.
    let mut routes = lock(routes);
    routes.closed = true;
    routes.sessions.clear();
    routes.pending.clear();
    routes.shows = Shows::Kept(None);
    drop(routes);
    let _ = stream.shutdown(std::net::Shutdown::Both);
}

/// The session a daemon-to-client frame is about, for the ones that go to a session's stream.
fn session_of(frame: &Frame) -> Option<u64> {
    match frame {
        Frame::Snapshot(s) => Some(s.id),
        Frame::Resized(r) => Some(r.id),
        Frame::Output { id, .. }
        | Frame::Status { id, .. }
        | Frame::Title { id, .. }
        | Frame::Bell { id }
        | Frame::ExitCode { id, .. }
        | Frame::Exited { id }
        | Frame::Resync { id } => Some(*id),
        _ => None,
    }
}

fn route(routes: &Mutex<Routes>, frame: Frame) {
    let mut routes = lock(routes);
    if let Some(id) = session_of(&frame) {
        let exited = matches!(frame, Frame::Exited { .. });
        if let Some((_, stream)) = routes.sessions.get(&id)
            && (stream.send(frame).is_err() || exited)
        {
            // Nothing more comes after Exited; a dropped receiver wants nothing more.
            routes.sessions.remove(&id);
        }
        return;
    }
    match frame {
        Frame::Sessions(_) | Frame::Created { .. } | Frame::Text(_) | Frame::Error { .. } => {
            if routes
                .pending
                .front()
                .is_some_and(|p| p.expect.answered_by(&frame))
            {
                let pending = routes.pending.pop_front().expect("checked");
                let _ = pending.reply.send(frame); // the requester may have timed out
            } else if let Frame::Error { id, message } = frame {
                log!("daemon error (session {id:?}): {message}");
            } else {
                log!("a reply nobody asked for: {frame:?}");
            }
        }
        Frame::Show { id } => {
            if let Shows::To(to) = &routes.shows
                && to.unbounded_send(id).is_ok()
            {
                return;
            }
            // Nothing listens (yet): keep it for `shows`.
            routes.shows = Shows::Kept(Some(id));
        }
        // `DaemonInfo`, `StopReply` (never asked here), and kinds from a newer daemon.
        _ => {}
    }
}

/// Start `exe daemon run` detached (its own session, output to `log`) for `socket`, and reap
/// it when it exits so it never lingers as a zombie of this process. The flag turns true then.
fn spawn(exe: &Path, socket: &Path, log: &Path) -> io::Result<Arc<AtomicBool>> {
    let env = [("FUXX_DAEMON_SOCKET", socket.as_os_str())];
    let pid = spawn_detached(exe, &["daemon", "run"], log, &env).map_err(io::Error::other)?;
    log!("started the fuxx daemon (pid {pid})");
    let exited = Arc::new(AtomicBool::new(false));
    let reaped = exited.clone();
    let _ = std::thread::Builder::new()
        .name("fuxx-daemon-reap".into())
        .spawn(move || {
            let mut status: c_int = 0;
            // SAFETY: `pid` is our own child; `status` is a valid out pointer.
            while unsafe { waitpid(pid, &mut status, 0) } == -1
                && io::Error::last_os_error().kind() == ErrorKind::Interrupted
            {}
            reaped.store(true, Ordering::Release);
        });
    Ok(exited)
}

/// `POSIX_SPAWN_SETSID` (sys/spawn.h in the macOS SDK).
const POSIX_SPAWN_SETSID: i16 = 0x0400;
/// `POSIX_SPAWN_CLOEXEC_DEFAULT` (Apple): only the file actions' descriptors are inherited.
const POSIX_SPAWN_CLOEXEC_DEFAULT: i16 = 0x4000;
const O_RDONLY: c_int = 0x0;
const O_WRONLY: c_int = 0x1;
const O_APPEND: c_int = 0x8;
const O_CREAT: c_int = 0x200;

/// Start `exe args…` detached: in its own session (`POSIX_SPAWN_SETSID`), stdin from
/// `/dev/null`, stdout and stderr appended to `log` (its folder is created), every other file
/// descriptor closed (`POSIX_SPAWN_CLOEXEC_DEFAULT`), and fuxx's environment with `env`
/// overriding. Returns the pid. The caller reaps it.
pub(crate) fn spawn_detached(
    exe: &Path,
    args: &[&str],
    log: &Path,
    env: &[(&str, &OsStr)],
) -> Result<c_int, String> {
    if let Some(folder) = log.parent() {
        fs::create_dir_all(folder).map_err(|e| format!("create log folder: {e}"))?;
    }
    let c = |s: &[u8]| CString::new(s).map_err(|e| e.to_string());
    let exe_c = c(exe.as_os_str().as_bytes())?;
    let log_c = c(log.as_os_str().as_bytes())?;
    let null_c = c(b"/dev/null")?;
    let args_c = args
        .iter()
        .map(|a| c(a.as_bytes()))
        .collect::<Result<Vec<_>, _>>()?;
    let mut argv: Vec<*mut c_char> = vec![exe_c.as_ptr() as *mut c_char];
    argv.extend(args_c.iter().map(|a| a.as_ptr() as *mut c_char));
    argv.push(std::ptr::null_mut());
    let mut vars: Vec<(OsString, OsString)> = std::env::vars_os()
        .filter(|(key, _)| !env.iter().any(|(k, _)| OsStr::new(k) == key))
        .collect();
    vars.extend(
        env.iter()
            .map(|(k, v)| (OsString::from(k), v.to_os_string())),
    );
    let env_c = vars
        .iter()
        .map(|(k, v)| c(&[k.as_bytes(), b"=", v.as_bytes()].concat()))
        .collect::<Result<Vec<_>, _>>()?;
    let mut envp: Vec<*const c_char> = env_c.iter().map(|e| e.as_ptr()).collect();
    envp.push(std::ptr::null());

    let mut pid: c_int = 0;
    // SAFETY: the CStrings, argv and envp outlive the posix_spawn call; argv and envp are
    // null-terminated; the attr and file-actions objects are initialised before use and
    // destroyed exactly once.
    let rc = unsafe {
        let mut attr: *mut c_void = std::ptr::null_mut();
        let mut fa: *mut c_void = std::ptr::null_mut();
        posix_spawnattr_init(&mut attr);
        posix_spawn_file_actions_init(&mut fa);
        posix_spawnattr_setflags(&mut attr, POSIX_SPAWN_SETSID | POSIX_SPAWN_CLOEXEC_DEFAULT);
        posix_spawn_file_actions_addopen(&mut fa, 0, null_c.as_ptr(), O_RDONLY, 0);
        posix_spawn_file_actions_addopen(
            &mut fa,
            1,
            log_c.as_ptr(),
            O_WRONLY | O_CREAT | O_APPEND,
            0o644,
        );
        posix_spawn_file_actions_adddup2(&mut fa, 1, 2);
        let rc = posix_spawn(
            &mut pid,
            exe_c.as_ptr(),
            &fa,
            &attr,
            argv.as_ptr(),
            envp.as_ptr(),
        );
        posix_spawn_file_actions_destroy(&mut fa);
        posix_spawnattr_destroy(&mut attr);
        rc
    };
    if rc != 0 {
        return Err(format!(
            "posix_spawn failed: {}",
            io::Error::from_raw_os_error(rc)
        ));
    }
    Ok(pid)
}

// libSystem. On macOS both `posix_spawn_file_actions_t` and `posix_spawnattr_t` are opaque
// pointers.
unsafe extern "C" {
    fn waitpid(pid: c_int, status: *mut c_int, options: c_int) -> c_int;
    fn posix_spawn(
        pid: *mut c_int,
        path: *const c_char,
        file_actions: *const *mut c_void,
        attr: *const *mut c_void,
        argv: *const *mut c_char,
        envp: *const *const c_char,
    ) -> c_int;
    fn posix_spawn_file_actions_init(fa: *mut *mut c_void) -> c_int;
    fn posix_spawn_file_actions_destroy(fa: *mut *mut c_void) -> c_int;
    fn posix_spawn_file_actions_addopen(
        fa: *mut *mut c_void,
        fd: c_int,
        path: *const c_char,
        oflag: c_int,
        mode: u16,
    ) -> c_int;
    fn posix_spawn_file_actions_adddup2(fa: *mut *mut c_void, fd: c_int, newfd: c_int) -> c_int;
    fn posix_spawnattr_init(attr: *mut *mut c_void) -> c_int;
    fn posix_spawnattr_destroy(attr: *mut *mut c_void) -> c_int;
    fn posix_spawnattr_setflags(attr: *mut *mut c_void, flags: i16) -> c_int;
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
pub(crate) fn respawnable(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        ErrorKind::NotFound
            | ErrorKind::ConnectionRefused
            | ErrorKind::UnexpectedEof
            | ErrorKind::ConnectionReset
            | ErrorKind::BrokenPipe
    )
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::daemon::{self, Running};
    use futures::channel::mpsc::TryRecvError;
    use fuxx_wire::daemon::{CellPx as WireCell, Decoder, Dims, encode};
    use std::io::{Read, Write};
    use std::os::unix::net::UnixListener;
    use std::path::PathBuf;
    use std::time::Instant;

    /// A fresh socket path in its own temp folder.
    pub(crate) fn temp_sock(name: &str) -> PathBuf {
        let dir = fuxx_base::test_temp::dir(&format!("fuxxc-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("d.sock")
    }

    /// An in-process daemon at a temp socket.
    pub(crate) fn daemon(name: &str) -> (Running, PathBuf) {
        let path = temp_sock(name);
        (
            daemon::start(&path, daemon::IDLE_EXIT, daemon::quiet()).unwrap(),
            path,
        )
    }

    #[test]
    fn every_daemon_has_its_own_instance_id() {
        let (_a, a_path) = daemon("inst-a");
        let (_b, b_path) = daemon("inst-b");
        let a = DaemonClient::connect(&a_path).unwrap();
        let b = DaemonClient::connect(&b_path).unwrap();
        // Same process (in-process daemons), so the pid can't tell them apart.
        assert_eq!(a.pid(), b.pid());
        assert!(a.instance().is_some() && b.instance().is_some());
        assert_ne!(a.instance(), b.instance());
        // Stable for one daemon, and `fuxx daemon status` reports the same one.
        assert_eq!(
            DaemonClient::connect(&a_path).unwrap().instance(),
            a.instance()
        );
        assert_eq!(daemon::info(&a_path).unwrap().instance, a.instance());
    }

    /// `Create` for `/bin/sh` with a `$ ` prompt: quick and the same everywhere.
    pub(crate) fn sh_create(cols: u16, rows: u16) -> Create {
        let mut env: BTreeMap<String, String> = std::env::vars().collect();
        env.insert("SHELL".into(), "/bin/sh".into());
        env.insert("PS1".into(), "$ ".into());
        Create {
            cwd: None,
            startup: None,
            env,
            dims: Dims { cols, rows },
            cell_px: WireCell { w: 8, h: 16 },
            name: None,
            project: None,
            preset: None,
            program: None,
        }
    }

    /// Frames from `stream` until `stop` matches; panics after 5 s.
    fn recv_until(stream: &SessionStream, mut stop: impl FnMut(&Frame) -> bool) -> Vec<Frame> {
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut frames = Vec::new();
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match stream.recv_timeout(left) {
                Ok(f) => {
                    let done = stop(&f);
                    frames.push(f);
                    if done {
                        return frames;
                    }
                }
                Err(e) => panic!("{e} after {frames:?}"),
            }
        }
    }

    #[test]
    fn create_list_attach_read_and_close() {
        let (_d, path) = daemon("basic");
        let client = DaemonClient::connect(&path).unwrap();
        let id = client.create(sh_create(40, 5)).unwrap();
        assert_eq!(id, 1);
        assert_eq!(
            client
                .list()
                .unwrap()
                .iter()
                .map(|s| s.id)
                .collect::<Vec<_>>(),
            [1]
        );
        let (_, stream) = client.attach(id);
        let first = stream.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(
            matches!(first, Frame::Snapshot(ref s) if s.id == id),
            "{first:?}"
        );
        client.input(id, b"echo $((6*7))X\r");
        recv_until(
            &stream,
            |f| matches!(f, Frame::Output { bytes, .. } if String::from_utf8_lossy(bytes).contains("42X")),
        );
        let deadline = Instant::now() + Duration::from_secs(5);
        while !client.read_text(id, "screen").unwrap().contains("42X") {
            assert!(Instant::now() < deadline, "ReadText never showed it");
            std::thread::sleep(Duration::from_millis(20));
        }
        client.close(id);
        recv_until(&stream, |f| matches!(f, Frame::Exited { id: 1 }));
        // The route ends with Exited.
        assert!(stream.recv_timeout(Duration::from_secs(5)).is_err());
    }

    #[test]
    fn a_failed_request_keeps_later_replies_in_step() {
        let (_d, path) = daemon("errors");
        let client = DaemonClient::connect(&path).unwrap();
        // Zero size: the daemon refuses with an id-less Error.
        assert!(client.create(sh_create(0, 0)).is_err());
        assert!(client.read_text(99, "screen").is_err()); // no such session
        let id = client.create(sh_create(40, 5)).unwrap();
        assert!(client.read_text(id, "nonsense").is_err()); // bad scope
        assert_eq!(client.list().unwrap()[0].id, id);
        assert!(client.read_text(id, "screen").is_ok());
    }

    #[test]
    fn requests_from_many_threads_get_their_own_replies() {
        let (_d, path) = daemon("threads");
        let client = DaemonClient::connect(&path).unwrap();
        let a = client.create(sh_create(40, 5)).unwrap();
        let b = client.create(sh_create(40, 5)).unwrap();
        for (id, word) in [(a, "alpha"), (b, "bravo")] {
            client.input(id, format!("echo {word}{word}\r").as_bytes());
        }
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| {
                    for _ in 0..20 {
                        assert_eq!(client.list().unwrap().len(), 2);
                        let deadline = Instant::now() + Duration::from_secs(5);
                        loop {
                            let ta = client.read_text(a, "screen").unwrap();
                            let tb = client.read_text(b, "screen").unwrap();
                            assert!(!ta.contains("bravobravo") && !tb.contains("alphaalpha"));
                            if ta.contains("alphaalpha") && tb.contains("bravobravo") {
                                break;
                            }
                            assert!(Instant::now() < deadline);
                        }
                    }
                });
            }
        });
    }

    /// A listener that answers the first connection's Hello with `reply`.
    fn fake_daemon(path: &Path, reply: Option<Frame>) -> std::thread::JoinHandle<()> {
        let listener = UnixListener::bind(path).unwrap();
        std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut buf = [0u8; 4096];
            let mut decoder = Decoder::new();
            while decoder.next().is_none() {
                let n = s.read(&mut buf).unwrap();
                decoder.push(&buf[..n]);
            }
            if let Some(reply) = reply {
                s.write_all(&encode(&reply)).unwrap();
            }
            // Dropping `s` closes it: with no reply that is EOF in the handshake.
        })
    }

    #[test]
    fn an_incompatible_daemon_is_a_clear_error() {
        let path = temp_sock("incompat");
        let fake = fake_daemon(
            &path,
            Some(Frame::Incompatible(fuxx_wire::daemon::IncompatibleInfo {
                proto_min: 7,
                proto_max: 9,
            })),
        );
        let err = DaemonClient::connect(&path).err().expect("must fail");
        fake.join().unwrap();
        assert_eq!(
            incompatible(&err),
            Some(&Incompatible { daemon: (7, 9) }),
            "{err:?}"
        );
        assert!(!respawnable(&err));
        let text = err.to_string();
        assert!(
            text.contains("7..=9") && text.contains("fuxx daemon stop"),
            "{text}"
        );
    }

    #[test]
    fn proto_1_daemon_refuses_a_program() {
        let (_d, current) = daemon("proto2");
        assert_eq!(DaemonClient::connect(&current).unwrap().proto(), PROTO_MAX);
        // A version-1 daemon: says HelloOk with proto 1, then holds the connection.
        let path = temp_sock("proto1");
        let listener = UnixListener::bind(&path).unwrap();
        let fake = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut buf = [0u8; 4096];
            let mut decoder = Decoder::new();
            while decoder.next().is_none() {
                let n = s.read(&mut buf).unwrap();
                decoder.push(&buf[..n]);
            }
            let ok = Frame::HelloOk(HelloOk {
                proto: 1,
                daemon_version: "0.1".into(),
                pid: 1,
                instance: None,
            });
            s.write_all(&encode(&ok)).unwrap();
            // Whatever comes, until the client hangs up.
            let _ = s.read_to_end(&mut Vec::new());
        });
        let client = DaemonClient::connect(&path).unwrap();
        assert_eq!(client.proto(), 1);
        let ssh = Create {
            program: Some(vec!["ssh".into(), "host".into()]),
            ..sh_create(40, 5)
        };
        let err = client.create(ssh.clone()).unwrap_err();
        assert_eq!(
            err.to_string(),
            "restart the background service to use SSH sessions (fuxx daemon stop)"
        );
        let err = futures::executor::block_on(client.create_in_background(ssh))
            .unwrap()
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            "restart the background service to use SSH sessions (fuxx daemon stop)"
        );
        // Refused here, before anything was sent: the connection is as it was.
        assert!(!client.is_closed());
        drop(client);
        fake.join().unwrap();
    }

    #[test]
    fn eof_in_the_handshake_means_start_a_daemon() {
        let path = temp_sock("eof");
        let fake = fake_daemon(&path, None);
        let err = DaemonClient::connect(&path).err().expect("must fail");
        fake.join().unwrap();
        assert!(respawnable(&err), "{err:?}");
        let missing = DaemonClient::connect(&temp_sock("missing")).err().unwrap();
        assert!(respawnable(&missing), "{missing:?}");
        std::fs::remove_file(&path).unwrap();
        std::os::unix::net::UnixListener::bind(&path)
            .map(drop)
            .unwrap(); // stale socket file
        let refused = DaemonClient::connect(&path).err().unwrap();
        assert!(respawnable(&refused), "{refused:?}");
    }

    /// The test's wait for the fake daemon to start: the app's `SPAWN_WAIT` (2 s) is too tight
    /// when the whole suite loads the machine (starting a shell script took longer once, on
    /// 2026-11-22: "the daemon was never started"). The test checks what happens, not how fast.
    const TEST_SPAWN_WAIT: Duration = Duration::from_secs(10);

    #[test]
    fn nothing_listening_starts_the_daemon_detached_then_connects() {
        let path = temp_sock("spawn");
        let dir = path.parent().unwrap().to_path_buf();
        let log = dir.join("logs/daemon.log"); // the folder doesn't exist yet
        let marker = dir.join("started");
        // Stands in for `fuxx`: records how it was started; the test then starts the daemon.
        let exe = dir.join("fake-fuxx");
        std::fs::write(
            &exe,
            format!(
                "#!/bin/sh\necho \"args=$*\"\necho \"to stderr\" >&2\n\
                 echo \"$$ $(ps -o pgid= -p $$) $FUXX_DAEMON_SOCKET\" > '{0}.$$'\n\
                 mv '{0}.$$' '{0}'\n",
                marker.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&exe, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();
        let starter = {
            let (marker, path) = (marker.clone(), path.clone());
            std::thread::spawn(move || {
                let deadline = Instant::now() + TEST_SPAWN_WAIT;
                while !marker.exists() {
                    assert!(Instant::now() < deadline, "the daemon was never started");
                    std::thread::sleep(Duration::from_millis(10));
                }
                daemon::start(&path, daemon::IDLE_EXIT, daemon::quiet()).unwrap()
            })
        };
        let client =
            DaemonClient::connect_or_spawn_with(&path, &exe, &log, TEST_SPAWN_WAIT).unwrap();
        let _running = starter.join().unwrap();
        assert!(client.list().unwrap().is_empty());
        let started = std::fs::read_to_string(&marker).unwrap();
        let fields: Vec<&str> = started.split_whitespace().collect();
        assert_eq!(fields[0], fields[1], "not its own process group: {started}");
        assert_eq!(fields[2], path.to_str().unwrap());
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            let logged = std::fs::read_to_string(&log).unwrap_or_default();
            if logged.contains("args=daemon run") && logged.contains("to stderr") {
                break;
            }
            assert!(Instant::now() < deadline, "log: {logged:?}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn a_running_daemon_is_used_as_is() {
        let (_d, path) = daemon("running");
        let exe = Path::new("/nonexistent/fuxx"); // would fail if it were started
        let log = path.parent().unwrap().join("daemon.log");
        let client = DaemonClient::connect_or_spawn_with(&path, exe, &log, SPAWN_WAIT).unwrap();
        assert!(client.list().unwrap().is_empty());
        assert!(!log.exists());
    }

    #[test]
    fn a_stale_detach_leaves_a_newer_stream_alone() {
        let (_d, path) = daemon("tokens");
        let client = DaemonClient::connect(&path).unwrap();
        let id = client.create(sh_create(40, 5)).unwrap();
        let (first, _old) = client.attach(id);
        let (second, stream) = client.attach(id);
        assert_ne!(first, second);
        client.detach(id, first); // e.g. the first view going away late
        recv_until(&stream, |f| matches!(f, Frame::Snapshot(_)));
        client.input(id, b"echo $((6*7))T\r");
        recv_until(
            &stream,
            |f| matches!(f, Frame::Output { bytes, .. } if String::from_utf8_lossy(bytes).contains("42T")),
        );
    }

    #[test]
    fn create_in_background_hands_back_the_id() {
        let (_d, path) = daemon("bgcreate");
        let client = DaemonClient::connect(&path).unwrap();
        let id = futures::executor::block_on(client.create_in_background(sh_create(40, 5)));
        assert_eq!(id.unwrap().unwrap(), 1);
        let failed = futures::executor::block_on(client.create_in_background(sh_create(0, 0)));
        assert!(failed.unwrap().is_err());
    }

    #[test]
    fn create_env_applies_the_shell_env_to_ours() {
        let env = create_env(&ShellEnv {
            base: None,
            set: vec![("FUXX_TEST_SET".into(), "1".into())],
            remove: vec!["HOME"],
        });
        assert_eq!(env.get("FUXX_TEST_SET").map(String::as_str), Some("1"));
        assert!(!env.contains_key("HOME"));
        assert_eq!(env.get("PATH"), std::env::var("PATH").ok().as_ref());
    }

    #[test]
    fn create_env_starts_from_a_base_when_given_one() {
        let env = create_env(&ShellEnv {
            base: Some(vec![
                ("PATH".into(), "/login/bin".into()),
                ("HOME".into(), "/me".into()),
            ]),
            set: vec![("FUXX_TEST_SET".into(), "1".into())],
            remove: vec!["HOME"],
        });
        // Names only on failure: the values of fuxx's own environment may be secrets.
        let names: Vec<&str> = env.keys().map(String::as_str).collect();
        assert_eq!(names, ["FUXX_TEST_SET", "PATH"]);
        assert_eq!(env["PATH"], "/login/bin");
    }

    /// The next `Show` from `shows`, waiting up to 5 s; `None` if none comes.
    fn next_show(shows: &mut UnboundedReceiver<u64>) -> Option<u64> {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match shows.try_recv() {
                Ok(show) => return Some(show),
                Err(TryRecvError::Empty) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(_) => return None,
            }
        }
    }

    /// Whether `shows` has ended, waiting up to 5 s.
    fn ended(shows: &mut UnboundedReceiver<u64>) -> bool {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match shows.try_recv() {
                Err(TryRecvError::Closed) => return true,
                _ if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
                _ => return false,
            }
        }
    }

    #[test]
    fn a_show_from_the_service_waits_for_its_listener_and_the_latest_is_kept() {
        let (d, path) = daemon("shows");
        // Clicked with no window attached: the service sends it right after the next Hello,
        // before anything here listens.
        d.click_banner(Some(4));
        let client = DaemonClient::connect(&path).unwrap();
        // Arrived (a reply sent after it has come) before anything listens.
        client.list().unwrap();
        let mut shows = client.shows();
        assert_eq!(next_show(&mut shows), Some(4));
        // While listening, each comes at once.
        d.click_banner(Some(6));
        assert_eq!(next_show(&mut shows), Some(6));
        // Not listening (a new listener replaces the old one, whose stream ends): only the
        // latest is kept for the next listener.
        drop(shows);
        d.click_banner(Some(1));
        d.click_banner(Some(2));
        client.list().unwrap();
        let mut shows = client.shows();
        assert_eq!(next_show(&mut shows), Some(2));
        let mut newer = client.shows();
        assert!(ended(&mut shows), "the replaced stream ends");
        // The connection gone, the stream ends.
        drop(d);
        assert!(ended(&mut newer), "the stream ends with the connection");
    }

    #[test]
    fn dropping_the_client_ends_its_streams() {
        let (_d, path) = daemon("drop");
        let client = DaemonClient::connect(&path).unwrap();
        let id = client.create(sh_create(40, 5)).unwrap();
        let (_, stream) = client.attach(id);
        recv_until(&stream, |f| matches!(f, Frame::Snapshot(_)));
        let other = client.clone();
        drop(client);
        assert!(other.list().is_ok(), "a clone keeps it open");
        drop(other);
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match stream.recv_timeout(Duration::from_millis(50)) {
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                _ => assert!(Instant::now() < deadline, "stream never ended"),
            }
        }
    }
}
