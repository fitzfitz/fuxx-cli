//! The door for Playwright: a WebSocket on this Mac only, opened when fuxx asks, behind a secret in its address. Each
//! that comes in is one more client. Must not: answer anyone without the secret, or open by itself.

use std::ffi::{c_int, c_short, c_uint};
use std::fmt::Write as _;
use std::io::{ErrorKind, Read};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::Duration;

use tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tungstenite::http::StatusCode;
use tungstenite::{Error, Message, WebSocket};

use super::mux::ClientId;
use super::{BEHIND, Heard, Mouth};

/// How many may be in at once.
const MOST: usize = 8;
/// How long someone may take to say the secret, or to take a message.
const PATIENCE: Duration = Duration::from_secs(5);

pub(super) struct Door {
    tell: Sender<Heard>,
    address: Option<String>,
}

impl Door {
    pub(super) fn new(tell: Sender<Heard>) -> Door {
        let address = None;
        Door { tell, address }
    }

    /// Its address, with the secret; opened the first time.
    pub(super) fn open(&mut self) -> Result<String, String> {
        if let Some(address) = &self.address {
            return Ok(address.clone());
        }
        let bytes: [u8; 32] = fuxx_base::os::random_bytes().ok_or("no random bytes")?;
        let secret = bytes.iter().fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        });
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|e| e.to_string())?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        let address = format!("ws://127.0.0.1:{port}/{secret}");
        let tell = self.tell.clone();
        std::thread::spawn(move || welcome(&listener, &secret, &tell));
        self.address = Some(address.clone());
        Ok(address)
    }
}

fn welcome(listener: &TcpListener, secret: &str, tell: &Sender<Heard>) {
    let inside = Arc::new(AtomicUsize::new(0));
    let last = Arc::new(AtomicU64::new(0));
    for tcp in listener.incoming() {
        let Ok(tcp) = tcp else {
            // Out of descriptors, say: don't spin.
            std::thread::sleep(Duration::from_millis(50));
            continue;
        };
        if inside.fetch_add(1, Ordering::AcqRel) >= MOST {
            inside.fetch_sub(1, Ordering::AcqRel);
            continue;
        }
        let (inside, last) = (inside.clone(), last.clone());
        let (path, tell) = (format!("/{secret}"), tell.clone());
        std::thread::spawn(move || {
            if let Some(ws) = let_in(tcp, &path) {
                serve(ws, ClientId(last.fetch_add(1, Ordering::AcqRel) + 1), &tell);
            }
            inside.fetch_sub(1, Ordering::AcqRel);
        });
    }
}

fn let_in(tcp: TcpStream, path: &str) -> Option<WebSocket<TcpStream>> {
    tcp.set_read_timeout(Some(PATIENCE)).ok()?;
    tcp.set_write_timeout(Some(PATIENCE)).ok()?;
    tcp.set_nodelay(true).ok()?;
    #[allow(clippy::result_large_err)] // tungstenite's own type
    let check = |request: &Request, response: Response| -> Result<Response, ErrorResponse> {
        // A web page always says where it is from, and has no business here even with the secret; a test's program doesn't.
        let from_a_page = request.headers().contains_key("Origin");
        if request.uri().path() == path && !from_a_page {
            return Ok(response);
        }
        let mut refusal = ErrorResponse::new(None);
        *refusal.status_mut() = StatusCode::FORBIDDEN;
        Err(refusal)
    };
    let ws = tungstenite::accept_hdr(tcp, check).ok()?;
    // From here `ready` says when there is something: a read only waits for the rest of it.
    let short = Some(Duration::from_millis(1));
    ws.get_ref().set_read_timeout(short).ok()?;
    Some(ws)
}

/// One client, on this thread until it goes.
fn serve(mut ws: WebSocket<TcpStream>, client: ClientId, tell: &Sender<Heard>) {
    let Ok((wake, mut woken)) = UnixStream::pair() else {
        return;
    };
    if wake.set_nonblocking(true).is_err() || woken.set_nonblocking(true).is_err() {
        return;
    }
    let (lines, rx) = mpsc::sync_channel(BEHIND);
    let wake = Some(wake);
    if tell
        .send(Heard::Joined(client, Mouth { lines, wake }))
        .is_err()
    {
        return;
    }
    while speak(&mut ws, &rx) && ready(ws.get_ref(), &woken) && listen(&mut ws, client, tell) {
        let mut bytes = [0; 256];
        while matches!(woken.read(&mut bytes), Ok(n) if n == bytes.len()) {}
    }
    let _ = ws.close(None);
    let _ = ws.flush();
    let _ = tell.send(Heard::ClientGone(client));
}

/// Say what is waiting; false: it, or the loop, is gone.
fn speak(ws: &mut WebSocket<TcpStream>, rx: &Receiver<String>) -> bool {
    loop {
        match rx.try_recv() {
            Ok(line) => {
                if ws.send(Message::text(line)).is_err() {
                    return false;
                }
            }
            Err(TryRecvError::Empty) => return true,
            Err(TryRecvError::Disconnected) => return false,
        }
    }
}

/// Hear what has come; false: it is gone.
fn listen(ws: &mut WebSocket<TcpStream>, client: ClientId, tell: &Sender<Heard>) -> bool {
    loop {
        match ws.read() {
            Ok(Message::Text(text)) => {
                let line = text.as_str().to_string();
                if tell.send(Heard::Client(client, line)).is_err() {
                    return false;
                }
            }
            Ok(Message::Close(_)) => return false,
            Ok(_) => {}
            Err(Error::Io(e))
                if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
            {
                return true;
            }
            Err(_) => return false,
        }
    }
}

/// `struct pollfd`.
#[repr(C)]
struct PollFd {
    fd: c_int,
    events: c_short,
    revents: c_short,
}

const POLLIN: c_short = 1;

unsafe extern "C" {
    fn poll(fds: *mut PollFd, count: c_uint, timeout: c_int) -> c_int;
}

/// Wait until the client says something or is to be told something; false: the wait failed.
fn ready(tcp: &TcpStream, woken: &UnixStream) -> bool {
    let on = |fd| PollFd {
        fd,
        events: POLLIN,
        revents: 0,
    };
    let mut fds = [on(tcp.as_raw_fd()), on(woken.as_raw_fd())];
    loop {
        // SAFETY: `fds` is two valid `pollfd`s for the whole call, on descriptors the two streams keep open.
        let n = unsafe { poll(fds.as_mut_ptr(), 2, -1) };
        if n >= 0 {
            return true;
        }
        if std::io::Error::last_os_error().kind() != ErrorKind::Interrupted {
            return false;
        }
    }
}
