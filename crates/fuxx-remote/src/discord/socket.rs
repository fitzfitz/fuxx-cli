//! One blocking WebSocket to the Gateway (`tungstenite`, TLS by macOS's own through `native-tls`). Reads wait at
//! most the given time (a timeout is `None`, so the owner can tick the Gateway between reads); writes wait as long.
//! Pings (and Discord's close) are answered as frames are read. A connection that can't be made is `Offline`; one that
//! breaks reads as closed with no code.

use crate::RemoteError;
use std::io::ErrorKind;
use std::net::TcpStream;
use std::time::Duration;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Error, Message, WebSocket};

/// What a read gave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Frame {
    Text(String),
    Closed(Option<u16>),
}

pub(crate) struct Socket {
    ws: WebSocket<MaybeTlsStream<TcpStream>>,
}

/// Connects to `url` (`wss://` or, in tests, `ws://`); each read and write then waits at most `wait`.
pub(crate) fn open(url: &str, wait: Duration) -> Result<Socket, RemoteError> {
    let (ws, _) = tungstenite::connect(url).map_err(|_| RemoteError::Offline)?;
    let tcp = match ws.get_ref() {
        MaybeTlsStream::Plain(tcp) => tcp,
        MaybeTlsStream::NativeTls(tls) => tls.get_ref(),
        _ => return Err(RemoteError::Offline),
    };
    tcp.set_read_timeout(Some(wait))
        .and_then(|()| tcp.set_write_timeout(Some(wait)))
        .map_err(|_| RemoteError::Offline)?;
    Ok(Socket { ws })
}

impl Socket {
    /// The next text or close; `None` when nothing came within the wait.
    pub(crate) fn read(&mut self) -> Result<Option<Frame>, RemoteError> {
        loop {
            match self.ws.read() {
                Ok(Message::Text(text)) => return Ok(Some(Frame::Text(text.as_str().to_string()))),
                Ok(Message::Close(frame)) => {
                    // The close reply is queued by the read; it goes out on a flush.
                    let _ = self.ws.flush();
                    return Ok(Some(Frame::Closed(frame.map(|f| u16::from(f.code)))));
                }
                Ok(_) => {}
                Err(Error::Io(e))
                    if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
                {
                    return Ok(None);
                }
                Err(_) => return Ok(Some(Frame::Closed(None))),
            }
        }
    }

    pub(crate) fn send(&mut self, text: &str) -> Result<(), RemoteError> {
        self.ws
            .send(Message::text(text))
            .map_err(|_| RemoteError::Offline)
    }
}

#[cfg(test)]
#[path = "socket_tests.rs"]
mod tests;
