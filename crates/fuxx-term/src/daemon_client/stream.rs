//! The client's connection (Arch 2b split): the handshake, the reader and writer threads, and
//! routing each frame to its request or its session's stream.

use super::*;

/// The reply a request waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Expect {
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

pub(super) struct Pending {
    pub(super) expect: Expect,
    pub(super) reply: Sender<Frame>,
}

/// What the reader thread routes to.
#[derive(Default)]
pub(super) struct Routes {
    /// Per attached session, its stream and the token `route` gave it.
    pub(super) sessions: HashMap<u64, (u64, Sender<Frame>)>,
    /// The next token.
    pub(super) next_token: u64,
    /// Requests waiting for a reply, in the order they were sent.
    pub(super) pending: VecDeque<Pending>,
    /// Where `Show` frames go.
    pub(super) shows: Shows,
    /// The connection is gone: nothing more will be routed.
    pub(super) closed: bool,
}

/// Where `Show` frames go: kept (only the latest) until something listens (`shows`), then to it.
pub(super) enum Shows {
    Kept(Option<u64>),
    To(UnboundedSender<u64>),
}

impl Default for Shows {
    fn default() -> Self {
        Shows::Kept(None)
    }
}

/// Say `Hello` and read the answer. EOF here means the daemon is going away (respawnable).
pub(super) fn handshake(stream: &mut UnixStream) -> io::Result<(HelloOk, Decoder)> {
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
pub(super) fn write_loop(stream: &UnixStream, frames: &Receiver<Vec<u8>>) {
    for bytes in frames {
        if (&*stream).write_all(&bytes).is_err() {
            break;
        }
    }
    let _ = stream.shutdown(std::net::Shutdown::Both);
}

/// Decode frames and route them until the socket ends. Never waits on anything else: every
/// route is an unbounded channel.
pub(super) fn read_loop(stream: &UnixStream, mut decoder: Decoder, routes: &Mutex<Routes>) {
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
pub(super) fn session_of(frame: &Frame) -> Option<u64> {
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

pub(super) fn route(routes: &Mutex<Routes>, frame: Frame) {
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
