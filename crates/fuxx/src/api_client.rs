//! The scripting socket, client side: send one request line to the running fuxx and read the
//! reply (or, for `events` and `wait`, every line until the caller has what it needs).

use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

use fuxx_wire::scripting::Request;

/// The socket a client talks to: `FUXX_SOCKET` when set and non-empty (inside a fuxx session),
/// else the one under the home folder.
pub fn client_socket_path(env_socket: Option<&str>, home: Option<&Path>) -> Option<PathBuf> {
    match env_socket.filter(|s| !s.is_empty()) {
        Some(socket) => Some(PathBuf::from(socket)),
        None => home.map(fuxx_wire::scripting::socket_path),
    }
}

#[derive(Debug)]
pub enum ClientError {
    /// No fuxx answering at the socket (not running, or scripting off). Exit code 3.
    Unreachable(String),
    /// fuxx answered with an error reply.
    Api { code: String, message: String },
}

fn connect(path: &Path) -> Result<UnixStream, ClientError> {
    UnixStream::connect(path).map_err(|e| {
        ClientError::Unreachable(format!(
            "fuxx isn't running, or scripting is off ({}: {e})",
            path.display()
        ))
    })
}

fn lost(e: std::io::Error) -> ClientError {
    ClientError::Unreachable(format!("lost the connection to fuxx: {e}"))
}

/// Connect and send `request` as one line.
fn open(path: &Path, request: &Request) -> Result<BufReader<UnixStream>, ClientError> {
    let mut stream = connect(path)?;
    let mut line = serde_json::to_string(request).expect("a request always serializes");
    line.push('\n');
    stream.write_all(line.as_bytes()).map_err(lost)?;
    Ok(BufReader::new(stream))
}

/// A reply line → its `result`, or its `error` as `ClientError::Api`.
pub fn parse_reply(line: &str) -> Result<Value, ClientError> {
    let reply: Value = serde_json::from_str(line)
        .map_err(|e| ClientError::Unreachable(format!("fuxx sent a line that isn't JSON: {e}")))?;
    if let Some(error) = reply.get("error") {
        let text = |key: &str| error[key].as_str().unwrap_or_default().to_string();
        return Err(ClientError::Api {
            code: text("code"),
            message: text("message"),
        });
    }
    Ok(reply.get("result").cloned().unwrap_or(Value::Null))
}

/// Send one request and wait for its reply.
pub fn call(path: &Path, request: &Request) -> Result<Value, ClientError> {
    let reader = open(path, request)?;
    read_reply(reader)
}

/// `call`, giving up (as not reachable) when the reply hasn't come within `limit`: for
/// `fuxx link open`, which a program's shim runs and must never hold up.
pub fn call_within(path: &Path, request: &Request, limit: Duration) -> Result<Value, ClientError> {
    let stream = connect(path)?;
    stream.set_write_timeout(Some(limit)).map_err(lost)?;
    stream.set_read_timeout(Some(limit)).map_err(lost)?;
    let mut line = serde_json::to_string(request).expect("a request always serializes");
    line.push('\n');
    (&stream).write_all(line.as_bytes()).map_err(lost)?;
    read_reply(BufReader::new(stream))
}

/// `call`, for a reply that may take long: `tick` is called each time `every` passes without one. `opened` is told the
/// connection; shut, there is no reply.
pub fn call_ticking(
    path: &Path,
    request: &Request,
    every: Duration,
    tick: &dyn Fn(),
    opened: &dyn Fn(&UnixStream),
) -> Result<Value, ClientError> {
    let mut reader = open(path, request)?;
    opened(reader.get_ref());
    reader
        .get_ref()
        .set_read_timeout(Some(every))
        .map_err(lost)?;
    // Bytes, not a `String`: what a read got before its time ran out stays in here.
    let mut line = Vec::new();
    loop {
        match reader.read_until(b'\n', &mut line) {
            Ok(_) if line.is_empty() => return Err(closed()),
            Ok(_) => return parse_reply(&String::from_utf8_lossy(&line)),
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => tick(),
            Err(e) => return Err(lost(e)),
        }
    }
}

fn closed() -> ClientError {
    ClientError::Unreachable("fuxx closed the connection without replying".into())
}

/// The one reply line `reader` gets.
fn read_reply(mut reader: BufReader<UnixStream>) -> Result<Value, ClientError> {
    let mut line = String::new();
    if reader.read_line(&mut line).map_err(lost)? == 0 {
        return Err(closed());
    }
    parse_reply(&line)
}

/// Send one request, then hand every line (without its newline) to `on_line` until it returns
/// false or fuxx closes the connection.
pub fn stream(
    path: &Path,
    request: &Request,
    mut on_line: impl FnMut(&str) -> bool,
) -> Result<(), ClientError> {
    let reader = open(path, request)?;
    for line in reader.lines() {
        if !on_line(&line.map_err(lost)?) {
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "api_client_tests.rs"]
mod tests;
