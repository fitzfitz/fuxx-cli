//! A terminal's streams (Arch 2b split): the local PTY feed, the pump that sends input and
//! resizes to the background service, and starting, attaching and writing to a `TerminalCore`.

use super::*;

/// A local terminal's work for each batch of the child's output, done on the PTY's parser
/// thread, which owns it (so the scanners, the Term and the event channel see the batches in
/// read order).
pub(super) struct LocalFeed {
    shared: Arc<FairMutex<Shared>>,
    // alacritty_terminal ignores notification and folder OSCs, so byte scanners watch the raw
    // stream.
    detector: OscDetector,
    reports: CwdReports,
    /// The working folder the program last reported, for `TerminalCore::reported_cwd`.
    cwd: Arc<CwdCell>,
    gate: Arc<OutputGate>,
    events: UnboundedSender<TermEvent>,
}

impl LocalFeed {
    pub(super) fn new(
        shared: Arc<FairMutex<Shared>>,
        cwd: Arc<CwdCell>,
        gate: Arc<OutputGate>,
        events: UnboundedSender<TermEvent>,
    ) -> Self {
        Self {
            shared,
            detector: OscDetector::new(),
            reports: CwdReports::new(),
            cwd,
            gate,
            events,
        }
    }

    /// Scan `bytes`, parse them under one lock, then (unlocked) tell the UI if the gate says
    /// so. The Term events the parse raised went out first, from inside it.
    pub(super) fn batch(&mut self, bytes: &[u8]) {
        let notifications = self.detector.feed(bytes);
        if let Some(dir) = self.reports.feed(bytes) {
            self.cwd.store(dir);
        }
        let command_marks = {
            let mut guard = self.shared.lock();
            let Shared {
                term,
                processor,
                first_output,
                clears,
                tagger,
                marks,
            } = &mut *guard;
            first_output.get_or_insert_with(Instant::now);
            let applied = blocks::advance(processor, term, tagger, marks, bytes);
            clears.feed(bytes);
            applied
        }; // lock released before waking the UI
        // Command marks are not output: they skip the gate (one wake per batch) and go first.
        for mark in command_marks {
            let _ = self.events.unbounded_send(TermEvent::Command(mark));
        }
        if let Some(event) = self.gate.after_batch(notifications) {
            let _ = self.events.unbounded_send(event);
        }
    }
}

/// Where a terminal's bytes come from and go to.
#[derive(Clone)]
pub(super) enum Backend {
    /// A PTY child of this process.
    Local {
        pty: Arc<Mutex<Pty>>,
        /// The child's process id, read once it started.
        pid: Option<u32>,
        /// Bytes for the child, written by the writer thread so a child that stops reading
        /// can't block the UI.
        input: Sender<Vec<u8>>,
        /// Shared with the parser thread: which batches send an `Output`.
        gate: Arc<OutputGate>,
    },
    /// A replica of a daemon session.
    Daemon(Arc<DaemonLink>),
}

/// The daemon session a replica mirrors. Dropped with the last `TerminalCore` clone, it
/// detaches: the session keeps running in the daemon (closing it is `DaemonClient::close`).
pub(super) struct DaemonLink {
    id: u64,
    /// The connection it goes through (to tell an old connection's views from the current).
    client: Arc<DaemonClient>,
    /// To the pump thread.
    commands: PumpSender,
    /// The first snapshot was asked for (an adopted session waits until it is shown).
    attached: AtomicBool,
    /// The first snapshot has landed: the replica's screen is the session's.
    drawn: Arc<AtomicBool>,
}

impl DaemonLink {
    pub(super) fn send(&self, command: Command) {
        self.commands.send(command);
    }
}

/// The pump's queue, counted, so a quit can wait until it has gone out.
#[derive(Clone)]
pub(super) struct PumpSender {
    tx: Sender<Command>,
    queued: Arc<AtomicUsize>,
}

impl PumpSender {
    pub(super) fn send(&self, command: Command) {
        self.queued.fetch_add(1, Ordering::AcqRel);
        if self.tx.send(command).is_err() {
            self.queued.fetch_sub(1, Ordering::AcqRel);
        }
    }
}

impl Drop for DaemonLink {
    fn drop(&mut self) {
        self.send(Command::Detach);
    }
}

/// How many commands a core's pump still has to hand to the connection.
#[derive(Clone)]
pub struct PumpQueue(Arc<AtomicUsize>);

impl PumpQueue {
    pub fn is_empty(&self) -> bool {
        self.0.load(Ordering::Acquire) == 0
    }
}

/// What a replica's side asks of its daemon session, in order. The pump thread does it, so a
/// daemon that is slow to read never holds up the UI (as Local's unbounded input channel).
pub(super) enum Command {
    /// Ask for a (fresh) snapshot.
    Attach,
    Write(Vec<u8>),
    Input(Vec<u8>),
    Resize(TermDims, CellPx),
    SetTheme(TermColors),
    SetMeta(SetMeta),
    /// End the session (`close`).
    Close,
    /// The last `TerminalCore` clone is gone: stop the stream; the pump ends.
    Detach,
}

/// Send `commands` to daemon session `id` (stream `token`) until `Detach`; `queued` counts
/// those not handed to the connection yet.
pub(super) fn pump(
    commands: &std::sync::mpsc::Receiver<Command>,
    queued: &AtomicUsize,
    client: &DaemonClient,
    id: u64,
    token: u64,
) {
    let done = || queued.fetch_sub(1, Ordering::AcqRel);
    for command in commands {
        let detach = matches!(command, Command::Detach);
        match command {
            Command::Attach => client.reattach(id),
            Command::Write(bytes) => client.write(id, &bytes),
            Command::Input(bytes) => client.input(id, &bytes),
            Command::Resize(dims, cell) => client.resize(id, dims, cell),
            Command::SetTheme(theme) => client.set_theme(&theme),
            Command::SetMeta(meta) => client.set_meta(meta),
            Command::Close => client.close(id),
            Command::Detach => {}
        }
        done();
        if detach {
            break;
        }
    }
    client.detach(id, token);
    // Anything after the `Detach` (a replica's late re-attach) is moot.
    while commands.try_recv().is_ok() {
        done();
    }
}

impl TerminalCore {
    pub fn spawn(
        cmd: CommandBuilder,
        dims: TermDims,
        events: UnboundedSender<TermEvent>,
        theme: TermColors,
    ) -> Result<Self, String> {
        let (pty, reader, writer) = Pty::spawn(cmd, dims)?;
        let listener = Listener {
            events: events.clone(),
            replica: false,
        };
        let term = Term::new(term_config(), &dims, listener);
        let shared = Arc::new(FairMutex::new(Shared {
            term,
            processor: Processor::new(),
            first_output: None,
            clears: ClearCounter::default(),
            tagger: Tagger::new(),
            marks: MarkScanner::new(),
        }));

        let eof_events = events.clone();
        let exit = pty.exit_waiter();
        let cwd = Arc::new(CwdCell::default());
        let gate = Arc::new(OutputGate::default());
        let mut feed = LocalFeed::new(shared.clone(), cwd.clone(), gate.clone(), events);
        pty::spawn_reader(
            reader,
            move |bytes| feed.batch(bytes),
            // After the last batch's `Output`, on the same thread.
            move || {
                let code = exit.exit_code();
                let _ = eof_events.unbounded_send(TermEvent::Exited { code });
            },
        )
        .map_err(|e| e.to_string())?;

        // The writer thread owns the PTY writer for the whole session. It ends when every
        // `TerminalCore` clone is dropped (the channel closes) or the child goes away.
        let input = pty::spawn_writer(writer).map_err(|e| e.to_string())?;

        Ok(Self {
            shared,
            backend: Backend::Local {
                pid: pty.pid(),
                pty: Arc::new(Mutex::new(pty)),
                input,
                gate,
            },
            dims: Arc::new(Mutex::new((dims, CellPx::default()))),
            links: Arc::new(Mutex::new(LinkFinder::new())),
            paths: Arc::new(Mutex::new(PathFinder::new())),
            theme: Arc::new(Mutex::new(theme)),
            cwd,
        })
    }

    /// A replica of daemon session `id`: attaches, then mirrors the daemon's Term (Daemon
    /// backend).
    pub fn attach_daemon(
        client: Arc<DaemonClient>,
        id: u64,
        events: UnboundedSender<TermEvent>,
        theme: TermColors,
    ) -> std::io::Result<Self> {
        // No size asked for yet, so the pane's first `resize` always goes to the daemon. The
        // replica starts at 80x24 until the snapshot brings the session's size.
        let asked = (TermDims { cols: 0, rows: 0 }, CellPx::default());
        Self::replica(client, id, asked, events, theme, true)
    }

    /// `attach_daemon` that doesn't ask for the snapshot yet (`attach` does): reopening fuxx
    /// with many sessions only fetches the screens shown. Input already reaches the session.
    pub fn adopt_daemon(
        client: Arc<DaemonClient>,
        id: u64,
        events: UnboundedSender<TermEvent>,
        theme: TermColors,
    ) -> std::io::Result<Self> {
        let asked = (TermDims { cols: 0, rows: 0 }, CellPx::default());
        Self::replica(client, id, asked, events, theme, false)
    }

    /// Ask for an adopted session's first snapshot; true if this call asked (once per core).
    /// Local, or already attached: nothing.
    pub fn attach(&self) -> bool {
        match &self.backend {
            Backend::Daemon(link) if !link.attached.swap(true, Ordering::AcqRel) => {
                link.send(Command::Attach);
                true
            }
            _ => false,
        }
    }

    /// The Daemon backend: a replica Term, its feeding thread and its pump thread. No socket
    /// I/O here, so it is fine on the UI thread. `attach`: ask for the snapshot now.
    fn replica(
        client: Arc<DaemonClient>,
        id: u64,
        asked: (TermDims, CellPx),
        events: UnboundedSender<TermEvent>,
        theme: TermColors,
        attach: bool,
    ) -> std::io::Result<Self> {
        let listener = Listener {
            events: events.clone(),
            replica: true,
        };
        // The daemon's Term has the same `term_config()` (and so the same history and cursor).
        let start = match asked.0 {
            TermDims { cols: 0, .. } | TermDims { rows: 0, .. } => TermDims { cols: 80, rows: 24 },
            dims => dims,
        };
        let term = Term::new(term_config(), &start, listener.clone());
        let shared = Arc::new(FairMutex::new(Shared {
            term,
            processor: Processor::new(),
            first_output: None,
            clears: ClearCounter::default(),
            tagger: Tagger::new(),
            marks: MarkScanner::new(),
        }));
        let (token, stream) = client.route(id);
        let (tx, pending) = std::sync::mpsc::channel();
        let commands = PumpSender {
            tx,
            queued: Arc::new(AtomicUsize::new(0)),
        };
        let drawn = Arc::new(AtomicBool::new(false));
        let link = Arc::new(DaemonLink {
            id,
            client: client.clone(),
            commands: commands.clone(),
            attached: AtomicBool::new(attach),
            drawn: drawn.clone(),
        });
        // So OSC 4/10/11/12 replies match what this window shows; then the first snapshot.
        link.send(Command::SetTheme(theme));
        if attach {
            link.send(Command::Attach);
        }
        let pumping = client.clone();
        let queued = commands.queued.clone();
        std::thread::Builder::new()
            .name(format!("fuxx-pump-s{id}"))
            .spawn(move || pump(&pending, &queued, &pumping, id, token))?;
        let cwd = Arc::new(CwdCell::default());
        let replica = Replica {
            id,
            listener,
            events,
            commands,
            drawn,
            next: None,
            title: None,
            status: None,
            exit_code: None,
            reports: CwdReports::new(),
            cwd: cwd.clone(),
        };
        let feeding = shared.clone();
        std::thread::Builder::new()
            .name(format!("fuxx-replica-s{id}"))
            .spawn(move || replica.run(&stream, &feeding, &client))?;
        Ok(Self {
            shared,
            backend: Backend::Daemon(link),
            dims: Arc::new(Mutex::new(asked)),
            links: Arc::new(Mutex::new(LinkFinder::new())),
            paths: Arc::new(Mutex::new(PathFinder::new())),
            theme: Arc::new(Mutex::new(theme)),
            cwd,
        })
    }

    /// Ask the daemon for a new session (`create`), then attach to it. Waits for the daemon,
    /// so tests only: the UI uses `DaemonClient::create_in_background`, then `attach_daemon`.
    #[cfg(any(test, feature = "test-support"))]
    pub fn create_daemon(
        client: Arc<DaemonClient>,
        create: fuxx_wire::daemon::Create,
        events: UnboundedSender<TermEvent>,
        theme: TermColors,
    ) -> std::io::Result<Self> {
        let dims = TermDims {
            cols: create.dims.cols.into(),
            rows: create.dims.rows.into(),
        };
        let cell = CellPx {
            width: create.cell_px.w,
            height: create.cell_px.h,
        };
        let id = client.create(create)?;
        Self::replica(client, id, (dims, cell), events, theme, true)
    }

    /// Daemon backend: end the session in the daemon (its `Exited` follows). It is sent after
    /// the input already queued here, but the daemon discards input it hasn't delivered to the
    /// program yet. Local: nothing (dropping the last clone ends the child).
    pub fn close(&self) {
        if let Backend::Daemon(link) = &self.backend {
            link.send(Command::Close);
        }
    }

    /// Whether the screen is there to read: always for Local; for the Daemon backend once the
    /// first snapshot has landed (an adopted session's comes on `attach`).
    pub fn is_drawn(&self) -> bool {
        match &self.backend {
            Backend::Local { .. } => true,
            Backend::Daemon(link) => link.drawn.load(Ordering::Acquire),
        }
    }

    /// The UI has started handling an `Output`: the next batch parsed sends one again (see
    /// `OutputGate`). Call it before the render that `Output` asks for. A Daemon replica sends
    /// one `Output` per frame and has no gate: nothing.
    pub fn output_seen(&self) {
        if let Backend::Local { gate, .. } = &self.backend {
            gate.seen();
        }
    }

    /// The Daemon backend's queue to the daemon, to wait until what was sent has gone out.
    pub fn pump_queue(&self) -> Option<PumpQueue> {
        match &self.backend {
            Backend::Local { .. } => None,
            Backend::Daemon(link) => Some(PumpQueue(link.commands.queued.clone())),
        }
    }

    /// Tell the daemon the session's sidebar facts (Daemon backend; in order with the rest).
    pub fn set_meta(&self, meta: SetMeta) {
        if let Backend::Daemon(link) = &self.backend {
            link.send(Command::SetMeta(meta));
        }
    }

    /// Whether this mirrors a session through `client` (that very connection).
    pub fn uses_client(&self, client: &Arc<DaemonClient>) -> bool {
        match &self.backend {
            Backend::Local { .. } => false,
            Backend::Daemon(link) => Arc::ptr_eq(&link.client, client),
        }
    }

    /// The daemon session this mirrors; `None` for a Local terminal.
    pub fn daemon_id(&self) -> Option<u64> {
        match &self.backend {
            Backend::Local { .. } => None,
            Backend::Daemon(link) => Some(link.id),
        }
    }

    /// Queue bytes for the child (query replies, mouse reports). Never blocks. On Daemon these
    /// don't count as typing; `input` does.
    pub fn write(&self, bytes: &[u8]) {
        match &self.backend {
            Backend::Local { input, .. } => {
                let _ = input.send(bytes.to_vec());
            }
            Backend::Daemon(link) => link.send(Command::Write(bytes.to_vec())),
        }
    }

    /// Parse `text` into the screen as if the program had printed it; nothing reaches the
    /// program (an SSH session's reconnect line, M10b). The caller redraws.
    pub fn show_local(&self, text: &str) -> Vec<CommandMark> {
        let mut guard = self.shared.lock();
        let Shared {
            term,
            processor,
            clears,
            tagger,
            marks,
            ..
        } = &mut *guard;
        // Tagged like the program's output, so screenshots can draw command blocks.
        let applied = blocks::advance(processor, term, tagger, marks, text.as_bytes());
        clears.feed(text.as_bytes());
        applied
    }

    /// User input: snap the view back to the live bottom, drop any selection, then send the
    /// bytes. Query replies use `write` instead so they never move the view.
    pub fn input(&self, bytes: &[u8]) {
        {
            let mut guard = self.shared.lock();
            guard.term.scroll_display(Scroll::Bottom);
            guard.term.selection = None;
        }
        match &self.backend {
            Backend::Local { .. } => self.write(bytes),
            // Typing: the daemon's status tracker counts it (mouse reports go by `write`).
            Backend::Daemon(link) => link.send(Command::Input(bytes.to_vec())),
        }
    }

    /// Resize screen + PTY. No-op when unchanged, so it's cheap to call every frame.
    /// Daemon: asks the daemon, and the replica resizes when the daemon's `Resized` arrives, at
    /// the same point in the output as the daemon's Term. Returns whether a new size was sent.
    pub fn resize(&self, dims: TermDims, cell: CellPx) -> bool {
        if dims.cols == 0 || dims.rows == 0 {
            return false;
        }
        // Held throughout, so racing resizes apply in the order they were stored.
        let mut current = self.dims.lock().unwrap();
        if *current == (dims, cell) {
            return false;
        }
        *current = (dims, cell);
        match &self.backend {
            Backend::Local { pty, .. } => {
                {
                    let mut guard = self.shared.lock();
                    let shared = &mut *guard;
                    crate::blocks::resize(&mut shared.term, &mut shared.tagger, dims);
                }
                if let Ok(pty) = pty.lock() {
                    let _ = pty.resize(dims, cell);
                }
            }
            Backend::Daemon(link) => link.send(Command::Resize(dims, cell)),
        }
        true
    }

    /// Synchronized updates (DEC mode 2026, used by Claude Code and most TUIs) buffer output
    /// until an end marker. If the marker never comes, the parser holds the frame until its
    /// deadline (~150 ms) *and* the next byte arrives. Called on a timer to flush it on time.
    /// Returns true if something was flushed (redraw needed).
    pub fn flush_stale_sync(&self) -> bool {
        let mut guard = self.shared.lock();
        let Shared {
            term, processor, ..
        } = &mut *guard;
        match processor.sync_timeout().sync_timeout() {
            Some(deadline) if Instant::now() >= deadline => {
                processor.stop_sync(term);
                true
            }
            _ => false,
        }
    }
}
