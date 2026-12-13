//! Talking to a running service from the command line (Arch 2b split): `fuxx daemon status`
//! and `stop`, and the client they use.

use super::*;

/// Why a daemon command failed.
#[derive(Debug)]
pub(crate) enum DaemonError {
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
pub(super) struct Client {
    pub(super) stream: UnixStream,
    pub(super) decoder: Decoder,
}

impl Client {
    /// Connect and say `Hello` as `role`.
    pub(super) fn connect(path: &Path, role: Role) -> Result<(Client, HelloOk), DaemonError> {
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

    pub(super) fn send(&mut self, frame: &Frame) -> io::Result<()> {
        self.stream.write_all(&mux_proto::encode(frame))
    }

    /// The next frame, waiting up to `timeout`.
    pub(super) fn recv(&mut self, timeout: Duration) -> io::Result<Frame> {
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
pub(crate) fn info(path: &Path) -> Result<DaemonInfo, DaemonError> {
    let (mut client, _) = Client::connect(path, Role::Script)?;
    client.request(&Frame::Info, |f| match f {
        Frame::DaemonInfo(info) => Some(info),
        _ => None,
    })
}

/// Ask the daemon at `path` to exit (see `Connection::stop`).
pub(super) fn stop(path: &Path, force: bool) -> Result<StopReply, DaemonError> {
    let (mut client, _) = Client::connect(path, Role::Script)?;
    client.request(&Frame::Stop { force }, |f| match f {
        Frame::StopReply(reply) => Some(reply),
        _ => None,
    })
}

/// `s3 (name)`, or `s3` when it has no name.
pub(super) fn label(info: &SessionInfo) -> String {
    if info.name.is_empty() {
        format!("s{}", info.id)
    } else {
        format!("s{} ({})", info.id, info.name)
    }
}

/// `2h 3m 4s`, leading zero units dropped.
pub(super) fn duration_text(secs: u64) -> String {
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    match (h, m) {
        (0, 0) => format!("{s}s"),
        (0, _) => format!("{m}m {s}s"),
        _ => format!("{h}h {m}m {s}s"),
    }
}

/// What `fuxx daemon status` prints.
pub(super) fn render_info(info: &DaemonInfo) -> String {
    format!(
        "fuxx daemon is running\n  pid       {}\n  version   {}\n  protocol  {}\n  uptime    {}\n  sessions  {}",
        info.pid,
        info.version,
        info.proto,
        duration_text(info.uptime_secs),
        info.sessions
    )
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
