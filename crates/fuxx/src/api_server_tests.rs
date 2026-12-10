use super::*;
use crate::api::{self, Request};
use crate::api_client;

/// A fresh, empty folder under the system temp dir, with the default (non-private) mode.
fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = fuxx_base::test_temp::dir(&format!("fuxx-sock-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Answer every request with a pong, on a thread, until the server goes away.
fn pong_forever(rx: futures::channel::mpsc::UnboundedReceiver<Incoming>) {
    std::thread::spawn(move || {
        for incoming in futures::executor::block_on_stream(rx) {
            let id = incoming.request.id;
            incoming
                .conn
                .send_line(&api::reply(id, Ok(serde_json::json!({"pong": true}))));
        }
    });
}

#[test]
fn bind_makes_a_private_socket_and_replaces_a_stale_one() {
    let dir = temp_dir("bind");
    let path = dir.join("f.sock");
    std::fs::write(&path, b"stale").unwrap(); // a leftover file, nobody listening
    let (_guard, _rx) = start(&path).unwrap();
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(
        std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(
        std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777,
        0o700
    );
}

#[test]
fn a_second_server_on_a_live_socket_is_refused() {
    let path = temp_dir("live").join("f.sock");
    let (_g, rx) = start(&path).unwrap();
    pong_forever(rx);
    assert_eq!(
        start(&path).err().unwrap().kind(),
        std::io::ErrorKind::AddrInUse
    );
}

#[test]
fn a_listener_that_never_replies_is_in_use_and_kept() {
    let path = temp_dir("busy").join("f.sock");
    // Accepts connections (the kernel backlog) but never answers, like a busy UI.
    let _busy = std::os::unix::net::UnixListener::bind(&path).unwrap();
    assert_eq!(
        start(&path).err().unwrap().kind(),
        std::io::ErrorKind::AddrInUse
    );
    assert!(path.exists());
}

/// Write `bytes` on a new connection and read one reply line.
fn send_raw(path: &Path, bytes: &[u8]) -> (UnixStream, String) {
    use std::io::{BufRead, Write};
    let mut s = UnixStream::connect(path).unwrap();
    s.write_all(bytes).unwrap();
    let mut line = String::new();
    std::io::BufReader::new(&s).read_line(&mut line).unwrap();
    (s, line)
}

#[test]
fn an_over_long_line_is_refused_and_closed() {
    let path = temp_dir("long").join("f.sock");
    let (_g, rx) = start(&path).unwrap();
    pong_forever(rx);
    let (s, line) = send_raw(&path, &vec![b'x'; MAX_LINE as usize + 1]);
    assert!(
        line.contains("\"bad_request\"") && line.contains("too long"),
        "{line}"
    );
    // Then the connection ends.
    let mut rest = String::new();
    use std::io::Read;
    assert_eq!((&s).read_to_string(&mut rest).unwrap_or(0), 0);
}

#[test]
fn a_non_utf8_line_is_a_bad_request_and_the_connection_goes_on() {
    let path = temp_dir("utf8").join("f.sock");
    let (_g, rx) = start(&path).unwrap();
    pong_forever(rx);
    let (s, line) = send_raw(&path, b"\xff\xfe{\n");
    assert!(line.contains("\"bad_request\""), "{line}");
    use std::io::{BufRead, Write};
    (&s).write_all(b"{\"id\":2,\"method\":\"system.ping\"}\n")
        .unwrap();
    let mut line = String::new();
    std::io::BufReader::new(&s).read_line(&mut line).unwrap();
    assert!(line.contains("pong"), "{line}");
}

#[test]
fn connections_over_the_cap_are_closed() {
    let path = temp_dir("cap").join("f.sock");
    let (_g, rx) = start_with(&path, 1).unwrap();
    pong_forever(rx);
    let (_first, line) = send_raw(&path, b"{\"id\":1,\"method\":\"system.ping\"}\n");
    assert!(line.contains("pong"), "{line}");
    // The first is still open, so the second is accepted and closed unanswered.
    let mut second = UnixStream::connect(&path).unwrap();
    use std::io::{Read, Write};
    let _ = second.write_all(b"{\"id\":2,\"method\":\"system.ping\"}\n");
    let mut rest = String::new();
    assert_eq!(second.read_to_string(&mut rest).unwrap_or(0), 0);
}

#[test]
fn drop_leaves_another_instances_socket_alone() {
    let path = temp_dir("mine").join("f.sock");
    let (guard, _rx) = start(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    std::fs::write(&path, b"someone else's").unwrap();
    drop(guard);
    assert_eq!(std::fs::read(&path).unwrap(), b"someone else's");
}

#[test]
fn flushed_returns_once_queued_lines_are_written() {
    let path = temp_dir("flush").join("f.sock");
    let (_g, rx) = start(&path).unwrap();
    let mut rx = futures::executor::block_on_stream(rx);
    let mut s = std::os::unix::net::UnixStream::connect(&path).unwrap();
    use std::io::{Read, Write};
    s.write_all(b"{\"method\":\"system.ping\"}\n").unwrap();
    let conn = rx.next().unwrap().conn;
    assert!(conn.flushed(Duration::from_millis(500))); // nothing queued
    // Small enough for the socket's buffer (about 8 KiB on macOS), so nothing waits on us.
    let line = "x".repeat(1000);
    for _ in 0..4 {
        assert!(conn.send_line(&line));
    }
    assert!(conn.flushed(Duration::from_secs(2)));
    // Written means already in the socket: readable without waiting.
    s.set_nonblocking(true).unwrap();
    let mut got = Vec::new();
    let mut buf = [0u8; 8192];
    while let Ok(n) = s.read(&mut buf) {
        if n == 0 {
            break;
        }
        got.extend_from_slice(&buf[..n]);
    }
    assert_eq!(got.len(), 4 * 1001);
}

#[test]
fn peer_gone_flips_when_the_client_hangs_up() {
    let path = temp_dir("gone").join("f.sock");
    let (_g, rx) = start(&path).unwrap();
    let mut rx = futures::executor::block_on_stream(rx);
    let mut s = UnixStream::connect(&path).unwrap();
    use std::io::Write;
    s.write_all(b"{\"method\":\"session.wait\"}\n").unwrap();
    let conn = rx.next().unwrap().conn;
    assert!(!conn.peer_gone());
    drop(s);
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while !conn.peer_gone() && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(conn.peer_gone());
}

#[test]
fn round_trip_and_bad_json() {
    let path = temp_dir("rt").join("f.sock");
    let (_g, rx) = start(&path).unwrap();
    pong_forever(rx);
    let req = Request {
        id: Some(5),
        method: "system.ping".into(),
        params: serde_json::Value::Null,
    };
    assert_eq!(
        api_client::call(&path, &req).unwrap(),
        serde_json::json!({"pong": true})
    );
    let mut s = std::os::unix::net::UnixStream::connect(&path).unwrap();
    use std::io::{BufRead, Write};
    s.write_all(b"not json\n").unwrap();
    let mut line = String::new();
    std::io::BufReader::new(&s).read_line(&mut line).unwrap();
    assert!(line.contains("\"bad_request\""));
}

#[test]
fn unreachable_socket_is_exit_3() {
    let err = api_client::call(
        &temp_dir("none").join("x.sock"),
        &Request {
            id: None,
            method: "system.ping".into(),
            params: serde_json::Value::Null,
        },
    )
    .unwrap_err();
    assert!(matches!(err, api_client::ClientError::Unreachable(_)));
}

#[test]
fn socket_path_is_unchanged() {
    assert_eq!(
        socket_path(Path::new("/h")),
        Path::new("/h/Library/Application Support/fuxx/fuxx.sock")
    );
}
