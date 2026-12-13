//! One connection to the service (Arch 2b split): its capped writer queue, the frames it
//! sends and serves, and its end.

use super::*;

/// A new session's `FUXX_SESSION`: `s<id>` while the GUI serves scripting (`FUXX_SOCKET` is
/// in its env), else none (M9: the two go together).
pub(super) fn session_env(env: &mut BTreeMap<String, String>, id: u64) {
    if env.contains_key("FUXX_SOCKET") {
        env.insert("FUXX_SESSION".into(), format!("s{id}"));
    } else {
        env.remove("FUXX_SESSION");
    }
}

/// `ReadText`'s scope: `screen`, `all`, or `last:N` (the last N non-blank lines).
pub(super) fn text_scope(scope: &str) -> Option<TextScope> {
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

/// The sending side of a connection's writer queue.
#[derive(Clone)]
pub(super) struct Out {
    pub(super) queue: SyncSender<Vec<u8>>,
    /// Frames queued but not yet written.
    pub(super) pending: Arc<AtomicUsize>,
    /// The writer has stopped (the client went away).
    pub(super) closed: Arc<AtomicBool>,
    /// Encoded bytes queued but not yet written (see `OUT_BYTES`).
    pub(super) bytes: Arc<OutBytes>,
}

/// The encoded bytes in a connection's writer queue, and the wake-up for senders waiting on
/// `OUT_BYTES`.
#[derive(Default)]
pub(super) struct OutBytes {
    queued: Mutex<usize>,
    room: Condvar,
}

impl OutBytes {
    /// The writer is done with `len` bytes (written, or it gave up): wake the waiting senders.
    pub(super) fn taken(&self, len: usize) {
        let mut queued = lock(&self.queued);
        *queued = queued.saturating_sub(len);
        drop(queued);
        self.room.notify_all();
    }
}

/// A connection's writer queue: the senders' side and the writer's.
pub(super) fn out_queue() -> (Out, Receiver<Vec<u8>>) {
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
    pub(super) fn send(&self, frame: &Frame) -> bool {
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
    pub(super) fn try_send(&self, frame: &Frame) -> bool {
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
pub(super) fn serve(stream: UnixStream, slot: Slot, shared: Arc<Shared>) {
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
pub(super) fn write_loop(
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
pub(super) fn forward(frames: &FrameReceiver, out: &Out, exit_codes: bool) -> bool {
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
pub(super) struct Connection {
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

    pub(super) fn send(&self, frame: &Frame) -> bool {
        self.out.send(frame)
    }

    fn error(&self, id: Option<u64>, message: impl Into<String>) -> bool {
        self.send(&Frame::Error {
            id,
            message: message.into(),
        })
    }

    /// Handle one frame; false closes the connection.
    #[allow(
        clippy::too_many_lines,
        reason = "moved as is in Arch 2b; splitting it is a logic change, not part of the move"
    )]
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
        let (sub, frames) = frame_queue::subscriber(self.id, QUEUE_CAPACITY);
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
