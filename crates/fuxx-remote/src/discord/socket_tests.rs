//! The socket against a real WebSocket server on 127.0.0.1 (plain `ws://`): open, send, read a text, a read that
//! times out, and a close frame's code.

use super::*;
use std::net::TcpListener;
use std::sync::mpsc::channel;
use std::time::Duration;
use tungstenite::Message;
use tungstenite::protocol::CloseFrame;
use tungstenite::protocol::frame::coding::CloseCode;

#[test]
fn a_socket_sends_reads_times_out_and_closes() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let url = format!("ws://{}", listener.local_addr().expect("an address"));
    let (go_on, wait) = channel::<()>();
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("a connection");
        // A deadline, so a client that never answers fails the test instead of hanging it.
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .expect("a timeout");
        let mut ws = tungstenite::accept(stream).expect("a handshake");
        let heard = ws.read().expect("a message");
        ws.send(Message::text("yo")).expect("sent");
        wait.recv_timeout(Duration::from_secs(5))
            .expect("the client timed out");
        ws.close(Some(CloseFrame {
            code: CloseCode::from(4004),
            reason: "".into(),
        }))
        .expect("closed");
        let _ = ws.flush();
        // The client's close reply ends the connection cleanly; a timeout here means it never came.
        let ended = loop {
            match ws.read() {
                Ok(_) => {}
                Err(tungstenite::Error::ConnectionClosed) => break true,
                Err(_) => break false,
            }
        };
        (heard, ended)
    });
    let mut socket =
        open(&url, Duration::from_millis(200), Duration::from_millis(200)).expect("open");
    socket.send("hi").expect("send");
    assert_eq!(socket.read(), Ok(Some(Frame::Text("yo".into()))));
    assert_eq!(socket.read(), Ok(None), "nothing within the wait");
    go_on.send(()).expect("told");
    assert_eq!(socket.read(), Ok(Some(Frame::Closed(Some(4004)))));
    assert_eq!(server.join().expect("served"), (Message::text("hi"), true));
}

#[test]
fn nobody_listening_is_offline() {
    let port = TcpListener::bind("127.0.0.1:0")
        .expect("a port")
        .local_addr()
        .expect("an address")
        .port();
    assert_eq!(
        open(
            &format!("ws://127.0.0.1:{port}"),
            Duration::from_millis(200),
            Duration::from_millis(200)
        )
        .err(),
        Some(RemoteError::Offline)
    );
}

#[test]
fn a_handshake_that_never_comes_is_offline() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let url = format!("ws://{}", listener.local_addr().expect("an address"));
    let held = std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("a connection");
        std::thread::sleep(Duration::from_secs(2));
        drop(stream);
    });
    let started = std::time::Instant::now();
    assert_eq!(
        open(&url, Duration::from_millis(200), Duration::from_millis(200)).err(),
        Some(RemoteError::Offline)
    );
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "it gave up within the wait"
    );
    held.join().expect("held");
}
