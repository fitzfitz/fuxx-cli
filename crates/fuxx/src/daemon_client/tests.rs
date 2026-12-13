use super::*;
use crate::daemon::{self, Running};
use futures::channel::mpsc::TryRecvError;
use fuxx_wire::daemon::{CellPx as WireCell, Decoder, Dims, encode};
use std::io::{Read, Write};
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::time::Instant;

/// A fresh socket path in its own temp folder.
pub(crate) fn temp_sock(name: &str) -> PathBuf {
    let dir = fuxx_base::test_temp::dir(&format!("fuxxc-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("d.sock")
}

/// An in-process daemon at a temp socket.
pub(crate) fn daemon(name: &str) -> (Running, PathBuf) {
    let path = temp_sock(name);
    (
        daemon::start(&path, daemon::IDLE_EXIT, daemon::quiet()).unwrap(),
        path,
    )
}

#[test]
fn every_daemon_has_its_own_instance_id() {
    let (_a, a_path) = daemon("inst-a");
    let (_b, b_path) = daemon("inst-b");
    let a = DaemonClient::connect(&a_path).unwrap();
    let b = DaemonClient::connect(&b_path).unwrap();
    // Same process (in-process daemons), so the pid can't tell them apart.
    assert_eq!(a.pid(), b.pid());
    assert!(a.instance().is_some() && b.instance().is_some());
    assert_ne!(a.instance(), b.instance());
    // Stable for one daemon, and `fuxx daemon status` reports the same one.
    assert_eq!(
        DaemonClient::connect(&a_path).unwrap().instance(),
        a.instance()
    );
    assert_eq!(daemon::info(&a_path).unwrap().instance, a.instance());
}

/// `Create` for `/bin/sh` with a `$ ` prompt: quick and the same everywhere.
pub(crate) fn sh_create(cols: u16, rows: u16) -> Create {
    let mut env: BTreeMap<String, String> = std::env::vars().collect();
    env.insert("SHELL".into(), "/bin/sh".into());
    env.insert("PS1".into(), "$ ".into());
    Create {
        cwd: None,
        startup: None,
        env,
        dims: Dims { cols, rows },
        cell_px: WireCell { w: 8, h: 16 },
        name: None,
        project: None,
        preset: None,
        program: None,
    }
}

/// Frames from `stream` until `stop` matches; panics after 5 s.
fn recv_until(stream: &SessionStream, mut stop: impl FnMut(&Frame) -> bool) -> Vec<Frame> {
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut frames = Vec::new();
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match stream.recv_timeout(left) {
            Ok(f) => {
                let done = stop(&f);
                frames.push(f);
                if done {
                    return frames;
                }
            }
            Err(e) => panic!("{e} after {frames:?}"),
        }
    }
}

#[test]
fn create_list_attach_read_and_close() {
    let (_d, path) = daemon("basic");
    let client = DaemonClient::connect(&path).unwrap();
    let id = client.create(sh_create(40, 5)).unwrap();
    assert_eq!(id, 1);
    assert_eq!(
        client
            .list()
            .unwrap()
            .iter()
            .map(|s| s.id)
            .collect::<Vec<_>>(),
        [1]
    );
    let (_, stream) = client.attach(id);
    let first = stream.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(
        matches!(first, Frame::Snapshot(ref s) if s.id == id),
        "{first:?}"
    );
    client.input(id, b"echo $((6*7))X\r");
    recv_until(
        &stream,
        |f| matches!(f, Frame::Output { bytes, .. } if String::from_utf8_lossy(bytes).contains("42X")),
    );
    let deadline = Instant::now() + Duration::from_secs(5);
    while !client.read_text(id, "screen").unwrap().contains("42X") {
        assert!(Instant::now() < deadline, "ReadText never showed it");
        std::thread::sleep(Duration::from_millis(20));
    }
    client.close(id);
    recv_until(&stream, |f| matches!(f, Frame::Exited { id: 1 }));
    // The route ends with Exited.
    assert!(stream.recv_timeout(Duration::from_secs(5)).is_err());
}

#[test]
fn a_failed_request_keeps_later_replies_in_step() {
    let (_d, path) = daemon("errors");
    let client = DaemonClient::connect(&path).unwrap();
    // Zero size: the daemon refuses with an id-less Error.
    assert!(client.create(sh_create(0, 0)).is_err());
    assert!(client.read_text(99, "screen").is_err()); // no such session
    let id = client.create(sh_create(40, 5)).unwrap();
    assert!(client.read_text(id, "nonsense").is_err()); // bad scope
    assert_eq!(client.list().unwrap()[0].id, id);
    assert!(client.read_text(id, "screen").is_ok());
}

#[test]
fn requests_from_many_threads_get_their_own_replies() {
    let (_d, path) = daemon("threads");
    let client = DaemonClient::connect(&path).unwrap();
    let a = client.create(sh_create(40, 5)).unwrap();
    let b = client.create(sh_create(40, 5)).unwrap();
    for (id, word) in [(a, "alpha"), (b, "bravo")] {
        client.input(id, format!("echo {word}{word}\r").as_bytes());
    }
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                for _ in 0..20 {
                    assert_eq!(client.list().unwrap().len(), 2);
                    let deadline = Instant::now() + Duration::from_secs(5);
                    loop {
                        let ta = client.read_text(a, "screen").unwrap();
                        let tb = client.read_text(b, "screen").unwrap();
                        assert!(!ta.contains("bravobravo") && !tb.contains("alphaalpha"));
                        if ta.contains("alphaalpha") && tb.contains("bravobravo") {
                            break;
                        }
                        assert!(Instant::now() < deadline);
                    }
                }
            });
        }
    });
}

/// A listener that answers the first connection's Hello with `reply`.
fn fake_daemon(path: &Path, reply: Option<Frame>) -> std::thread::JoinHandle<()> {
    let listener = UnixListener::bind(path).unwrap();
    std::thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        let mut buf = [0u8; 4096];
        let mut decoder = Decoder::new();
        while decoder.next().is_none() {
            let n = s.read(&mut buf).unwrap();
            decoder.push(&buf[..n]);
        }
        if let Some(reply) = reply {
            s.write_all(&encode(&reply)).unwrap();
        }
        // Dropping `s` closes it: with no reply that is EOF in the handshake.
    })
}

#[test]
fn an_incompatible_daemon_is_a_clear_error() {
    let path = temp_sock("incompat");
    let fake = fake_daemon(
        &path,
        Some(Frame::Incompatible(fuxx_wire::daemon::IncompatibleInfo {
            proto_min: 7,
            proto_max: 9,
        })),
    );
    let err = DaemonClient::connect(&path).err().expect("must fail");
    fake.join().unwrap();
    assert_eq!(
        incompatible(&err),
        Some(&Incompatible { daemon: (7, 9) }),
        "{err:?}"
    );
    assert!(!respawnable(&err));
    let text = err.to_string();
    assert!(
        text.contains("7..=9") && text.contains("fuxx daemon stop"),
        "{text}"
    );
}

#[test]
fn proto_1_daemon_refuses_a_program() {
    let (_d, current) = daemon("proto2");
    assert_eq!(DaemonClient::connect(&current).unwrap().proto(), PROTO_MAX);
    // A version-1 daemon: says HelloOk with proto 1, then holds the connection.
    let path = temp_sock("proto1");
    let listener = UnixListener::bind(&path).unwrap();
    let fake = std::thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        let mut buf = [0u8; 4096];
        let mut decoder = Decoder::new();
        while decoder.next().is_none() {
            let n = s.read(&mut buf).unwrap();
            decoder.push(&buf[..n]);
        }
        let ok = Frame::HelloOk(HelloOk {
            proto: 1,
            daemon_version: "0.1".into(),
            pid: 1,
            instance: None,
        });
        s.write_all(&encode(&ok)).unwrap();
        // Whatever comes, until the client hangs up.
        let _ = s.read_to_end(&mut Vec::new());
    });
    let client = DaemonClient::connect(&path).unwrap();
    assert_eq!(client.proto(), 1);
    let ssh = Create {
        program: Some(vec!["ssh".into(), "host".into()]),
        ..sh_create(40, 5)
    };
    let err = client.create(ssh.clone()).unwrap_err();
    assert_eq!(
        err.to_string(),
        "restart the background service to use SSH sessions (fuxx daemon stop)"
    );
    let err = futures::executor::block_on(client.create_in_background(ssh))
        .unwrap()
        .unwrap_err();
    assert_eq!(
        err.to_string(),
        "restart the background service to use SSH sessions (fuxx daemon stop)"
    );
    // Refused here, before anything was sent: the connection is as it was.
    assert!(!client.is_closed());
    drop(client);
    fake.join().unwrap();
}

#[test]
fn eof_in_the_handshake_means_start_a_daemon() {
    let path = temp_sock("eof");
    let fake = fake_daemon(&path, None);
    let err = DaemonClient::connect(&path).err().expect("must fail");
    fake.join().unwrap();
    assert!(respawnable(&err), "{err:?}");
    let missing = DaemonClient::connect(&temp_sock("missing")).err().unwrap();
    assert!(respawnable(&missing), "{missing:?}");
    std::fs::remove_file(&path).unwrap();
    std::os::unix::net::UnixListener::bind(&path)
        .map(drop)
        .unwrap(); // stale socket file
    let refused = DaemonClient::connect(&path).err().unwrap();
    assert!(respawnable(&refused), "{refused:?}");
}

/// The test's wait for the fake daemon to start: the app's `SPAWN_WAIT` (2 s) is too tight
/// when the whole suite loads the machine (starting a shell script took longer once, on
/// 2026-11-22: "the daemon was never started"). The test checks what happens, not how fast.
const TEST_SPAWN_WAIT: Duration = Duration::from_secs(10);

#[test]
fn nothing_listening_starts_the_daemon_detached_then_connects() {
    let path = temp_sock("spawn");
    let dir = path.parent().unwrap().to_path_buf();
    let log = dir.join("logs/daemon.log"); // the folder doesn't exist yet
    let marker = dir.join("started");
    // Stands in for `fuxx`: records how it was started; the test then starts the daemon.
    let exe = dir.join("fake-fuxx");
    std::fs::write(
        &exe,
        format!(
            "#!/bin/sh\necho \"args=$*\"\necho \"to stderr\" >&2\n\
             echo \"$$ $(ps -o pgid= -p $$) $FUXX_DAEMON_SOCKET\" > '{0}.$$'\n\
             mv '{0}.$$' '{0}'\n",
            marker.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&exe, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let starter = {
        let (marker, path) = (marker.clone(), path.clone());
        std::thread::spawn(move || {
            let deadline = Instant::now() + TEST_SPAWN_WAIT;
            while !marker.exists() {
                assert!(Instant::now() < deadline, "the daemon was never started");
                std::thread::sleep(Duration::from_millis(10));
            }
            daemon::start(&path, daemon::IDLE_EXIT, daemon::quiet()).unwrap()
        })
    };
    let client = DaemonClient::connect_or_spawn_with(&path, &exe, &log, TEST_SPAWN_WAIT).unwrap();
    let _running = starter.join().unwrap();
    assert!(client.list().unwrap().is_empty());
    let started = std::fs::read_to_string(&marker).unwrap();
    let fields: Vec<&str> = started.split_whitespace().collect();
    assert_eq!(fields[0], fields[1], "not its own process group: {started}");
    assert_eq!(fields[2], path.to_str().unwrap());
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let logged = std::fs::read_to_string(&log).unwrap_or_default();
        if logged.contains("args=daemon run") && logged.contains("to stderr") {
            break;
        }
        assert!(Instant::now() < deadline, "log: {logged:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_running_daemon_is_used_as_is() {
    let (_d, path) = daemon("running");
    let exe = Path::new("/nonexistent/fuxx"); // would fail if it were started
    let log = path.parent().unwrap().join("daemon.log");
    let client = DaemonClient::connect_or_spawn_with(&path, exe, &log, SPAWN_WAIT).unwrap();
    assert!(client.list().unwrap().is_empty());
    assert!(!log.exists());
}

#[test]
fn a_stale_detach_leaves_a_newer_stream_alone() {
    let (_d, path) = daemon("tokens");
    let client = DaemonClient::connect(&path).unwrap();
    let id = client.create(sh_create(40, 5)).unwrap();
    let (first, _old) = client.attach(id);
    let (second, stream) = client.attach(id);
    assert_ne!(first, second);
    client.detach(id, first); // e.g. the first view going away late
    recv_until(&stream, |f| matches!(f, Frame::Snapshot(_)));
    client.input(id, b"echo $((6*7))T\r");
    recv_until(
        &stream,
        |f| matches!(f, Frame::Output { bytes, .. } if String::from_utf8_lossy(bytes).contains("42T")),
    );
}

#[test]
fn create_in_background_hands_back_the_id() {
    let (_d, path) = daemon("bgcreate");
    let client = DaemonClient::connect(&path).unwrap();
    let id = futures::executor::block_on(client.create_in_background(sh_create(40, 5)));
    assert_eq!(id.unwrap().unwrap(), 1);
    let failed = futures::executor::block_on(client.create_in_background(sh_create(0, 0)));
    assert!(failed.unwrap().is_err());
}

#[test]
fn create_env_applies_the_shell_env_to_ours() {
    let env = create_env(&ShellEnv {
        base: None,
        set: vec![("FUXX_TEST_SET".into(), "1".into())],
        remove: vec!["HOME"],
    });
    assert_eq!(env.get("FUXX_TEST_SET").map(String::as_str), Some("1"));
    assert!(!env.contains_key("HOME"));
    assert_eq!(env.get("PATH"), std::env::var("PATH").ok().as_ref());
}

#[test]
fn create_env_starts_from_a_base_when_given_one() {
    let env = create_env(&ShellEnv {
        base: Some(vec![
            ("PATH".into(), "/login/bin".into()),
            ("HOME".into(), "/me".into()),
        ]),
        set: vec![("FUXX_TEST_SET".into(), "1".into())],
        remove: vec!["HOME"],
    });
    // Names only on failure: the values of fuxx's own environment may be secrets.
    let names: Vec<&str> = env.keys().map(String::as_str).collect();
    assert_eq!(names, ["FUXX_TEST_SET", "PATH"]);
    assert_eq!(env["PATH"], "/login/bin");
}

/// The next `Show` from `shows`, waiting up to 5 s; `None` if none comes.
fn next_show(shows: &mut UnboundedReceiver<u64>) -> Option<u64> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match shows.try_recv() {
            Ok(show) => return Some(show),
            Err(TryRecvError::Empty) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(_) => return None,
        }
    }
}

/// Whether `shows` has ended, waiting up to 5 s.
fn ended(shows: &mut UnboundedReceiver<u64>) -> bool {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match shows.try_recv() {
            Err(TryRecvError::Closed) => return true,
            _ if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
            _ => return false,
        }
    }
}

#[test]
fn a_show_from_the_service_waits_for_its_listener_and_the_latest_is_kept() {
    let (d, path) = daemon("shows");
    // Clicked with no window attached: the service sends it right after the next Hello,
    // before anything here listens.
    d.click_banner(Some(4));
    let client = DaemonClient::connect(&path).unwrap();
    // Arrived (a reply sent after it has come) before anything listens.
    client.list().unwrap();
    let mut shows = client.shows();
    assert_eq!(next_show(&mut shows), Some(4));
    // While listening, each comes at once.
    d.click_banner(Some(6));
    assert_eq!(next_show(&mut shows), Some(6));
    // Not listening (a new listener replaces the old one, whose stream ends): only the
    // latest is kept for the next listener.
    drop(shows);
    d.click_banner(Some(1));
    d.click_banner(Some(2));
    client.list().unwrap();
    let mut shows = client.shows();
    assert_eq!(next_show(&mut shows), Some(2));
    let mut newer = client.shows();
    assert!(ended(&mut shows), "the replaced stream ends");
    // The connection gone, the stream ends.
    drop(d);
    assert!(ended(&mut newer), "the stream ends with the connection");
}

#[test]
fn dropping_the_client_ends_its_streams() {
    let (_d, path) = daemon("drop");
    let client = DaemonClient::connect(&path).unwrap();
    let id = client.create(sh_create(40, 5)).unwrap();
    let (_, stream) = client.attach(id);
    recv_until(&stream, |f| matches!(f, Frame::Snapshot(_)));
    let other = client.clone();
    drop(client);
    assert!(other.list().is_ok(), "a clone keeps it open");
    drop(other);
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match stream.recv_timeout(Duration::from_millis(50)) {
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            _ => assert!(Instant::now() < deadline, "stream never ended"),
        }
    }
}
