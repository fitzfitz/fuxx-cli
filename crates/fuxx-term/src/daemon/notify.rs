//! The service's banners (Arch 2b split): what it asks of its host (`DaemonHost`), the rule for
//! clicks on its banners, and the tick loop that turns status changes into banners.

use super::*;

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

/// A host that does nothing: a service started by a test.
#[cfg(any(test, feature = "test-support"))]
struct Quiet;

#[cfg(any(test, feature = "test-support"))]
impl DaemonHost for Quiet {
    fn banner(&self, _: &str, _: &str, _: Terminal) {}
    fn banner_sound(&self) {}
    fn hear_clicks(&self, _: Box<dyn Fn(Option<Terminal>) + Send + Sync>) {}
    fn open_fuxx(&self) {}
}

/// A host that does nothing, for a service started in a test.
#[cfg(any(test, feature = "test-support"))]
pub fn quiet() -> Arc<dyn DaemonHost> {
    Arc::new(Quiet)
}

/// What a click on one of the service's banners does (`ServiceShow::click`).
#[derive(Debug, PartialEq, Eq)]
pub(super) enum ClickAction {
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
pub(super) struct ServiceShow {
    /// The session a click with no window attached asked to show.
    held: Option<u64>,
}

impl ServiceShow {
    /// A click on a banner about `terminal`, with or without a window `attached`.
    pub(super) fn click(&mut self, terminal: Option<u64>, attached: bool) -> ClickAction {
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
    pub(super) fn hello(&mut self) -> Option<u64> {
        self.held.take()
    }
}

/// The windows attached (UI connections, by connection id) and the click rule, under one lock
/// so a click and a window's `Hello` never miss each other.
#[derive(Default)]
pub(super) struct Windows {
    pub(super) show: ServiceShow,
    pub(super) outs: HashMap<u64, Out>,
}

/// The notification text for a status change, if the daemon should send one: only while no UI
/// is attached (the GUI keeps its own focus-aware notifications), and by the same rule as the
/// GUI's with the window out of sight.
pub(super) fn daemon_should_notify(
    ui_attached: bool,
    old: Status,
    new: Status,
) -> Option<&'static str> {
    if ui_attached || !status::should_notify(old, new, false, false) {
        return None;
    }
    status::message(new)
}

/// "fuxx — <name>": the name the GUI shows (user name, then title, then the running command, then preset).
pub(super) fn notification_summary(info: &SessionInfo, command: Option<&str>) -> String {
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
pub(super) fn daemon_banner(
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
pub(super) fn tick_loop(shared: &Shared, guard: SocketGuard, idle_exit: Duration, reap: bool) {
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
