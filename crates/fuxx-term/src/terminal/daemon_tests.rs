use super::*;
use crate::daemon_client::test_support::{daemon, sh_create, temp_sock};
use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use fuxx_wire::daemon::{self as mux_proto, Decoder, Dims, Frame, encode};
use std::io::{Read, Write};
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::time::Duration;

fn eventually(mut cond: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if cond() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    cond()
}

/// Every event that arrived in the next `wait`.
fn drain(rx: &mut UnboundedReceiver<TermEvent>, wait: Duration) -> Vec<TermEvent> {
    let deadline = Instant::now() + wait;
    let mut events = Vec::new();
    while Instant::now() < deadline {
        match rx.try_recv() {
            Ok(e) => events.push(e),
            Err(_) => std::thread::sleep(Duration::from_millis(10)),
        }
    }
    events
}

/// Wait (10 s) for an event `pred` accepts.
fn wait_event(
    rx: &mut UnboundedReceiver<TermEvent>,
    mut pred: impl FnMut(&TermEvent) -> bool,
) -> bool {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        match rx.try_recv() {
            Ok(e) if pred(&e) => return true,
            Ok(_) => {}
            Err(_) => std::thread::sleep(Duration::from_millis(10)),
        }
    }
    false
}

fn screen_lines(core: &TerminalCore) -> Vec<String> {
    core.text(grid::TextScope::Screen)
        .lines()
        .map(|l| l.trim_end().to_string())
        .collect()
}

#[test]
fn a_daemon_session_s_exit_code_reaches_the_replica() {
    // Not reaped: a session that ends before the replica attaches is still there to say so.
    let path = temp_sock("t-exitcode");
    let _d = crate::daemon::start_unreaped(&path).unwrap();
    let client = DaemonClient::connect(&path).unwrap();
    let (tx, mut rx) = unbounded();
    let program = ["/bin/sh", "-c", "sleep 0.3; exit 255"];
    let create = mux_proto::Create {
        program: Some(program.iter().map(|w| w.to_string()).collect()),
        ..sh_create(40, 5)
    };
    let _core = TerminalCore::create_daemon(client, create, tx, TermColors::default()).unwrap();
    let mut code = None;
    assert!(wait_event(&mut rx, |e| match e {
        TermEvent::Exited { code: c } => {
            code = Some(*c);
            true
        }
        _ => false,
    }));
    assert_eq!(code, Some(Some(255)));
}

#[test]
fn a_daemon_replica_has_the_marker_and_follows_a_programs_shape() {
    use alacritty_terminal::vte::ansi::CursorShape;
    let (_d, path) = daemon("t-marker");
    let client = DaemonClient::connect(&path).unwrap();
    let (tx, _rx) = unbounded();
    let core =
        TerminalCore::create_daemon(client, sh_create(40, 5), tx, TermColors::default()).unwrap();
    let shape = || core.snapshot().cursor.map(|c| c.shape);
    core.input(b"echo READY\r");
    assert!(eventually(|| screen_lines(&core)
        .iter()
        .any(|l| l == "READY")));
    assert_eq!(shape(), Some(CursorShape::HollowBlock));
    // A steady block (`ESC [ 2 q`) is a program's choice, not the marker.
    core.input(b"printf '\\033[2 q'\r");
    assert!(eventually(|| shape() == Some(CursorShape::Block)));
    core.input(b"printf '\\033[0 q'\r");
    assert!(eventually(|| shape() == Some(CursorShape::HollowBlock)));
}

#[test]
fn typed_echo_shows_on_the_replica() {
    let (_d, path) = daemon("t-echo");
    let client = DaemonClient::connect(&path).unwrap();
    let (tx, _rx) = unbounded();
    let core =
        TerminalCore::create_daemon(client, sh_create(40, 5), tx, TermColors::default()).unwrap();
    assert!(core.daemon_id().is_some());
    core.input(b"echo hi\r");
    assert!(
        eventually(|| screen_lines(&core).iter().any(|l| l == "hi")),
        "{:?}",
        screen_lines(&core)
    );
}

/// A file whose appearance ends a test's shell loop: made by `release`, or on drop (a failed
/// test never leaves the loop running); removed on drop.
struct Release(std::path::PathBuf);

impl Release {
    fn release(&self) {
        let _ = std::fs::write(&self.0, "");
    }
}

impl Drop for Release {
    fn drop(&mut self) {
        self.release();
        // The loop checks between lines: give it a moment to see the file before it goes.
        std::thread::sleep(Duration::from_millis(200));
        let _ = std::fs::remove_file(&self.0);
    }
}

#[test]
fn attaching_to_a_busy_session_matches_the_daemon() {
    let (_d, path) = daemon("t-busy");
    let client = DaemonClient::connect(&path).unwrap();
    let id = client.create(sh_create(50, 8)).unwrap();
    // The loop prints until the test says stop (a file appears), so the session is busy
    // while it attaches however fast the machine is: a 20,000-line loop once finished
    // before the attach on CI ("attached too late", the v0.12.4 tag run).
    let stop = Release(fuxx_base::test_temp::dir(&format!(
        "fuxx-busy-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    )));
    // DO''NE: the echoed command line doesn't match a line that is just DONE.
    client.input(
        id,
        format!(
            "i=0; while [ ! -e '{}' ]; do i=$((i+1)); echo line$i; done; echo DO''NE\r",
            stop.0.display()
        )
        .as_bytes(),
    );
    assert!(eventually(|| client
        .read_text(id, "screen")
        .unwrap()
        .contains("line")));
    let (tx, _rx) = unbounded();
    let core = TerminalCore::attach_daemon(client.clone(), id, tx, TermColors::default()).unwrap();
    let busy = client.read_text(id, "screen").unwrap();
    assert!(!busy.lines().any(|l| l == "DONE"), "attached too late");
    stop.release();
    assert!(eventually(|| screen_lines(&core)
        .iter()
        .any(|l| l == "DONE")));
    assert!(
        eventually(
            || core.text(grid::TextScope::All) == client.read_text(id, "all").unwrap()
                && core.text(grid::TextScope::Screen) == client.read_text(id, "screen").unwrap()
        ),
        "replica:\n{}\ndaemon:\n{}",
        core.text(grid::TextScope::Screen),
        client.read_text(id, "screen").unwrap()
    );
}

#[test]
fn an_adopted_session_is_drawn_only_once_attached() {
    let (_d, path) = daemon("t-adopt");
    let client = DaemonClient::connect(&path).unwrap();
    let id = client.create(sh_create(40, 5)).unwrap();
    // MA''RK: the echoed command line doesn't match a line that is just MARK.
    client.input(id, b"echo MA''RK\r");
    assert!(eventually(|| client
        .read_text(id, "screen")
        .unwrap()
        .lines()
        .any(|l| l.trim_end() == "MARK")));
    let (tx, _rx) = unbounded();
    let core = TerminalCore::adopt_daemon(client.clone(), id, tx, TermColors::default()).unwrap();
    assert_eq!(core.daemon_id(), Some(id));
    std::thread::sleep(Duration::from_millis(300));
    assert!(!core.is_drawn(), "nothing to read yet");
    assert!(
        !screen_lines(&core).iter().any(|l| l == "MARK"),
        "no snapshot before attach"
    );
    assert!(core.attach(), "the first attach asks");
    assert!(!core.attach(), "later ones don't");
    assert!(eventually(|| core.is_drawn()));
    assert!(screen_lines(&core).iter().any(|l| l == "MARK"));
    // One attached from the start never asks again.
    let (tx, _rx) = unbounded();
    let attached = TerminalCore::attach_daemon(client, id, tx, TermColors::default()).unwrap();
    assert!(!attached.attach());
}

#[test]
fn metadata_set_through_the_core_reaches_the_daemon_in_order() {
    use fuxx_wire::daemon::{Progress, SetMeta};
    let (_d, path) = daemon("t-meta");
    let client = DaemonClient::connect(&path).unwrap();
    let (tx, _rx) = unbounded();
    let core =
        TerminalCore::create_daemon(client.clone(), sh_create(40, 5), tx, TermColors::default())
            .unwrap();
    let id = core.daemon_id().unwrap();
    let meta = |n: u8| SetMeta {
        id,
        name: Some(Some(format!("n{n}"))),
        project: None,
        preset: None,
        note: Some(None),
        progress: Some(Some(Progress {
            percent: n,
            label: None,
        })),
    };
    for n in 1..=50 {
        core.set_meta(meta(n));
    }
    assert!(eventually(|| {
        let info = client.list().unwrap().remove(0);
        info.name == "n50" && info.progress.map(|p| p.percent) == Some(50)
    }));
    // Once the pump's queue is empty, a List (after it on the one connection) sees the
    // last one: what quitting waits for.
    let queue = core.pump_queue().unwrap();
    for round in 0..20u8 {
        for n in 0..200u8 {
            core.set_meta(SetMeta {
                name: Some(Some(format!("r{round}-{n}"))),
                ..meta(n % 100)
            });
        }
        assert!(eventually(|| queue.is_empty()));
        assert_eq!(client.list().unwrap()[0].name, format!("r{round}-199"));
    }
}

#[test]
fn resize_round_trips_through_the_daemon() {
    let (_d, path) = daemon("t-resize");
    let client = DaemonClient::connect(&path).unwrap();
    let (tx, _rx) = unbounded();
    let core =
        TerminalCore::create_daemon(client.clone(), sh_create(40, 5), tx, TermColors::default())
            .unwrap();
    let id = core.daemon_id().unwrap();
    assert!(eventually(|| core.snapshot().cols == 40));
    core.resize(
        TermDims { cols: 60, rows: 10 },
        CellPx {
            width: 8,
            height: 16,
        },
    );
    assert!(eventually(|| {
        let snap = core.snapshot();
        (snap.cols, snap.rows) == (60, 10)
    }));
    let daemon_dims = client.list().unwrap()[0].dims;
    assert_eq!(daemon_dims, Dims { cols: 60, rows: 10 });
    assert_eq!(core.dims(), TermDims { cols: 60, rows: 10 });
    // The replica reflowed at the same point as the daemon.
    core.input(b"echo after-resize\r");
    assert!(eventually(|| core.text(grid::TextScope::All)
        == client.read_text(id, "all").unwrap()
        && core.text(grid::TextScope::Screen).contains("after-resize")));
}

#[test]
fn status_title_and_exit_come_from_the_daemon_and_queries_are_not_answered_here() {
    let (_d, path) = daemon("t-events");
    let client = DaemonClient::connect(&path).unwrap();
    let (tx, mut rx) = unbounded();
    let core =
        TerminalCore::create_daemon(client, sh_create(40, 5), tx, TermColors::default()).unwrap();
    core.input(b"printf '\\033]2;mytitle\\007\\033[6n\\033]11;?\\007\\033[14t'; sleep 1; echo x\r");
    let mut seen = Vec::new();
    assert!(wait_event(&mut rx, |e| {
        let done = matches!(e, TermEvent::Status(Status::Working));
        seen.push(format!("{e:?}"));
        done
    }));
    let replica_queries = |e: &String| {
        e.contains("PtyWrite") || e.contains("ColorRequest") || e.contains("TextAreaSize")
    };
    assert!(
        seen.iter().any(|e| e.contains("Title(mytitle)")),
        "{seen:?}"
    );
    assert!(!seen.iter().any(replica_queries), "{seen:?}");
    // The daemon's answers to the queries were typed ahead into the shell: clear them.
    std::thread::sleep(Duration::from_millis(1500));
    core.input(b"\x03");
    std::thread::sleep(Duration::from_millis(300));
    core.input(b"exit\r");
    let rest: Vec<String> = drain(&mut rx, Duration::from_secs(2))
        .iter()
        .map(|e| format!("{e:?}"))
        .collect();
    assert!(rest.iter().any(|e| e.starts_with("Exited")), "{rest:?}");
    assert!(!rest.iter().any(replica_queries), "{rest:?}");
}

#[test]
fn a_mouse_report_is_not_typing() {
    let (_d, path) = daemon("t-mouse");
    let client = DaemonClient::connect(&path).unwrap();
    let (tx, mut rx) = unbounded();
    let core =
        TerminalCore::create_daemon(client, sh_create(40, 5), tx, TermColors::default()).unwrap();
    // `write` is how the view sends mouse reports and alternate-scroll arrows.
    core.write(b"sleep 0.3; echo MOUSE\r");
    assert!(eventually(|| screen_lines(&core)
        .iter()
        .any(|l| l == "MOUSE")));
    let seen: Vec<String> = drain(&mut rx, Duration::from_millis(800))
        .iter()
        .map(|e| format!("{e:?}"))
        .collect();
    assert!(!seen.iter().any(|e| e == "Status(Working)"), "{seen:?}");
    core.input(b"sleep 0.3; echo KEY\r");
    assert!(wait_event(&mut rx, |e| matches!(
        e,
        TermEvent::Status(Status::Working)
    )));
}

#[test]
fn the_ui_never_waits_on_a_daemon_that_stops_reading() {
    let path = temp_sock("t-noread");
    let listener = UnixListener::bind(&path).unwrap();
    // Answers Hello, then never reads again (and lets go after a while).
    let fake = std::thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        let mut decoder = Decoder::new();
        let mut buf = [0u8; 4096];
        while decoder.next().is_none() {
            let n = s.read(&mut buf).unwrap();
            decoder.push(&buf[..n]);
        }
        let ok = Frame::HelloOk(mux_proto::HelloOk {
            proto: 1,
            daemon_version: "test".into(),
            pid: 1,
            instance: None,
        });
        s.write_all(&encode(&ok)).unwrap();
        std::thread::sleep(Duration::from_secs(4));
    });
    let client = DaemonClient::connect(&path).unwrap();
    let (tx, _rx) = unbounded();
    let core = TerminalCore::attach_daemon(client, 7, tx, TermColors::default()).unwrap();
    let (done_tx, done_rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for i in 0..64 {
            core.write(&[b'x'; 1 << 20]);
            core.input(b"y");
            core.resize(
                TermDims {
                    cols: 50 + i,
                    rows: 20,
                },
                CellPx::default(),
            );
            core.set_theme(TermColors::default());
        }
        drop(core);
        let _ = done_tx.send(());
    });
    assert!(
        done_rx.recv_timeout(Duration::from_secs(2)).is_ok(),
        "the UI side blocked"
    );
    fake.join().unwrap();
}

#[test]
fn the_first_resize_after_attaching_is_always_sent() {
    let (_d, path) = daemon("t-firstresize");
    let client = DaemonClient::connect(&path).unwrap();
    let id = client.create(sh_create(100, 30)).unwrap();
    let (tx, _rx) = unbounded();
    let core = TerminalCore::attach_daemon(client.clone(), id, tx, TermColors::default()).unwrap();
    // Whatever the replica started as, the pane's size goes to the daemon.
    core.resize(TermDims { cols: 80, rows: 24 }, CellPx::default());
    assert!(eventually(
        || client.list().unwrap()[0].dims == Dims { cols: 80, rows: 24 }
    ));
    assert!(eventually(|| {
        let snap = core.snapshot();
        (snap.cols, snap.rows) == (80, 24)
    }));
}

#[test]
fn dropping_the_view_side_detaches_without_ending_the_session() {
    let (_d, path) = daemon("t-detach");
    let client = DaemonClient::connect(&path).unwrap();
    let (tx, _rx) = unbounded();
    let core =
        TerminalCore::create_daemon(client.clone(), sh_create(40, 5), tx, TermColors::default())
            .unwrap();
    let id = core.daemon_id().unwrap();
    let clone = core.clone();
    drop(core);
    drop(clone);
    std::thread::sleep(Duration::from_millis(200));
    let sessions = client.list().unwrap();
    assert!(sessions.iter().any(|s| s.id == id && s.alive));
    // And it can be attached again, with what it showed.
    client.input(id, b"echo still-here\r");
    let (tx, _rx) = unbounded();
    let again = TerminalCore::attach_daemon(client, id, tx, TermColors::default()).unwrap();
    assert!(eventually(|| screen_lines(&again)
        .iter()
        .any(|l| l == "still-here")));
}

/// A scripted daemon for one connection: answers Hello and List, and for the nth Attach
/// sends `script[n]`. Returns how many Attach frames it saw.
fn scripted_daemon(path: &Path, script: Vec<Vec<Frame>>) -> std::thread::JoinHandle<usize> {
    scripted_daemon_with_input(path, script, Vec::new())
}

/// `scripted_daemon` that also sends `on_input[n]` for the nth Input frame.
fn scripted_daemon_with_input(
    path: &Path,
    script: Vec<Vec<Frame>>,
    on_input: Vec<Vec<Frame>>,
) -> std::thread::JoinHandle<usize> {
    let listener = UnixListener::bind(path).unwrap();
    std::thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let mut decoder = Decoder::new();
        let mut buf = [0u8; 4096];
        let mut attaches = 0;
        let mut inputs = 0;
        loop {
            let n = match s.read(&mut buf) {
                Ok(0) | Err(_) => return attaches,
                Ok(n) => n,
            };
            decoder.push(&buf[..n]);
            for frame in decoder.by_ref() {
                let reply = match frame.unwrap() {
                    Frame::Hello(_) => vec![Frame::HelloOk(mux_proto::HelloOk {
                        proto: 1,
                        daemon_version: "test".into(),
                        pid: 1,
                        instance: None,
                    })],
                    Frame::List => vec![Frame::Sessions(vec![mux_proto::SessionInfo {
                        id: 7,
                        name: String::new(),
                        project: None,
                        preset: None,
                        title: None,
                        status: "waiting".into(),
                        note: None,
                        progress: None,
                        dims: Dims { cols: 20, rows: 3 },
                        alive: true,
                        created_at: 0,
                        pid: None,
                    }])],
                    Frame::Attach { id: 7 } => {
                        attaches += 1;
                        script.get(attaches - 1).cloned().unwrap_or_default()
                    }
                    Frame::Input { id: 7, .. } => {
                        inputs += 1;
                        on_input.get(inputs - 1).cloned().unwrap_or_default()
                    }
                    _ => vec![],
                };
                for f in reply {
                    s.write_all(&encode(&f)).unwrap();
                }
            }
        }
    })
}

fn snap(seq: u64, text: &str, title: Option<&str>) -> Frame {
    Frame::Snapshot(mux_proto::Snapshot {
        id: 7,
        seq,
        dims: Dims { cols: 20, rows: 3 },
        title: title.map(String::from),
        vt_bytes: text.as_bytes().to_vec(),
    })
}

fn out(seq: u64, text: &str) -> Frame {
    Frame::Output {
        id: 7,
        seq,
        notifications: 0,
        bytes: text.as_bytes().to_vec(),
    }
}

#[test]
fn a_seq_gap_or_resync_reattaches_onto_a_fresh_replica() {
    let path = temp_sock("t-gap");
    let fake = scripted_daemon(
        &path,
        vec![
            // Starts a synchronized update that never ends, then skips seq 2.
            vec![
                snap(0, "one", Some("T1")),
                out(1, " two\x1b[?2026hhidden"),
                out(3, "BAD"),
            ],
            // A fresh Term and parser: no "one two", and not stuck in the sync update.
            vec![
                snap(10, "fresh", None),
                out(11, "!"),
                Frame::Resync { id: 7 },
            ],
            vec![
                snap(20, "third", None),
                Frame::Resized(mux_proto::Resized {
                    id: 7,
                    seq: 21,
                    cols: 30,
                    rows: 4,
                }),
                out(22, "?"),
                Frame::Title {
                    id: 7,
                    title: Some("T2".into()),
                },
                Frame::Status {
                    id: 7,
                    status: "done".into(),
                },
                Frame::Exited { id: 7 },
            ],
        ],
    );
    let client = DaemonClient::connect(&path).unwrap();
    let (tx, mut rx) = unbounded();
    let core = TerminalCore::attach_daemon(client, 7, tx, TermColors::default()).unwrap();
    let mut seen = Vec::new();
    assert!(wait_event(&mut rx, |e| {
        seen.push(format!("{e:?}"));
        matches!(e, TermEvent::Exited { .. })
    }));
    assert_eq!(screen_lines(&core)[0], "third?");
    let snap = core.snapshot();
    assert_eq!((snap.cols, snap.rows), (30, 4));
    let wanted = [
        "Term(Title(T1))",
        "Status(Waiting)",
        "Term(ResetTitle)",
        "Term(Title(T2))",
        "Status(Done)",
        "Exited { code: None }",
    ];
    let got: Vec<&String> = seen
        .iter()
        .filter(|e| wanted.contains(&e.as_str()))
        .collect();
    assert_eq!(got, wanted, "{seen:?}");
    drop(core);
    assert_eq!(fake.join().unwrap(), 3);
}

/// A screen as the background service would send it: `bytes` fed to a 20 x 3 Term
/// through `blocks::advance`, then encoded.
fn tagged_snap(seq: u64, bytes: &[u8]) -> Frame {
    let mut term = Term::new(
        term_config(),
        &TermDims { cols: 20, rows: 3 },
        alacritty_terminal::event::VoidListener,
    );
    let _ = blocks::advance(
        &mut Processor::new(),
        &mut term,
        &mut Tagger::new(),
        &mut MarkScanner::new(),
        bytes,
    );
    Frame::Snapshot(mux_proto::Snapshot {
        id: 7,
        seq,
        dims: Dims { cols: 20, rows: 3 },
        title: None,
        vt_bytes: crate::vt_snapshot::encode(&mut term),
    })
}

const A: &str = "\x1b]133;A\x07";
const B: &str = "\x1b]133;B\x07";

#[test]
fn a_snapshot_reports_the_command_unknown() {
    let path = temp_sock("t-snapcmd");
    // Raw bytes: a start mark is in them, as `advance` reads them.
    let vt_bytes = format!("{A}$ {B}ls\r\n\x1b]133;C;cmdline_url=ls\x07ok\r\n").into_bytes();
    let fake = scripted_daemon(
        &path,
        vec![vec![
            Frame::Snapshot(mux_proto::Snapshot {
                id: 7,
                seq: 0,
                dims: Dims { cols: 20, rows: 3 },
                title: None,
                vt_bytes,
            }),
            Frame::Exited { id: 7 },
        ]],
    );
    let client = DaemonClient::connect(&path).unwrap();
    let (tx, mut rx) = unbounded();
    let _core = TerminalCore::attach_daemon(client, 7, tx, TermColors::default()).unwrap();
    let (mut unknown, mut started) = (false, false);
    assert!(wait_event(&mut rx, |e| {
        match e {
            TermEvent::Command(CommandMark::Unknown) => unknown = true,
            TermEvent::Command(CommandMark::Started { .. }) => started = true,
            _ => {}
        }
        matches!(e, TermEvent::Exited { .. })
    }));
    assert!(unknown, "no Command(Unknown)");
    assert!(!started, "a snapshot started a command");
    let _ = fake.join();
}

#[test]
fn a_replica_sends_a_frames_command_marks_before_its_output() {
    let path = temp_sock("t-markorder");
    let fake = scripted_daemon(
        &path,
        vec![vec![
            Frame::Snapshot(mux_proto::Snapshot {
                id: 7,
                seq: 0,
                dims: Dims { cols: 20, rows: 3 },
                title: None,
                vt_bytes: b"$ ".to_vec(),
            }),
            out(1, "\x1b]133;C;cmdline_url=ls\x07ok\r\n\x1b]133;D;0\x07"),
            Frame::Exited { id: 7 },
        ]],
    );
    let client = DaemonClient::connect(&path).unwrap();
    let (tx, mut rx) = unbounded();
    let _core = TerminalCore::attach_daemon(client, 7, tx, TermColors::default()).unwrap();
    let mut kinds = Vec::new();
    assert!(wait_event(&mut rx, |e| {
        match e {
            TermEvent::Command(CommandMark::Unknown) => kinds.push("unknown"),
            TermEvent::Command(CommandMark::Started { .. }) => kinds.push("started"),
            TermEvent::Command(CommandMark::Ended { .. }) => kinds.push("ended"),
            TermEvent::Output { .. } => kinds.push("output"),
            _ => {}
        }
        matches!(e, TermEvent::Exited { .. })
    }));
    assert_eq!(
        kinds,
        ["unknown", "output", "started", "ended", "output"],
        "{kinds:?}"
    );
    let _ = fake.join();
}

#[test]
fn a_reattached_replica_is_not_prompt_ready() {
    let path = temp_sock("t-ready");
    // The session sits at a prompt after one command.
    let at_prompt = |cmd: &str| {
        format!("{A}$ {B}{cmd}\r\n\x1b]133;C;cmdline_url={cmd}\x07ok\r\n\x1b]133;D;0\x07{A}$ {B}")
    };
    let new_prompt = format!("\r\n{A}$ {B}");
    let fake = scripted_daemon_with_input(
        &path,
        vec![
            // A new prompt (the replica's tagger knows it), then a gap: re-attach.
            vec![
                tagged_snap(0, at_prompt("ls").as_bytes()),
                out(1, &format!("\r\nseen{new_prompt}")),
                out(3, "gap"),
            ],
            // The re-attach's snapshot waits for the first input; the third attach (after
            // the `Resync`) gets nothing.
            vec![],
        ],
        vec![
            vec![tagged_snap(10, at_prompt("pwd").as_bytes())],
            // Typing: the shell draws a new prompt.
            vec![out(11, &new_prompt)],
            vec![Frame::Resync { id: 7 }],
        ],
    );
    let client = DaemonClient::connect(&path).unwrap();
    let (tx, _rx) = unbounded();
    let core = TerminalCore::attach_daemon(client, 7, tx, TermColors::default()).unwrap();
    let cmds = || -> Vec<Option<String>> { core.blocks().into_iter().map(|b| b.cmd).collect() };
    // The prompt before the gap was known; from the gap on it is not, snapshot or not.
    assert!(eventually(|| core
        .text(grid::TextScope::All)
        .contains("seen")));
    assert!(
        eventually(|| !core.prompt_ready()),
        "still ready after the gap"
    );
    assert!(!core.cursor_at_input_start());
    core.input(b"x");
    assert!(
        eventually(|| cmds() == [Some("pwd".to_string())]),
        "{:?}",
        cmds()
    );
    // The snapshot carries the block and the prompt's tag...
    assert!(core.live_prompt_from_top().is_some());
    // ...but not where typing starts at that prompt: unknown until the next one.
    assert!(!core.prompt_ready());
    assert!(!core.cursor_at_input_start());
    core.input(b"\r");
    assert!(eventually(|| core.prompt_ready()));
    assert!(core.cursor_at_input_start());
    // A `Resync` forgets it too.
    core.input(b"y");
    assert!(
        eventually(|| !core.prompt_ready()),
        "still ready after Resync"
    );
    drop(core);
    assert_eq!(fake.join().unwrap(), 3);
}

#[test]
fn a_reattached_replica_does_not_rerun_older_blocks() {
    let path = temp_sock("t-rerun");
    let block = |cmd: &str| {
        format!("{A}$ {B}{cmd}\r\n\x1b]133;C;cmdline_url={cmd}\x07ok\r\n\x1b]133;D;0\x07")
    };
    let fake = scripted_daemon_with_input(
        &path,
        vec![
            // The service's screen: `ls` (its tag). Then `pwd` runs while the window
            // watches (the window's own tag).
            vec![
                tagged_snap(0, block("ls").as_bytes()),
                out(1, &format!("{}{A}$ {B}", block("pwd"))),
            ],
            // The re-attach's snapshot: both blocks, as the service tagged them, at a
            // prompt.
            vec![tagged_snap(
                10,
                format!("{}{}{A}$ {B}", block("ls"), block("pwd")).as_bytes(),
            )],
        ],
        // The first input: a gap, so the window re-attaches.
        vec![vec![out(3, "gap")]],
    );
    let client = DaemonClient::connect(&path).unwrap();
    let (tx, _rx) = unbounded();
    let core = TerminalCore::attach_daemon(client, 7, tx, TermColors::default()).unwrap();
    let cmds = || -> Vec<Option<String>> { core.blocks().into_iter().map(|b| b.cmd).collect() };
    let both = vec![Some("ls".to_string()), Some("pwd".to_string())];
    assert!(eventually(|| cmds() == both), "{:?}", cmds());
    // `ls` came in the snapshot (no rerun); `pwd` was tagged here (rerun).
    let blocks = core.blocks();
    assert!(!core.rerun_facts(&blocks[0].id).ours, "the snapshot's ls");
    assert!(core.rerun_facts(&blocks[1].id).ours, "this run's pwd");
    assert!(core.prompt_ready());
    // A gap: re-attached, both blocks come back from the new snapshot, neither ours.
    core.input(b"x");
    assert!(eventually(|| core.snapshot().clears >= 2 && cmds() == both));
    for b in core.blocks() {
        assert!(!core.rerun_facts(&b.id).ours, "{b:?}");
    }
    drop(core);
    assert_eq!(fake.join().unwrap(), 2);
}

#[test]
fn the_service_and_replica_tag_alike() {
    let (_d, path) = daemon("t-alike");
    let client = DaemonClient::connect(&path).unwrap();
    // Prints once the replica has its first snapshot (the file appears): it tags the
    // output itself.
    let go = temp_sock("t-alike-go").with_file_name("go");
    let script = r#"while [ ! -e "$GO" ]; do sleep 0.02; done; printf '\033]133;A\007dir\n$ \033]133;B\007ls\n\033]133;C;cmdline_url=ls\007a\nb\n\033]133;D;0\007\033]133;A\007$ \033]133;B\007false\n\033]133;C;cmdline_url=false\007\033]133;D;2\007\033]133;A\007$ \033]133;B\007'; sleep 20"#;
    let mut create = mux_proto::Create {
        program: Some(vec!["/bin/sh".into(), "-c".into(), script.into()]),
        ..sh_create(40, 8)
    };
    create.env.insert("GO".into(), go.display().to_string());
    let (tx, _rx) = unbounded();
    let replica =
        TerminalCore::create_daemon(client.clone(), create, tx, TermColors::default()).unwrap();
    assert!(eventually(|| replica.is_drawn()));
    std::fs::write(&go, b"").unwrap();
    assert!(eventually(
        || replica.prompt_ready() && replica.blocks().len() == 2
    ));
    // The service's tags, as its snapshot brings them to a window that attaches now.
    let id = replica.daemon_id().unwrap();
    let (tx, _rx) = unbounded();
    let service = TerminalCore::attach_daemon(client, id, tx, TermColors::default()).unwrap();
    assert!(eventually(
        || service.is_drawn() && service.blocks().len() == 2
    ));
    let (mine, theirs) = (replica.blocks(), service.blocks());
    // Each tagged on its own (ids differ), alike in everything else.
    assert!(mine.iter().zip(&theirs).all(|(m, t)| m.id != t.id));
    let unnamed = |blocks: Vec<Block>| -> Vec<Block> {
        blocks
            .into_iter()
            .map(|b| Block {
                id: String::new(),
                ..b
            })
            .collect()
    };
    assert_eq!(unnamed(mine.clone()), unnamed(theirs));
    assert_eq!(mine[0].outcome, blocks::Outcome::Ok);
    assert_eq!(mine[0].cmd.as_deref(), Some("ls"));
    assert_eq!(mine[0].prompt_top + 1, mine[0].cmd_row, "a two-line prompt");
    assert_eq!(mine[1].outcome, blocks::Outcome::Failed(2));
    assert_eq!(replica.block_output(&mine[0].id).as_deref(), Some("a\nb"));
    // The window's fresh tagger: the next prompt is not known yet.
    assert!(!service.prompt_ready());
}

#[test]
fn the_replica_counts_clears_and_snapshots() {
    let path = temp_sock("t-clears");
    let fake = scripted_daemon(
        &path,
        vec![vec![
            snap(0, "a", None),
            out(1, "\x1b[2J"),
            out(2, "x\x1b["),
            out(3, "3Jdone"),
        ]],
    );
    let client = DaemonClient::connect(&path).unwrap();
    let (tx, _rx) = unbounded();
    let core = TerminalCore::attach_daemon(client, 7, tx, TermColors::default()).unwrap();
    assert!(eventually(|| core
        .text(grid::TextScope::All)
        .contains("done")));
    // The snapshot (a fresh screen) and both clears.
    assert_eq!(core.snapshot().clears, 3);
    drop(core);
    fake.join().unwrap();
}

#[test]
fn the_replica_drops_frames_until_the_new_snapshot() {
    let path = temp_sock("t-stale");
    let fake = scripted_daemon(
        &path,
        vec![
            vec![
                snap(0, "a", None),
                out(2, "GAP"),
                out(3, "STALE"),
                // Old news: the new snapshot and `List` say otherwise.
                Frame::Title {
                    id: 7,
                    title: Some("OLD".into()),
                },
                Frame::Status {
                    id: 7,
                    status: "working".into(),
                },
            ],
            vec![snap(5, "b", None), out(6, "c")],
        ],
    );
    let client = DaemonClient::connect(&path).unwrap();
    let (tx, mut rx) = unbounded();
    let core = TerminalCore::attach_daemon(client, 7, tx, TermColors::default()).unwrap();
    assert!(eventually(|| screen_lines(&core)
        .first()
        .is_some_and(|l| l == "bc")));
    assert!(!core.text(grid::TextScope::All).contains("STALE"));
    let seen: Vec<String> = drain(&mut rx, Duration::from_millis(300))
        .iter()
        .map(|e| format!("{e:?}"))
        .collect();
    assert!(seen.contains(&"Status(Waiting)".to_string()), "{seen:?}");
    assert!(
        !seen
            .iter()
            .any(|e| e.contains("OLD") || e == "Status(Working)"),
        "{seen:?}"
    );
    drop(core);
    assert_eq!(fake.join().unwrap(), 2);
}

#[test]
fn losing_the_daemon_is_not_an_exit() {
    let path = temp_sock("t-lost");
    let listener = UnixListener::bind(&path).unwrap();
    // Answers Hello and the first Attach (a snapshot), then hangs up: the daemon is gone.
    let fake = std::thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        let mut decoder = Decoder::new();
        let mut buf = [0u8; 4096];
        loop {
            let n = s.read(&mut buf).unwrap();
            decoder.push(&buf[..n]);
            for frame in decoder.by_ref() {
                match frame.unwrap() {
                    Frame::Hello(_) => {
                        let ok = Frame::HelloOk(mux_proto::HelloOk {
                            proto: 1,
                            daemon_version: "test".into(),
                            pid: 1,
                            instance: None,
                        });
                        s.write_all(&encode(&ok)).unwrap();
                    }
                    Frame::Attach { id: 7 } => {
                        s.write_all(&encode(&snap(0, "still here", None))).unwrap();
                        return;
                    }
                    _ => {}
                }
            }
        }
    });
    let client = DaemonClient::connect(&path).unwrap();
    let (tx, mut rx) = unbounded();
    let core = TerminalCore::attach_daemon(client, 7, tx, TermColors::default()).unwrap();
    fake.join().unwrap();
    let mut seen = Vec::new();
    assert!(
        wait_event(&mut rx, |e| {
            seen.push(format!("{e:?}"));
            matches!(e, TermEvent::DaemonLost)
        }),
        "{seen:?}"
    );
    assert!(!seen.iter().any(|e| e.starts_with("Exited")), "{seen:?}");
    // The screen it had stays.
    assert_eq!(screen_lines(&core)[0], "still here");
}

#[test]
fn a_core_knows_which_connection_it_uses() {
    let (_d, path) = daemon("t-client");
    let client = DaemonClient::connect(&path).unwrap();
    let other = DaemonClient::connect(&path).unwrap();
    let id = client.create(sh_create(40, 5)).unwrap();
    let (tx, _rx) = unbounded();
    let core = TerminalCore::attach_daemon(client.clone(), id, tx, TermColors::default()).unwrap();
    assert!(core.uses_client(&client));
    assert!(!core.uses_client(&other));
}

#[test]
fn closing_through_the_core_ends_the_daemon_session() {
    let (_d, path) = daemon("t-close");
    let client = DaemonClient::connect(&path).unwrap();
    let (tx, mut rx) = unbounded();
    let core =
        TerminalCore::create_daemon(client.clone(), sh_create(40, 5), tx, TermColors::default())
            .unwrap();
    let id = core.daemon_id().unwrap();
    core.close();
    assert!(wait_event(&mut rx, |e| matches!(
        e,
        TermEvent::Exited { .. }
    )));
    assert!(eventually(|| !client
        .list()
        .unwrap()
        .iter()
        .any(|s| s.id == id)));
}
