use super::*;
use fuxx_wire::daemon::{
    CellPx, Create, Dims, Hello, IncompatibleInfo, PROTO_MAX, PROTO_MIN, ReadText, Resize,
    SessionInfo, encode,
};
use std::io::{Read, Write};
use std::time::Instant;

/// A fresh socket path in its own temp folder.
fn temp_sock(name: &str) -> PathBuf {
    let dir = fuxx_base::test_temp::dir(&format!("fuxxd-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("d.sock")
}

fn daemon(name: &str) -> (Running, PathBuf) {
    let path = temp_sock(name);
    (start(&path, IDLE_EXIT, quiet()).unwrap(), path)
}

/// An `Output` frame as big as a PTY batch, and its encoded length.
fn big_output() -> (Frame, usize) {
    let frame = Frame::Output {
        id: 1,
        seq: 0,
        notifications: 0,
        bytes: vec![b'x'; crate::pty::BATCH_MAX],
    };
    let len = encode(&frame).len();
    (frame, len)
}

/// `count` once it has stopped moving for 200 ms (waiting 10 s at most).
fn settled(count: &AtomicUsize) -> usize {
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut last = count.load(Ordering::Acquire);
    loop {
        std::thread::sleep(Duration::from_millis(200));
        let now = count.load(Ordering::Acquire);
        if now == last || Instant::now() >= deadline {
            return now;
        }
        last = now;
    }
}

/// Frames are up to `BATCH_MAX` (64 KiB), so the 256-frame cap alone would let a stalled
/// connection's writer queue hold 16 MiB. The byte cap keeps it within 1 MiB plus one
/// frame: the sender waits, as at the frame cap, and goes on once the writer takes a frame.
#[test]
fn a_stalled_connection_queues_at_most_1_mib_plus_a_frame() {
    assert_eq!(OUT_BYTES, 1 << 20);
    let (out, frames) = out_queue();
    let (frame, len) = big_output();
    let sent = Arc::new(AtomicUsize::new(0));
    let sender = std::thread::spawn({
        let (out, sent, frame) = (out.clone(), sent.clone(), frame.clone());
        move || {
            while out.send(&frame) {
                sent.fetch_add(1, Ordering::AcqRel);
            }
        }
    });
    // The writer is stalled: it takes nothing.
    let held = settled(&sent);
    assert!(
        held * len <= OUT_BYTES + len,
        "{held} frames of {len} bytes queued"
    );
    assert!(!out.try_send(&frame), "a full queue takes nothing more");
    // The writer takes one frame: the sender goes on, within the bound.
    let taken = frames.recv().unwrap();
    out.bytes.taken(taken.len());
    assert!(settled(&sent) > held, "room was made");
    let queued: usize = frames.try_iter().map(|b| b.len()).sum();
    assert!(queued <= OUT_BYTES + len, "{queued} bytes queued");
    // The writer stops: the waiting sender gives up.
    out.closed.store(true, Ordering::Release);
    drop(frames);
    out.bytes.taken(0);
    sender.join().unwrap();
}

/// The writer frees the room it writes out: a reading client gets far more than
/// `OUT_BYTES` through.
#[test]
fn the_writer_frees_room_as_it_writes() {
    let (out, frames) = out_queue();
    let (ours, theirs) = UnixStream::pair().unwrap();
    let (pending, closed, bytes) = (out.pending.clone(), out.closed.clone(), out.bytes.clone());
    let writer = std::thread::spawn(move || write_loop(&ours, &frames, &pending, &closed, &bytes));
    let reader = std::thread::spawn(move || {
        let mut got = Vec::new();
        (&theirs).read_to_end(&mut got).map(|_| got.len())
    });
    let (frame, len) = big_output();
    let count = 4 * OUT_BYTES / len + 1;
    let (done, sent) = std::sync::mpsc::channel();
    // Dropping `out` when done lets the writer finish, which closes the socket.
    std::thread::spawn(move || done.send((0..count).all(|_| out.send(&frame))));
    assert_eq!(sent.recv_timeout(Duration::from_secs(10)), Ok(true));
    writer.join().unwrap();
    assert_eq!(reader.join().unwrap().unwrap(), count * len);
}

/// A frame bigger than `OUT_BYTES` can't wait forever on an empty queue.
#[test]
fn an_empty_writer_queue_takes_a_frame_bigger_than_its_byte_cap() {
    let (out, frames) = out_queue();
    let frame = Frame::Output {
        id: 1,
        seq: 0,
        notifications: 0,
        bytes: vec![b'x'; 2 * OUT_BYTES],
    };
    let (done, sent) = std::sync::mpsc::channel();
    std::thread::spawn(move || done.send(out.send(&frame)));
    assert_eq!(sent.recv_timeout(Duration::from_secs(5)), Ok(true));
    assert!(frames.try_recv().unwrap().len() > OUT_BYTES);
}

#[test]
fn a_ui_attached_means_the_daemon_never_notifies() {
    for old in [Status::Idle, Status::Working, Status::Waiting, Status::Done] {
        for new in [Status::Idle, Status::Working, Status::Waiting, Status::Done] {
            assert_eq!(daemon_should_notify(true, old, new), None);
        }
    }
}

#[test]
fn with_no_ui_the_daemon_matches_the_focus_aware_rule_for_a_hidden_window() {
    for old in [Status::Idle, Status::Working, Status::Waiting, Status::Done] {
        for new in [Status::Idle, Status::Working, Status::Waiting, Status::Done] {
            let expected = status::should_notify(old, new, false, false)
                .then(|| status::message(new))
                .flatten();
            assert_eq!(daemon_should_notify(false, old, new), expected);
        }
    }
    assert_eq!(
        daemon_should_notify(false, Status::Working, Status::Waiting),
        Some("Needs your input")
    );
    assert_eq!(
        daemon_should_notify(false, Status::Working, Status::Done),
        Some("Finished")
    );
}

#[test]
fn the_summary_puts_the_command_after_the_title() {
    let info = |name: &str, title: Option<&str>, preset: Option<&str>| SessionInfo {
        name: name.into(),
        title: title.map(Into::into),
        preset: preset.map(Into::into),
        ..sample_info()
    };
    let summary = |i: &SessionInfo, command| notification_summary(i, command);
    assert_eq!(
        summary(
            &info("api", Some("vim"), Some("claude")),
            Some("cargo test")
        ),
        "fuxx — api"
    );
    assert_eq!(
        summary(&info("", Some("vim"), Some("claude")), Some("cargo test")),
        "fuxx — vim"
    );
    assert_eq!(
        summary(&info("", None, Some("claude")), Some("cargo test")),
        "fuxx — cargo test"
    );
    assert_eq!(
        summary(&info("", None, Some("claude")), None),
        "fuxx — claude"
    );
    assert_eq!(summary(&info("", None, None), None), "fuxx — ╭∩╮");
}

#[test]
fn the_service_s_banner_names_the_ended_command() {
    use crate::command_name::{Ending, Finished};
    let info = SessionInfo {
        preset: Some("claude".into()),
        ..sample_info()
    };
    let fin = |short: Option<&str>| Finished {
        short: short.map(Into::into),
        ending: Ending::Failed(101),
        ran: Duration::from_secs(40),
    };
    assert_eq!(
        daemon_banner(&info, None, Some(&fin(Some("cargo test"))), "Finished"),
        (
            "fuxx — cargo test".to_string(),
            "Failed (exit 101) after 40s".to_string()
        )
    );
    assert_eq!(
        daemon_banner(&info, None, Some(&fin(None)), "Finished").0,
        "fuxx — command"
    );
    assert_eq!(
        daemon_banner(&info, Some("cargo test"), None, "Finished"),
        ("fuxx — cargo test".to_string(), "Finished".to_string())
    );
    assert_eq!(
        daemon_banner(&info, None, None, "Finished"),
        ("fuxx — claude".to_string(), "Finished".to_string())
    );
}

fn sample_info() -> SessionInfo {
    SessionInfo {
        id: 1,
        name: String::new(),
        project: None,
        preset: None,
        title: None,
        status: "idle".into(),
        note: None,
        progress: None,
        dims: Dims { cols: 80, rows: 24 },
        alive: true,
        created_at: 0,
        pid: None,
    }
}

#[test]
fn ui_clients_are_counted_while_connected() {
    let (d, path) = daemon("uicount");
    assert_eq!(d.shared.ui_clients.load(Ordering::Acquire), 0);
    let _s = connect(&path, Role::Script);
    assert_eq!(d.shared.ui_clients.load(Ordering::Acquire), 0);
    let ui = connect(&path, Role::Ui);
    assert_eq!(d.shared.ui_clients.load(Ordering::Acquire), 1);
    drop(ui);
    let t = Instant::now();
    while d.shared.ui_clients.load(Ordering::Acquire) != 0 {
        assert!(t.elapsed() < Duration::from_secs(5), "never dropped");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn connect(path: &Path, role: Role) -> Client {
    Client::connect(path, role).unwrap().0
}

#[test]
fn a_click_with_a_window_attached_is_sent_to_it_at_once() {
    let mut show = ServiceShow::default();
    assert_eq!(show.click(Some(3), true), ClickAction::Show(3));
    assert_eq!(show.hello(), None, "nothing is held");
    // A banner about no session: macOS brings fuxx forward; nothing to send.
    assert_eq!(show.click(None, true), ClickAction::Nothing);
}

#[test]
fn a_click_with_no_window_is_held_for_the_next_hello_once() {
    let mut show = ServiceShow::default();
    assert_eq!(show.click(Some(3), false), ClickAction::Open);
    assert_eq!(show.hello(), Some(3));
    assert_eq!(show.hello(), None, "only the next window gets it");
}

#[test]
fn a_later_click_with_no_window_replaces_the_held_one() {
    let mut show = ServiceShow::default();
    assert_eq!(show.click(Some(3), false), ClickAction::Open);
    assert_eq!(show.click(Some(5), false), ClickAction::Open);
    assert_eq!(show.hello(), Some(5));
    // One about no session replaces it too: it only brings fuxx forward.
    assert_eq!(show.click(Some(3), false), ClickAction::Open);
    assert_eq!(show.click(None, false), ClickAction::Open);
    assert_eq!(show.hello(), None);
}

/// Frames until `List`'s reply, to see what came before it.
fn frames_before_sessions(c: &mut Client) -> Vec<Frame> {
    c.send(&Frame::List).unwrap();
    recv_until(c, |f| matches!(f, Frame::Sessions(_)))
}

fn shows(frames: &[Frame]) -> Vec<u64> {
    frames
        .iter()
        .filter_map(|f| match f {
            Frame::Show { id } => Some(*id),
            _ => None,
        })
        .collect()
}

/// A click on the service's banner about `sN`, numbered by this service.
fn ours(d: &Running, id: u64) -> Option<Terminal> {
    Some(Terminal {
        run: d.shared.instance,
        id,
    })
}

#[test]
fn a_banner_click_from_an_earlier_run_shows_nothing() {
    let (d, path) = daemon("showrun");
    let earlier = Some(Terminal {
        run: d.shared.instance.wrapping_add(1),
        id: 3,
    });
    // No window: it replaces a held click, and the next window is given nothing to show.
    d.shared.banner_clicked(ours(&d, 7));
    d.shared.banner_clicked(earlier);
    let mut window = connect(&path, Role::Ui);
    assert_eq!(
        shows(&frames_before_sessions(&mut window)),
        Vec::<u64>::new()
    );
    // A window attached: nothing is sent.
    d.shared.banner_clicked(earlier);
    assert_eq!(
        shows(&frames_before_sessions(&mut window)),
        Vec::<u64>::new()
    );
    // A banner from this run still is.
    d.shared.banner_clicked(ours(&d, 3));
    assert_eq!(shows(&frames_before_sessions(&mut window)), vec![3]);
}

#[test]
fn a_banner_click_reaches_the_next_window_after_its_hello_then_every_window_at_once() {
    let (d, path) = daemon("show");
    // No window: held (and fuxx opened, from the app bundle only).
    d.shared.banner_clicked(ours(&d, 7));
    d.shared.banner_clicked(ours(&d, 3));
    // A script is no window: it gets nothing, and the click stays held.
    let mut script = connect(&path, Role::Script);
    assert_eq!(
        shows(&frames_before_sessions(&mut script)),
        Vec::<u64>::new()
    );
    // The next window gets the later click, right after its HelloOk.
    let mut first = connect(&path, Role::Ui);
    assert_eq!(
        first.recv(Duration::from_secs(5)).unwrap(),
        Frame::Show { id: 3 }
    );
    // Only once.
    let mut second = connect(&path, Role::Ui);
    assert_eq!(
        shows(&frames_before_sessions(&mut second)),
        Vec::<u64>::new()
    );
    // With windows attached, a click goes to each at once; nothing is held.
    d.shared.banner_clicked(ours(&d, 5));
    assert_eq!(shows(&frames_before_sessions(&mut first)), vec![5]);
    assert_eq!(shows(&frames_before_sessions(&mut second)), vec![5]);
    assert_eq!(
        shows(&frames_before_sessions(&mut script)),
        Vec::<u64>::new()
    );
    // Once the windows have gone, a click is held again for the next one.
    drop((first, second));
    assert!(eventually(|| lock(&d.shared.windows).outs.is_empty()));
    d.shared.banner_clicked(ours(&d, 9));
    let mut third = connect(&path, Role::Ui);
    assert_eq!(
        third.recv(Duration::from_secs(5)).unwrap(),
        Frame::Show { id: 9 }
    );
}

#[test]
fn waiting_runs_this_threads_run_loop_until_the_daemon_stops() {
    use block2::RcBlock;
    use objc2_foundation::NSRunLoop;
    use std::sync::atomic::AtomicBool;
    let (d, path) = daemon("waitstop");
    // Something for the run loop to do, as a click's callback would be on the main thread.
    let ran = Arc::new(AtomicBool::new(false));
    let flag = ran.clone();
    let block = RcBlock::new(move || flag.store(true, Ordering::Release));
    // SAFETY: the block captures only an `Arc` and runs on this thread's run loop.
    unsafe { NSRunLoop::currentRunLoop().performBlock(&block) };
    let stopper = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        stop(&path, false).map(|r| r.stopping)
    });
    let started = Instant::now();
    d.wait();
    assert!(matches!(stopper.join().unwrap(), Ok(true)));
    assert!(started.elapsed() < Duration::from_secs(5), "wait ended");
    assert!(ran.load(Ordering::Acquire), "the run loop ran meanwhile");
}

#[test]
fn waiting_ends_with_the_idle_exit() {
    let path = temp_sock("waitidle");
    let d = start(&path, Duration::from_millis(200), quiet()).unwrap();
    let started = Instant::now();
    d.wait();
    assert!(started.elapsed() < Duration::from_secs(5));
    assert!(!path.exists(), "the socket is removed");
}

/// The test's environment with `/bin/sh` as the login shell: quick and the same everywhere.
fn sh_env() -> BTreeMap<String, String> {
    let mut env: BTreeMap<String, String> = std::env::vars().collect();
    env.insert("SHELL".into(), "/bin/sh".into());
    env.insert("PS1".into(), "$ ".into());
    env
}

fn create_frame(name: &str) -> Frame {
    Frame::Create(Create {
        cwd: None,
        startup: None,
        env: sh_env(),
        dims: Dims { cols: 80, rows: 24 },
        cell_px: CellPx { w: 8, h: 16 },
        name: Some(name.into()),
        project: None,
        preset: None,
        program: None,
    })
}

/// Frames until (and including) the first matching `stop`; panics after 5 s.
fn recv_until(c: &mut Client, mut stop: impl FnMut(&Frame) -> bool) -> Vec<Frame> {
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut frames = Vec::new();
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match c.recv(left.max(Duration::from_millis(1))) {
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

fn create(c: &mut Client, name: &str) -> u64 {
    c.send(&create_frame(name)).unwrap();
    match recv_until(c, |f| {
        matches!(f, Frame::Created { .. } | Frame::Error { .. })
    })
    .pop()
    .unwrap()
    {
        Frame::Created { id } => id,
        other => panic!("{other:?}"),
    }
}

fn list(c: &mut Client) -> Vec<SessionInfo> {
    c.send(&Frame::List).unwrap();
    match recv_until(c, |f| matches!(f, Frame::Sessions(_))).pop() {
        Some(Frame::Sessions(s)) => s,
        other => panic!("{other:?}"),
    }
}

fn ids(sessions: &[SessionInfo]) -> Vec<u64> {
    sessions.iter().map(|s| s.id).collect()
}

/// Poll `cond` every 20 ms for up to 5 s.
fn eventually(mut cond: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if cond() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    cond()
}

#[test]
fn handshake_ok_names_this_process() {
    let (_d, path) = daemon("hello");
    let (_c, ok) = Client::connect(&path, Role::Ui).unwrap();
    assert_eq!(ok.proto, PROTO_MAX);
    assert_eq!(ok.pid, std::process::id());
    assert_eq!(ok.daemon_version, env!("CARGO_PKG_VERSION"));
}

#[test]
fn handshake_incompatible_replies_then_closes() {
    let (_d, path) = daemon("incompat");
    let mut s = UnixStream::connect(&path).unwrap();
    let hello = Frame::Hello(Hello {
        proto_min: PROTO_MAX + 5,
        proto_max: PROTO_MAX + 9,
        app_version: "9".into(),
        role: Role::Ui,
    });
    s.write_all(&encode(&hello)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let mut got = Vec::new();
    s.read_to_end(&mut got).unwrap(); // ends: the daemon closed it
    let mut d = Decoder::new();
    d.push(&got);
    assert_eq!(
        d.next(),
        Some(Ok(Frame::Incompatible(IncompatibleInfo {
            proto_min: PROTO_MIN,
            proto_max: PROTO_MAX,
        })))
    );
    assert_eq!(d.next(), None);
}

#[test]
fn a_first_frame_other_than_hello_is_an_error_and_closes() {
    let (_d, path) = daemon("nohello");
    let mut s = UnixStream::connect(&path).unwrap();
    s.write_all(&encode(&Frame::List)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let mut got = Vec::new();
    s.read_to_end(&mut got).unwrap();
    let mut d = Decoder::new();
    d.push(&got);
    assert!(matches!(d.next(), Some(Ok(Frame::Error { id: None, .. }))));
}

#[test]
fn create_list_close_and_ids_are_never_reused() {
    let (_d, path) = daemon("crud");
    let mut c = connect(&path, Role::Ui);
    assert_eq!(list(&mut c), vec![]);
    let a = create(&mut c, "one");
    let b = create(&mut c, "two");
    assert_eq!((a, b), (1, 2));
    let sessions = list(&mut c);
    assert_eq!(ids(&sessions), vec![1, 2]);
    assert_eq!(sessions[0].name, "one");
    assert!(sessions.iter().all(|s| s.alive));
    c.send(&Frame::Close { id: a }).unwrap();
    assert!(eventually(|| ids(&list(&mut c)) == vec![2]));
    // A new session gets a new number, never 1 again.
    assert_eq!(create(&mut c, "three"), 3);
}

#[test]
fn listed_session_has_its_shell_pid() {
    let (_d, path) = daemon("pid");
    let mut c = connect(&path, Role::Ui);
    create(&mut c, "one");
    let pid = list(&mut c)[0].pid.expect("the shell's pid");
    // SAFETY: signal 0 only checks that the process exists.
    assert_eq!(unsafe { kill(pid as i32, 0) }, 0, "pid {pid} is alive");
}

unsafe extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
}

#[test]
fn attach_gets_snapshot_then_output_of_input() {
    let (_d, path) = daemon("attach");
    let mut c = connect(&path, Role::Ui);
    let id = create(&mut c, "a");
    c.send(&Frame::Attach { id }).unwrap();
    let first = recv_until(&mut c, |_| true).pop().unwrap();
    let Frame::Snapshot(snap) = first else {
        panic!("{first:?}")
    };
    assert_eq!((snap.id, snap.dims), (id, Dims { cols: 80, rows: 24 }));
    // The echo of the typed line has `$((6*7))`, so only the output has `42X`.
    c.send(&Frame::Input {
        id,
        bytes: b"echo $((6*7))X\r".to_vec(),
    })
    .unwrap();
    let mut text = String::new();
    let frames = recv_until(&mut c, |f| {
        if let Frame::Output { bytes, .. } = f {
            text.push_str(&String::from_utf8_lossy(bytes));
        }
        text.contains("42X")
    });
    // Numbered from just after the snapshot, with no gap.
    let seqs: Vec<u64> = frames
        .iter()
        .filter_map(|f| match f {
            Frame::Output { seq, .. } => Some(*seq),
            _ => None,
        })
        .collect();
    let want: Vec<u64> = (snap.seq + 1..snap.seq + 1 + seqs.len() as u64).collect();
    assert_eq!(seqs, want);
    // ReadText sees it too.
    c.send(&Frame::ReadText(ReadText {
        id,
        scope: "screen".into(),
    }))
    .unwrap();
    let text = match recv_until(&mut c, |f| matches!(f, Frame::Text(_))).pop() {
        Some(Frame::Text(t)) => t.text,
        other => panic!("{other:?}"),
    };
    assert!(text.contains("42X"), "{text}");
}

#[test]
fn attaching_to_an_ended_session_still_listed_says_exited() {
    let path = temp_sock("deadattach");
    let _d = start_with(
        &path,
        Tuning {
            reap: false,
            ..Tuning::new(quiet())
        },
    )
    .unwrap();
    let mut c = connect(&path, Role::Ui);
    let id = create(&mut c, "a");
    c.send(&Frame::Input {
        id,
        bytes: b"exit\r".to_vec(),
    })
    .unwrap();
    assert!(eventually(|| !list(&mut c)[0].alive));
    // Its Exited went out before this client subscribed.
    let mut late = connect(&path, Role::Script);
    late.send(&Frame::Attach { id }).unwrap();
    let frames = recv_until(&mut late, |f| matches!(f, Frame::Exited { .. }));
    assert!(matches!(frames[0], Frame::Snapshot(_)), "{frames:?}");
    let exits = frames
        .iter()
        .filter(|f| matches!(f, Frame::Exited { .. }))
        .count();
    assert_eq!(exits, 1);
}

/// A client that speaks only protocol 1 (an older fuxx).
fn connect_v1(path: &Path) -> Client {
    let mut c = Client {
        stream: UnixStream::connect(path).unwrap(),
        decoder: Decoder::new(),
    };
    c.send(&Frame::Hello(Hello {
        proto_min: 1,
        proto_max: 1,
        app_version: "old".into(),
        role: Role::Script,
    }))
    .unwrap();
    match c.recv(Duration::from_secs(5)).unwrap() {
        Frame::HelloOk(ok) => assert_eq!(ok.proto, 1),
        other => panic!("{other:?}"),
    }
    c
}

#[test]
fn daemon_reports_the_exit_code_before_exited() {
    let path = temp_sock("exitcode");
    let _d = start_with(
        &path,
        Tuning {
            reap: false,
            ..Tuning::new(quiet())
        },
    )
    .unwrap();
    let mut c = connect(&path, Role::Ui);
    let mut old = connect_v1(&path);
    let program = ["/bin/sh", "-c", "read x; exit 255"];
    c.send(&Frame::Create(Create {
        program: Some(program.iter().map(|w| w.to_string()).collect()),
        ..match create_frame("p") {
            Frame::Create(c) => c,
            _ => unreachable!(),
        }
    }))
    .unwrap();
    let id = match recv_until(&mut c, |f| matches!(f, Frame::Created { .. })).pop() {
        Some(Frame::Created { id }) => id,
        other => panic!("{other:?}"),
    };
    for client in [&mut c, &mut old] {
        client.send(&Frame::Attach { id }).unwrap();
        recv_until(client, |f| matches!(f, Frame::Snapshot(_)));
    }
    c.send(&Frame::Input {
        id,
        bytes: b"\r".to_vec(),
    })
    .unwrap();
    let exit = [
        Frame::ExitCode {
            id,
            code: Some(255),
        },
        Frame::Exited { id },
    ];
    let frames = recv_until(&mut c, |f| matches!(f, Frame::Exited { .. }));
    assert_eq!(frames[frames.len() - 2..], exit, "{frames:?}");
    // A version-1 client never sees the new kind.
    let frames = recv_until(&mut old, |f| matches!(f, Frame::Exited { .. }));
    assert!(
        !frames.iter().any(|f| matches!(f, Frame::ExitCode { .. })),
        "{frames:?}"
    );
    // Attaching after the end: the code again, for version 2 only.
    c.send(&Frame::Attach { id }).unwrap();
    let frames = recv_until(&mut c, |f| matches!(f, Frame::Exited { .. }));
    assert_eq!(frames[frames.len() - 2..], exit, "{frames:?}");
    old.send(&Frame::Attach { id }).unwrap();
    let frames = recv_until(&mut old, |f| matches!(f, Frame::Exited { .. }));
    assert!(
        !frames.iter().any(|f| matches!(f, Frame::ExitCode { .. })),
        "{frames:?}"
    );
}

#[test]
fn exited_is_delivered_then_the_session_is_forgotten() {
    let (_d, path) = daemon("exited");
    let mut c = connect(&path, Role::Ui);
    let id = create(&mut c, "a");
    c.send(&Frame::Attach { id }).unwrap();
    c.send(&Frame::Input {
        id,
        bytes: b"exit\r".to_vec(),
    })
    .unwrap();
    recv_until(&mut c, |f| matches!(f, Frame::Exited { id: i } if *i == id));
    assert!(eventually(|| list(&mut c).is_empty()));
    // Attaching to it now says it's gone.
    c.send(&Frame::Attach { id }).unwrap();
    let last = recv_until(&mut c, |f| {
        matches!(f, Frame::Exited { .. } | Frame::Snapshot(_))
    });
    assert_eq!(last.last(), Some(&Frame::Exited { id }));
}

fn resize(id: u64, cols: u16) -> Frame {
    Frame::Resize(Resize {
        id,
        cols,
        rows: 24,
        cell_w: 8,
        cell_h: 16,
    })
}

fn cols(c: &mut Client) -> u16 {
    list(c)[0].dims.cols
}

#[test]
fn only_the_latest_ui_client_resizes() {
    let (_d, path) = daemon("authority");
    let mut ui = connect(&path, Role::Ui);
    let id = create(&mut ui, "a");
    ui.send(&Frame::Attach { id }).unwrap();
    let mut script = connect(&path, Role::Script);
    script.send(&resize(id, 100)).unwrap();
    assert_eq!(cols(&mut script), 80); // ignored: scripts never resize
    ui.send(&resize(id, 90)).unwrap();
    assert!(eventually(|| cols(&mut script) == 90));
    // A new UI takes over, like `tmux attach -d`.
    let mut ui2 = connect(&path, Role::Ui);
    ui.send(&resize(id, 70)).unwrap();
    assert_eq!(cols(&mut ui), 90);
    ui2.send(&resize(id, 60)).unwrap();
    assert_eq!(cols(&mut ui2), 60);
}

#[test]
fn idle_exit_after_no_sessions_and_no_clients() {
    let path = temp_sock("idle");
    let d = start(&path, Duration::from_millis(200), quiet()).unwrap();
    // A client keeps it alive.
    let c = connect(&path, Role::Script);
    std::thread::sleep(Duration::from_millis(500));
    assert!(!d.is_finished());
    drop(c);
    assert!(eventually(|| d.is_finished()));
    assert!(!path.exists(), "the socket is removed");
}

#[test]
fn a_session_keeps_it_alive_without_clients() {
    let path = temp_sock("idlesess");
    let d = start(&path, Duration::from_millis(200), quiet()).unwrap();
    let mut c = connect(&path, Role::Ui);
    create(&mut c, "a");
    drop(c);
    std::thread::sleep(Duration::from_millis(600));
    assert!(!d.is_finished());
}

#[test]
fn stop_is_refused_while_sessions_live_then_forced() {
    let (d, path) = daemon("stop");
    let mut c = connect(&path, Role::Ui);
    let id = create(&mut c, "agent");
    let refused = stop(&path, false).unwrap();
    assert!(!refused.stopping);
    assert_eq!(ids(&refused.sessions), vec![id]);
    assert_eq!(refused.sessions[0].name, "agent");
    assert!(!d.is_finished());
    c.send(&Frame::Attach { id }).unwrap();
    let forced = stop(&path, true).unwrap();
    assert!(forced.stopping);
    // The session was hung up, then the daemon went away.
    recv_until(&mut c, |f| matches!(f, Frame::Exited { .. }));
    assert!(eventually(|| d.is_finished()));
    assert!(!path.exists());
}

#[test]
fn stop_with_no_sessions_just_stops() {
    let (d, path) = daemon("stopempty");
    assert!(stop(&path, false).unwrap().stopping);
    assert!(eventually(|| d.is_finished()));
}

#[test]
fn info_reports_the_daemon() {
    let (_d, path) = daemon("info");
    let mut c = connect(&path, Role::Ui);
    create(&mut c, "a");
    let i = info(&path).unwrap();
    assert_eq!(
        (i.pid, i.version.as_str(), i.proto, i.sessions),
        (std::process::id(), env!("CARGO_PKG_VERSION"), PROTO_MAX, 1)
    );
}

#[test]
fn nothing_listening_is_not_running() {
    let path = temp_sock("none");
    assert!(matches!(info(&path), Err(DaemonError::NotRunning(_))));
    assert!(matches!(stop(&path, true), Err(DaemonError::NotRunning(_))));
}

#[test]
fn socket_paths() {
    let home = Path::new("/Users/me");
    assert_eq!(
        socket_path(home),
        PathBuf::from("/Users/me/Library/Application Support/fuxx/fuxxd.sock")
    );
    assert_eq!(
        client_socket_path(Some("/tmp/x.sock"), Some(home)),
        Some(PathBuf::from("/tmp/x.sock"))
    );
    assert_eq!(
        client_socket_path(Some(""), Some(home)),
        Some(socket_path(home))
    );
    assert_eq!(client_socket_path(None, None), None);
}

#[test]
fn theme_round_trips_and_bad_colours_are_refused() {
    let mut theme = TermColors::default();
    theme.cursor = Some(theme.palette[3]);
    theme.palette[1] = theme.foreground;
    assert_eq!(theme_from_wire(&theme_to_wire(&theme)), Some(theme));
    assert_eq!(
        theme_from_wire(&serde_json::json!({"background": "nope"})),
        None
    );
    assert_eq!(
        theme_from_wire(&serde_json::json!({"palette": ["#000000"]})),
        None,
        "the palette has 16 colours"
    );
    // Absent keys keep the default.
    assert_eq!(
        theme_from_wire(&serde_json::json!({})),
        Some(TermColors::default())
    );
}

fn tuned(name: &str, tuning: Tuning) -> (Running, PathBuf) {
    let path = temp_sock(name);
    (start_with(&path, tuning).unwrap(), path)
}

/// A raw connection that has said `Hello` and read `HelloOk`.
fn raw_hello(path: &Path, role: Role) -> UnixStream {
    let mut s = UnixStream::connect(path).unwrap();
    let hello = Frame::Hello(Hello {
        proto_min: PROTO_MIN,
        proto_max: PROTO_MAX,
        app_version: "t".into(),
        role,
    });
    s.write_all(&encode(&hello)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let mut d = Decoder::new();
    let mut buf = [0u8; 4096];
    loop {
        if let Some(f) = d.next() {
            assert!(matches!(f, Ok(Frame::HelloOk(_))), "{f:?}");
            return s;
        }
        let n = s.read(&mut buf).unwrap();
        assert!(n > 0, "closed during the handshake");
        d.push(&buf[..n]);
    }
}

/// Whether the peer closes `s` within `within` (reading and discarding what comes).
fn closes_within(s: &mut UnixStream, within: Duration) -> bool {
    s.set_read_timeout(Some(within)).unwrap();
    let mut sink = Vec::new();
    s.read_to_end(&mut sink).is_ok()
}

#[test]
fn a_client_that_never_reads_does_not_block_the_others() {
    let (_d, path) = daemon("noread");
    let a = raw_hello(&path, Role::Script);
    let mut flood = a.try_clone().unwrap();
    // Replies pile up unread until A's queue and socket are full and its handler waits.
    std::thread::spawn(move || {
        let info = encode(&Frame::Info);
        for _ in 0..20_000 {
            if flood.write_all(&info).is_err() {
                return;
            }
        }
    });
    std::thread::sleep(Duration::from_millis(500));
    let mut b = connect(&path, Role::Script);
    let answered = b
        .send(&Frame::List)
        .and_then(|()| b.recv(Duration::from_secs(3)));
    // Let A go before asserting, so a failure can't hang the daemon's shutdown.
    let _ = a.shutdown(std::net::Shutdown::Both);
    assert!(
        matches!(answered, Ok(Frame::Sessions(_))),
        "B got {answered:?}"
    );
}

#[test]
fn create_while_exiting_is_refused() {
    let (d, path) = daemon("exitrace");
    let mut c = connect(&path, Role::Ui);
    assert!(stop(&path, false).unwrap().stopping);
    // The exit is decided: no session may start now only to be killed by it.
    let reply = c
        .send(&create_frame("late"))
        .and_then(|()| c.recv(Duration::from_secs(5)));
    assert!(
        !matches!(reply, Ok(Frame::Created { .. })),
        "created during exit: {reply:?}"
    );
    assert!(eventually(|| d.is_finished()));
}

#[test]
fn a_quitting_daemon_refuses_to_insert_sessions() {
    let (d, path) = daemon("insertquit");
    let mut c = connect(&path, Role::Ui);
    let id = create(&mut c, "a");
    let session = d.shared.session(id).unwrap();
    let other = DaemonSession::spawn(
        99,
        CreateSpec::from(match create_frame("b") {
            Frame::Create(c) => c,
            _ => unreachable!(),
        }),
    )
    .unwrap();
    d.shared.closing.store(true, Ordering::Release);
    assert!(d.shared.insert(99, Arc::new(other)).is_err());
    assert!(d.shared.session(99).is_none());
    drop(session);
}

#[test]
fn input_floods_pause_that_client_only_and_drop_nothing() {
    let (d, path) = daemon("backpressure");
    let mut c = connect(&path, Role::Ui);
    // Raw mode and never reading: the terminal's input queue fills, writes stall.
    c.send(&Frame::Create(Create {
        startup: Some("stty raw -echo; echo RE\"\"ADY; sleep 30".into()),
        ..match create_frame("stuck") {
            Frame::Create(c) => c,
            _ => unreachable!(),
        }
    }))
    .unwrap();
    let id = match recv_until(&mut c, |f| matches!(f, Frame::Created { .. })).pop() {
        Some(Frame::Created { id }) => id,
        other => panic!("{other:?}"),
    };
    let read = |c: &mut Client| {
        c.send(&Frame::ReadText(ReadText {
            id,
            scope: "screen".into(),
        }))
        .unwrap();
        match recv_until(c, |f| matches!(f, Frame::Text(_))).pop() {
            Some(Frame::Text(t)) => t.text,
            other => panic!("{other:?}"),
        }
    };
    assert!(eventually(|| read(&mut c).contains("READY")));
    let session = d.shared.session(id).unwrap();

    let mut f = connect(&path, Role::Script);
    const CHUNK: usize = 64 * 1024;
    // More than the per-session queue holds, so the flooder is held back.
    const FRAMES: usize = SESSION_INPUT_QUEUE / CHUNK + 64;
    let sent = Arc::new(AtomicUsize::new(0));
    let counter = sent.clone();
    std::thread::spawn(move || {
        for _ in 0..FRAMES {
            let frame = Frame::Input {
                id,
                bytes: vec![b'x'; CHUNK],
            };
            if f.send(&frame).is_err() {
                return;
            }
            counter.fetch_add(1, Ordering::AcqRel);
        }
    });
    std::thread::sleep(Duration::from_millis(1500));
    let backlog = session.input_backlog();
    assert!(backlog > INPUT_BACKLOG_MAX / 2, "flooded: {backlog}");
    assert!(
        backlog <= INPUT_BACKLOG_MAX + CHUNK,
        "backlog {backlog} over the bound"
    );
    // The flooder is held back (its frames wait unread), not cut off or dropped.
    assert!(sent.load(Ordering::Acquire) < FRAMES);
    // Other clients are unaffected.
    assert_eq!(ids(&list(&mut c)), vec![id]);
    drop(session);
}

#[test]
fn fuxx_session_is_the_new_sessions_own_id() {
    let (_d, path) = daemon("sessenv");
    let mut c = connect(&path, Role::Ui);
    let create = |c: &mut Client, socket: bool, startup: &str| {
        let mut env = sh_env();
        // Whatever the GUI's own environment says.
        env.insert("FUXX_SESSION".into(), "s99".into());
        if socket {
            env.insert("FUXX_SOCKET".into(), "/x/fuxx.sock".into());
        } else {
            env.remove("FUXX_SOCKET");
        }
        c.send(&Frame::Create(Create {
            startup: Some(startup.into()),
            env,
            ..match create_frame("e") {
                Frame::Create(c) => c,
                _ => unreachable!(),
            }
        }))
        .unwrap();
        match recv_until(c, |f| matches!(f, Frame::Created { .. })).pop() {
            Some(Frame::Created { id }) => id,
            other => panic!("{other:?}"),
        }
    };
    // With scripting (FUXX_SOCKET sent): s<id>.
    let id = create(&mut c, true, "echo \"<$FUXX_SESSION>\"");
    let want = format!("<s{id}>");
    assert!(eventually(|| read_screen(&mut c, id).contains(&want)));
    // Without: none, as in M9 (it goes with FUXX_SOCKET).
    let id = create(&mut c, false, "echo \"<${FUXX_SESSION-none}>\"");
    assert!(eventually(|| read_screen(&mut c, id).contains("<none>")));
}

/// Create a `sh` session that runs `startup`; its id.
fn create_running(c: &mut Client, startup: &str) -> u64 {
    c.send(&Frame::Create(Create {
        startup: Some(startup.into()),
        ..match create_frame("s") {
            Frame::Create(c) => c,
            _ => unreachable!(),
        }
    }))
    .unwrap();
    match recv_until(c, |f| matches!(f, Frame::Created { .. })).pop() {
        Some(Frame::Created { id }) => id,
        other => panic!("{other:?}"),
    }
}

fn read_screen(c: &mut Client, id: u64) -> String {
    c.send(&Frame::ReadText(ReadText {
        id,
        scope: "screen".into(),
    }))
    .unwrap();
    match recv_until(c, |f| matches!(f, Frame::Text(_))).pop() {
        Some(Frame::Text(t)) => t.text,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_stuck_session_does_not_hold_up_input_to_another_on_the_same_connection() {
    let (_d, path) = daemon("persession");
    let mut c = connect(&path, Role::Ui);
    const TOTAL: usize = 2 << 20;
    // Raw mode and not reading for 3 s, then it counts what it was sent.
    let stuck = create_running(
        &mut c,
        &format!("stty raw -echo; echo RE\"\"ADY; sleep 3; head -c {TOTAL} | wc -c"),
    );
    let other = create_running(&mut c, "stty -echo");
    assert!(eventually(|| read_screen(&mut c, stuck).contains("READY")));
    let started = Instant::now();
    let mut f = connect(&path, Role::Ui);
    std::thread::spawn(move || {
        for _ in 0..TOTAL / (64 * 1024) {
            let bytes = vec![b'x'; 64 * 1024];
            f.send(&Frame::Input { id: stuck, bytes }).unwrap();
        }
        f.send(&Frame::Input {
            id: other,
            bytes: b"echo B''OK\r".to_vec(),
        })
        .unwrap();
        std::thread::sleep(Duration::from_secs(10)); // keep the connection
    });
    assert!(eventually(|| read_screen(&mut c, other).contains("BOK")));
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "waited for the stuck session"
    );
    // Nothing was dropped: the stuck one got every byte once it read.
    let deadline = Instant::now() + Duration::from_secs(15);
    while !read_screen(&mut c, stuck).contains(&TOTAL.to_string()) {
        assert!(Instant::now() < deadline, "{}", read_screen(&mut c, stuck));
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn input_threads_end_with_their_sessions_on_a_long_lived_connection() {
    let (d, path) = daemon("inputthreads");
    let mut c = connect(&path, Role::Ui);
    let threads = || d.shared.input_threads.load(Ordering::Acquire);
    for i in 0..50 {
        let id = create(&mut c, "t");
        c.send(&Frame::Input {
            id,
            bytes: b"echo hi\r".to_vec(),
        })
        .unwrap();
        if i % 2 == 0 {
            c.send(&Frame::Close { id }).unwrap(); // closed by the client
        } else {
            c.send(&Frame::Input {
                id,
                bytes: b"exit\r".to_vec(),
            })
            .unwrap(); // its program ends by itself
        }
    }
    assert!(threads() > 0, "typing started input threads");
    assert!(
        eventually(|| threads() == 0 && list(&mut c).is_empty()),
        "{} input threads left",
        threads()
    );
    // And typing into a new session on the same connection still works.
    let id = create(&mut c, "after");
    c.send(&Frame::Input {
        id,
        bytes: b"echo $((6*7))N\r".to_vec(),
    })
    .unwrap();
    assert!(eventually(|| read_screen(&mut c, id).contains("42N")));
    assert_eq!(threads(), 1);
}

#[test]
fn write_frames_reach_the_child() {
    let (_d, path) = daemon("write");
    let mut c = connect(&path, Role::Ui);
    let id = create(&mut c, "w");
    c.send(&Frame::Write {
        id,
        bytes: b"echo $((6*7))W\r".to_vec(),
    })
    .unwrap();
    assert!(eventually(|| read_screen(&mut c, id).contains("42W")));
}

#[test]
fn no_hello_in_time_closes_the_connection_and_frees_idle_exit() {
    let (d, path) = tuned(
        "hellotimeout",
        Tuning {
            idle_exit: Duration::from_millis(200),
            hello_timeout: Duration::from_millis(300),
            reap: true,
            ..Tuning::new(quiet())
        },
    );
    let mut silent = UnixStream::connect(&path).unwrap();
    assert!(closes_within(&mut silent, Duration::from_secs(3)));
    assert!(eventually(|| d.is_finished()));
}

#[test]
fn a_bad_length_closes_only_that_connection() {
    let (d, path) = daemon("badlen");
    let mut bad = raw_hello(&path, Role::Script);
    bad.write_all(&[0xff, 0xff, 0xff, 0xff, 0x01]).unwrap();
    assert!(closes_within(&mut bad, Duration::from_secs(3)));
    let mut c = connect(&path, Role::Script);
    assert_eq!(list(&mut c), vec![]);
    assert!(!d.is_finished());
}

#[test]
fn resize_authority_is_released_on_disconnect() {
    let (d, path) = daemon("release");
    let ui = connect(&path, Role::Ui);
    assert_ne!(d.shared.resize_owner.load(Ordering::Acquire), 0);
    drop(ui);
    assert!(eventually(
        || d.shared.resize_owner.load(Ordering::Acquire) == 0
    ));
}

#[test]
fn a_ui_attach_takes_resize_authority() {
    let (_d, path) = daemon("attachauth");
    let mut a = connect(&path, Role::Ui);
    let id = create(&mut a, "a");
    let mut b = connect(&path, Role::Ui); // B holds it now
    a.send(&Frame::Attach { id }).unwrap(); // and A takes it back
    a.send(&resize(id, 90)).unwrap();
    assert_eq!(cols(&mut a), 90);
    b.send(&resize(id, 70)).unwrap();
    assert_eq!(cols(&mut b), 90);
}

#[test]
fn a_long_read_text_scope_is_not_echoed_whole() {
    let (_d, path) = daemon("longscope");
    let mut c = connect(&path, Role::Script);
    c.send(&Frame::ReadText(ReadText {
        id: 1,
        scope: "x".repeat(10_000),
    }))
    .unwrap();
    match recv_until(&mut c, |f| matches!(f, Frame::Error { .. })).pop() {
        Some(Frame::Error { message, .. }) => {
            assert!(message.len() < 120, "{} bytes", message.len())
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn text_scopes() {
    assert_eq!(text_scope("screen"), Some(TextScope::Screen));
    assert_eq!(text_scope("all"), Some(TextScope::All));
    assert_eq!(text_scope("last:5"), Some(TextScope::Last(5)));
    assert_eq!(text_scope("last:x"), None);
    assert_eq!(text_scope("lines"), None);
}

/// What the service asked of its host (Arch 2b): banners and their sounds.
#[derive(Default)]
struct Recorder {
    banners: Mutex<Vec<(String, String, Terminal)>>,
    sounds: AtomicUsize,
}

impl DaemonHost for Recorder {
    fn banner(&self, summary: &str, body: &str, about: Terminal) {
        lock(&self.banners).push((summary.to_owned(), body.to_owned(), about));
    }
    fn banner_sound(&self) {
        self.sounds.fetch_add(1, Ordering::AcqRel);
    }
    fn hear_clicks(&self, _on_click: Box<dyn Fn(Option<Terminal>) + Send + Sync>) {}
    fn open_fuxx(&self) {}
}

/// A session that runs one command (a keystroke starts it: Working; its end mark: Done), seen
/// by a client of `role`; the host's banners and sounds once it has settled.
fn banners_for(role: Role, name: &str) -> (Vec<(String, String, Terminal)>, usize, u64) {
    let path = temp_sock(name);
    let host = Arc::new(Recorder::default());
    let d = start(&path, IDLE_EXIT, host.clone()).unwrap();
    let mut c = connect(&path, role);
    let script = r"stty -echo; read go; sleep 0.3; printf '\033]133;C;cmdline_url=sleep%%205\007'; sleep 0.3; printf 'text\r\n'; sleep 0.3; printf '\033]133;D;0\007'; sleep 30";
    c.send(&Frame::Create(Create {
        program: Some(["/bin/sh", "-c", script].map(String::from).to_vec()),
        ..match create_frame("job") {
            Frame::Create(c) => c,
            _ => unreachable!(),
        }
    }))
    .unwrap();
    let id = match recv_until(&mut c, |f| matches!(f, Frame::Created { .. })).pop() {
        Some(Frame::Created { id }) => id,
        other => panic!("{other:?}"),
    };
    c.send(&Frame::Attach { id }).unwrap();
    recv_until(&mut c, |f| matches!(f, Frame::Snapshot(_)));
    c.send(&Frame::Input {
        id,
        bytes: b"\r".to_vec(),
    })
    .unwrap();
    let done = Frame::Status {
        id,
        status: "done".into(),
    };
    recv_until(&mut c, |f| *f == done);
    let sounds = settled(&host.sounds);
    let banners = lock(&host.banners).clone();
    let run = d.shared.instance;
    (banners, sounds, run)
}

#[test]
fn daemon_banner_goes_through_the_host() {
    let (banners, sounds, run) = banners_for(Role::Script, "host-banner");
    let [(summary, body, about)] = banners.as_slice() else {
        panic!("one banner: {banners:?}");
    };
    // The ended command's short form and how it ended ("Done in 0s").
    assert_eq!(summary, "fuxx — sleep");
    assert!(body.starts_with("Done in "), "{body}");
    assert_eq!(*about, Terminal { run, id: 1 });
    assert_eq!(sounds, 1);
    let (banners, sounds, _) = banners_for(Role::Ui, "host-banner-ui");
    assert!(
        banners.is_empty(),
        "a window does the notifying: {banners:?}"
    );
    assert_eq!(sounds, 0);
}
