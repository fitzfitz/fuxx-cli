use super::*;
use alacritty_terminal::event::VoidListener;
use alacritty_terminal::grid::Dimensions;
use std::path::Path;
use std::sync::mpsc::{RecvTimeoutError, TryRecvError};
use std::time::Duration;

const ID: u64 = 7;

fn sh_spec(script: &str, cols: usize, rows: usize) -> CreateSpec {
    CreateSpec {
        program: Some(vec!["/bin/sh".into(), "-c".into(), script.into()]),
        env: std::env::vars().collect(),
        cwd: None,
        startup: None,
        dims: TermDims { cols, rows },
        cell: CellPx::default(),
        name: None,
        project: None,
        preset: None,
    }
}

fn spawn(script: &str) -> DaemonSession {
    DaemonSession::spawn(ID, sh_spec(script, 40, 6)).unwrap()
}

/// Frames until (and including) the first one matching `stop`; panics after 5 s.
fn recv_until(rx: &FrameReceiver, mut stop: impl FnMut(&Frame) -> bool) -> Vec<Frame> {
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut frames = Vec::new();
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match rx.recv_timeout(left) {
            Ok(f) => {
                let done = stop(&f);
                frames.push(f);
                if done {
                    return frames;
                }
            }
            Err(e) => panic!("{e:?} after {} frames: {frames:?}", frames.len()),
        }
    }
}

fn until_exited(rx: &FrameReceiver) -> Vec<Frame> {
    recv_until(rx, |f| matches!(f, Frame::Exited { .. }))
}

fn output_text(frames: &[Frame]) -> String {
    frames
        .iter()
        .filter_map(|f| match f {
            Frame::Output { bytes, .. } => Some(String::from_utf8_lossy(bytes).into_owned()),
            _ => None,
        })
        .collect()
}

/// The seq of every numbered frame (Output and Resized), in arrival order.
fn seqs(frames: &[Frame]) -> Vec<u64> {
    frames
        .iter()
        .filter_map(|f| match f {
            Frame::Output { seq, .. } => Some(*seq),
            Frame::Resized(r) => Some(r.seq),
            _ => None,
        })
        .collect()
}

/// A GUI-side copy of the Term, built from a snapshot and then fed frames.
struct Replica {
    term: Term<VoidListener>,
    processor: Processor<StdSyncHandler>,
}

impl Replica {
    fn new(snap: &Snapshot) -> Self {
        let dims = TermDims {
            cols: snap.dims.cols as usize,
            rows: snap.dims.rows as usize,
        };
        let mut r = Replica {
            term: Term::new(term_config(), &dims, VoidListener),
            processor: Processor::new(),
        };
        r.processor.advance(&mut r.term, &snap.vt_bytes);
        r
    }

    fn apply(&mut self, frame: &Frame) {
        match frame {
            Frame::Output { bytes, .. } => self.processor.advance(&mut self.term, bytes),
            Frame::Resized(r) => self.term.resize(TermDims {
                cols: r.cols as usize,
                rows: r.rows as usize,
            }),
            _ => {}
        }
    }

    fn encoded(&mut self) -> Vec<u8> {
        vt_snapshot::encode(&mut self.term)
    }
}

fn authoritative(s: &DaemonSession) -> Vec<u8> {
    vt_snapshot::encode(&mut s.state.lock().term)
}

fn assert_same_screen(replica: &mut Replica, s: &DaemonSession) {
    let (a, b) = (replica.encoded(), authoritative(s));
    assert!(
        a == b,
        "replica differs:\nreplica: {:?}\ndaemon:  {:?}",
        String::from_utf8_lossy(&a),
        String::from_utf8_lossy(&b)
    );
}

/// Output fed straight into the session's output path, as the reader would.
fn feed(s: &DaemonSession, bytes: &[u8]) {
    s.state.lock().output(bytes, 0, Instant::now());
}

/// Frames until the output so far contains `text`.
fn until_output(rx: &FrameReceiver, text: &str) -> Vec<Frame> {
    let mut seen = String::new();
    recv_until(rx, |f| {
        seen.push_str(&output_text(std::slice::from_ref(f)));
        seen.contains(text)
    })
}

fn tail_of(chunks: &[&[u8]]) -> Vec<u8> {
    let mut t = SequenceTail::default();
    chunks.iter().for_each(|c| t.feed(c));
    t.bytes().to_vec()
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = fuxx_base::test_temp::dir(&format!("fuxx-ds-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn read(dir: &Path, file: &str) -> String {
    String::from_utf8_lossy(&std::fs::read(dir.join(file)).unwrap_or_default()).into_owned()
}

// --- pure pieces ---

#[test]
fn a_full_queue_drops_its_backlog_for_resync() {
    let (sub, rx) = subscriber(1, 3);
    for seq in 1..=3 {
        assert!(sub.push(Frame::Bell { id: seq }, ID));
    }
    assert!(
        !sub.push(Frame::Bell { id: 4 }, ID),
        "a full queue cuts it off"
    );
    drop(sub); // the session lets go of it
    assert_eq!(rx.try_recv(), Ok(Frame::Resync { id: ID }));
    assert_eq!(rx.try_recv(), Err(TryRecvError::Disconnected));
}

/// Frames are now up to `BATCH_MAX` (64 KiB), so 1024 frames alone would let a stalled
/// client hold 64 MiB. The byte cap restores the old bound: macOS returned about 1 KiB per
/// PTY read, so 1024 frames held about 1 MiB.
#[test]
fn a_stalled_subscriber_resyncs_by_1_mib_of_big_frames() {
    let big = |seq| Frame::Output {
        id: ID,
        seq,
        notifications: 0,
        bytes: vec![b'x'; crate::pty::BATCH_MAX],
    };
    let fits = (QUEUE_BYTES / crate::pty::BATCH_MAX) as u64;
    assert_eq!(QUEUE_BYTES, 1 << 20);
    let (sub, rx) = subscriber(1, QUEUE_CAPACITY);
    for seq in 1..=fits {
        assert!(sub.push(big(seq), ID), "frame {seq} is within 1 MiB");
    }
    // Taking one frame makes room for one more: the count follows what is taken.
    assert!(matches!(rx.try_recv(), Ok(Frame::Output { seq: 1, .. })));
    assert!(sub.push(big(fits + 1), ID), "room was made");
    assert!(
        !sub.push(big(fits + 2), ID),
        "past 1 MiB queued, a stalled subscriber is cut off"
    );
    drop(sub);
    assert_eq!(rx.try_recv(), Ok(Frame::Resync { id: ID }));
    assert_eq!(rx.try_recv(), Err(TryRecvError::Disconnected));
}

#[test]
fn a_queue_delivers_in_order_and_notices_a_dropped_receiver() {
    let (sub, rx) = subscriber(1, 8);
    assert!(sub.push(Frame::Bell { id: 1 }, ID));
    assert!(sub.push(Frame::Bell { id: 2 }, ID));
    assert_eq!(rx.recv(), Ok(Frame::Bell { id: 1 }));
    assert_eq!(
        rx.recv_timeout(Duration::from_millis(10)),
        Ok(Frame::Bell { id: 2 })
    );
    assert_eq!(
        rx.recv_timeout(Duration::from_millis(10)),
        Err(RecvTimeoutError::Timeout)
    );
    drop(rx);
    assert!(!sub.push(Frame::Bell { id: 3 }, ID), "receiver gone");
}

#[test]
fn the_tail_is_an_unfinished_sequence_only() {
    let cases: [(&[&[u8]], &[u8]); 18] = [
        (&[b"plain text\r\n"], b""),
        (&[b"ab\x1b[3"], b"\x1b[3"),
        (&[b"\x1b[", b"3"], b"\x1b[3"),
        (&[b"\x1b[31m"], b""),
        (&[b"\x1b[?1049h"], b""),
        (&[b"\x1b[3\n"], b"\x1b[3"), // the LF already ran: not replayed
        (&[b"\x1b[3\x18x"], b""),    // CAN aborts the sequence
        (&[b"\x1b("], b"\x1b("),
        (&[b"\x1b(B"], b""),
        (&[b"\x1b", b"\x1b["], b"\x1b["),
        (&[b"ab\xc3"], b"\xc3"),
        (&[b"\xe2\x94", b"\x80"], b""),
        (&[b"\xe2\x94x"], b""), // broken UTF-8: the parser already gave up on it
        (&[b"\x1b]2;ti"], b"\x1b]2;ti"),
        (&[b"\x1b]2;title\x07"], b""),
        (&[b"\x1b]2;title\x1b"], b"\x1b"),
        (&[b"\x1b]2;title\x1b\\"], b""),
        (&[b"\x1bP1$qm"], b"\x1bP1$qm"),
    ];
    for (chunks, tail) in cases {
        assert_eq!(
            tail_of(chunks),
            tail,
            "{:?}",
            chunks.concat().escape_ascii().to_string()
        );
    }
}

#[test]
fn an_overlong_sequence_is_dropped_from_the_tail() {
    let mut t = SequenceTail::default();
    t.feed(b"\x1b]52;c;");
    t.feed(&[b'A'; TAIL_LIMIT]);
    assert_eq!(t.bytes(), b"");
    t.feed(b"\x07\x1b[1");
    assert_eq!(t.bytes(), b"\x1b[1", "the scanner starts over");
}

#[test]
fn create_frame_becomes_a_spec() {
    let spec = CreateSpec::from(mux_proto::Create {
        cwd: Some("/tmp".into()),
        startup: Some("claude".into()),
        env: BTreeMap::from([("A".into(), "1".into())]),
        dims: Dims {
            cols: 100,
            rows: 30,
        },
        cell_px: mux_proto::CellPx { w: 8, h: 17 },
        name: Some("n".into()),
        project: Some("p".into()),
        preset: Some("agent".into()),
        program: None,
    });
    assert_eq!(spec.program, None);
    assert_eq!(spec.cwd, Some(PathBuf::from("/tmp")));
    assert_eq!(spec.startup.as_deref(), Some("claude"));
    assert_eq!(spec.env.get("A").map(String::as_str), Some("1"));
    assert_eq!(
        spec.dims,
        TermDims {
            cols: 100,
            rows: 30
        }
    );
    assert_eq!(
        spec.cell,
        CellPx {
            width: 8,
            height: 17
        }
    );
    assert_eq!(
        (spec.name, spec.project, spec.preset),
        (Some("n".into()), Some("p".into()), Some("agent".into()))
    );
}

#[test]
fn a_create_with_a_program_keeps_it_and_drops_startup() {
    let create = mux_proto::Create {
        cwd: None,
        startup: Some("claude".into()),
        env: BTreeMap::new(),
        dims: Dims { cols: 80, rows: 24 },
        cell_px: mux_proto::CellPx { w: 8, h: 17 },
        name: None,
        project: None,
        preset: None,
        program: Some(vec!["ssh".into(), "host".into()]),
    };
    let spec = CreateSpec::from(create);
    assert_eq!(spec.program, Some(vec!["ssh".into(), "host".into()]));
    assert_eq!(
        spec.startup, None,
        "typed into ssh it would reach the remote"
    );
    assert_eq!(spec.command().get_argv(), &["ssh", "host"]);
}

#[test]
fn an_oversized_snapshot_drops_the_oldest_history() {
    let dims = TermDims { cols: 20, rows: 4 };
    let mut term = Term::new(term_config(), &dims, VoidListener);
    let mut processor: Processor<StdSyncHandler> = Processor::new();
    for i in 0..500 {
        processor.advance(&mut term, format!("line {i}\r\n").as_bytes());
    }
    let full = vt_snapshot::encode(&mut term);
    assert_eq!(bounded_snapshot(&mut term, usize::MAX), full);
    let budget = full.len() / 4;
    let bytes = bounded_snapshot(&mut term, budget);
    assert!(bytes.len() <= budget, "{} > {budget}", bytes.len());
    let mut rebuilt = Term::new(term_config(), &dims, VoidListener);
    Processor::<StdSyncHandler>::new().advance(&mut rebuilt, &bytes);
    assert!(rebuilt.grid().history_size() < term.grid().history_size());
    assert!(rebuilt.grid().history_size() > 0, "kept what fits");
    let screen = |t: &Term<VoidListener>| grid::text_lines(t, TextScope::Screen);
    assert_eq!(screen(&rebuilt), screen(&term));
    assert!(grid::text_lines(&rebuilt, TextScope::All).contains("line 499"));
}

// --- with a real child ---

/// Attach between `before` and `after`: the replica must match once `after` has arrived.
fn attach_between(before: &[u8], after: &[u8]) {
    let s = spawn("sleep 30");
    feed(&s, b"start ");
    feed(&s, before);
    let (sub, rx) = subscriber(1, QUEUE_CAPACITY);
    let snap = s.attach(sub);
    feed(&s, after);
    let mut replica = Replica::new(&snap);
    while let Ok(f) = rx.try_recv() {
        replica.apply(&f);
    }
    assert_same_screen(&mut replica, &s);
}

#[test]
fn attach_mid_csi_carries_the_unfinished_bytes() {
    attach_between(b"\x1b[3", b"1mX");
}

#[test]
fn attach_mid_utf8_carries_the_unfinished_bytes() {
    attach_between(b"\xc3", b"\xa9 done");
}

#[test]
fn attach_mid_alt_screen_switch_carries_the_unfinished_bytes() {
    attach_between(b"\x1b[?10", b"49halt screen");
}

#[test]
fn attach_mid_osc_title_carries_the_unfinished_bytes() {
    attach_between(b"\x1b]2;hel", b"lo\x07after");
}

#[test]
fn attach_mid_csi_does_not_replay_a_control_that_already_ran() {
    attach_between(b"\x1b[3\n", b"1mX");
}

#[test]
fn close_ends_everything_even_while_a_job_holds_the_terminal() {
    // The job ignores SIGHUP, leaves the session and keeps the terminal open.
    let s = spawn(
        r#"(trap "" HUP; exec perl -MPOSIX -e 'POSIX::setsid(); sleep 8') & echo started; sleep 30"#,
    );
    let (sub, rx) = subscriber(1, QUEUE_CAPACITY);
    s.attach(sub);
    until_output(&rx, "started");
    s.close();
    // Sent by close itself, not by the reader's EOF later.
    assert_eq!(rx.try_recv(), Ok(Frame::Exited { id: ID }));
    assert!(!s.info().alive);
    assert!(
        s.state.lock().to_child.is_none(),
        "the writer's queue is closed"
    );
    let deadline = Instant::now() + Duration::from_secs(2);
    while Arc::strong_count(&s.state) > 1 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(Arc::strong_count(&s.state), 1, "the reader thread ended");
    s.close();
    assert_eq!(rx.try_recv(), Err(TryRecvError::Empty), "Exited only once");
}

#[test]
fn exited_is_sent_once_when_closed_after_exit() {
    let s = spawn("read x");
    let (sub, rx) = subscriber(1, QUEUE_CAPACITY);
    s.attach(sub);
    s.input(b"\r");
    until_exited(&rx);
    s.close();
    assert_eq!(rx.try_recv(), Err(TryRecvError::Empty));
}

#[test]
fn write_is_not_typing_but_input_is() {
    let s = spawn("stty -echo; sleep 30");
    let (sub, rx) = subscriber(1, QUEUE_CAPACITY);
    s.attach(sub);
    s.write(b"\x1b[M !!"); // a mouse report
    let out_at = Instant::now() + Duration::from_millis(500);
    s.state.lock().output(b"redraw\r\n", 0, out_at);
    assert_eq!(s.info().status, "idle", "a mouse report counted as typing");
    let statuses = std::iter::from_fn(|| rx.try_recv().ok())
        .filter(|f| matches!(f, Frame::Status { .. }))
        .count();
    assert_eq!(statuses, 0);
    s.input(b"go");
    let out_at = Instant::now() + Duration::from_millis(500);
    s.state.lock().output(b"busy\r\n", 0, out_at);
    recv_until(
        &rx,
        |f| matches!(f, Frame::Status { id: ID, status } if status == "working"),
    );
    // Written bytes still count in the backlog the daemon pushes back on.
    let s = spawn("stty raw -echo; echo ready; sleep 30");
    let (sub, rx) = subscriber(1, QUEUE_CAPACITY);
    s.attach(sub);
    until_output(&rx, "ready");
    for _ in 0..64 {
        s.write(&[b'x'; 1024]);
    }
    assert!(s.input_backlog() > 0);
}

#[test]
fn input_backlog_counts_bytes_the_child_has_not_taken() {
    // Raw mode and not reading: the terminal's input queue fills and writes stall.
    let s = spawn("stty raw -echo; echo ready; sleep 30");
    let (sub, rx) = subscriber(1, QUEUE_CAPACITY);
    s.attach(sub);
    until_output(&rx, "ready");
    let started = Instant::now();
    for _ in 0..64 {
        s.input(&[b'x'; 1024]);
    }
    assert!(started.elapsed() < Duration::from_secs(1), "input blocked");
    assert!(s.input_backlog() > 0);
    assert!(s.input_backlog() <= 64 * 1024);

    // A child that reads everything drains it to zero.
    let s = spawn("stty raw -echo; echo ready; cat > /dev/null");
    let (sub, rx) = subscriber(1, QUEUE_CAPACITY);
    s.attach(sub);
    until_output(&rx, "ready");
    for _ in 0..64 {
        s.input(&[b'x'; 1024]);
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    while s.input_backlog() > 0 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(s.input_backlog(), 0);
}

#[test]
fn a_new_session_s_term_starts_with_the_marker() {
    use crate::terminal::CURSOR_UNSET;
    use alacritty_terminal::vte::ansi::{CursorShape, CursorStyle};
    let s = DaemonSession::spawn(ID, sh_spec("sleep 30", 40, 6)).unwrap();
    let mut state = s.state.lock();
    assert_eq!(state.term.cursor_style(), CURSOR_UNSET);
    let State {
        term, processor, ..
    } = &mut *state;
    processor.advance(term, b"\x1b[6 q");
    assert_eq!(
        term.cursor_style(),
        CursorStyle {
            shape: CursorShape::Beam,
            blinking: false
        }
    );
    processor.advance(term, b"\x1b[0 q");
    assert_eq!(term.cursor_style(), CURSOR_UNSET);
}

#[test]
fn sizes_are_clamped() {
    let s = DaemonSession::spawn(ID, sh_spec("sleep 30", 5000, 2000)).unwrap();
    let max = Dims {
        cols: MAX_COLS as u16,
        rows: MAX_ROWS as u16,
    };
    assert_eq!(s.info().dims, max);
    s.resize(TermDims { cols: 40, rows: 6 }, CellPx::default());
    let (sub, rx) = subscriber(1, QUEUE_CAPACITY);
    s.attach(sub);
    s.resize(
        TermDims {
            cols: 3000,
            rows: 9,
        },
        CellPx::default(),
    );
    let frames = recv_until(&rx, |f| matches!(f, Frame::Resized(_)));
    assert!(matches!(
        frames.last(),
        Some(Frame::Resized(r)) if (r.cols, r.rows) == (max.cols, 9)
    ));
    assert_eq!(s.state.lock().term.columns(), MAX_COLS);
}

#[test]
fn a_full_size_screen_with_a_colour_per_cell_is_sent_whole() {
    let dims = TermDims {
        cols: MAX_COLS,
        rows: MAX_ROWS,
    };
    let mut term = Term::new(term_config(), &dims, VoidListener);
    let mut bytes = Vec::new();
    for i in 0..MAX_COLS * MAX_ROWS {
        let (r, g, b) = (i % 251, i % 241, i % 239);
        bytes.extend_from_slice(format!("\x1b[38;2;{r};{g};{b}m\u{e9}").as_bytes());
    }
    Processor::<StdSyncHandler>::new().advance(&mut term, &bytes);
    let budget = MAX_FRAME - SNAPSHOT_HEADROOM;
    let snap = bounded_snapshot(&mut term, budget);
    assert!(snap.len() <= budget, "{}", snap.len());
    let mut rebuilt = Term::new(term_config(), &dims, VoidListener);
    Processor::<StdSyncHandler>::new().advance(&mut rebuilt, &snap);
    let screen = |t: &Term<VoidListener>| grid::text_lines(t, TextScope::Screen);
    assert_eq!(screen(&rebuilt), screen(&term));
}

#[test]
fn a_screen_too_big_for_any_frame_falls_back_to_a_blank_snapshot() {
    let dims = TermDims { cols: 20, rows: 4 };
    let mut term = Term::new(term_config(), &dims, VoidListener);
    // Combining marks are unbounded per cell, so no size limit alone can cap a screen.
    let marks = "e".to_string() + &"\u{301}".repeat(500);
    Processor::<StdSyncHandler>::new().advance(&mut term, marks.as_bytes());
    assert_eq!(bounded_snapshot(&mut term, 600), b"\x1bc");
}

#[test]
fn output_frames_are_numbered_in_order() {
    let s = spawn("read go; for i in $(seq 1 30); do echo line$i; done");
    let (sub, rx) = subscriber(1, QUEUE_CAPACITY);
    let snap = s.attach(sub);
    s.input(b"\r");
    let frames = until_exited(&rx);
    let seqs = seqs(&frames);
    assert!(seqs.len() > 1, "{frames:?}");
    let expected: Vec<u64> = (snap.seq + 1..=snap.seq + seqs.len() as u64).collect();
    assert_eq!(seqs, expected);
    assert!(output_text(&frames).contains("line30"));
    assert!(s.text(TextScope::Screen).contains("line30"));
    assert!(!s.info().alive);
}

#[test]
fn attach_mid_stream_gives_a_snapshot_then_every_later_frame() {
    let s = spawn(
        r"burst() { for i in $(seq $1 $2); do printf '\033[3%dm' $((i % 8)); seq 1 50; done; }
              burst 1 20; echo half; read go; burst 21 40",
    );
    let (first, first_rx) = subscriber(1, QUEUE_CAPACITY);
    let first_snap = s.attach(first);
    let mut first_frames = until_output(&first_rx, "half");
    let (late, late_rx) = subscriber(2, QUEUE_CAPACITY);
    let late_snap = s.attach(late);
    assert!(late_snap.seq > first_snap.seq, "attached mid-stream");
    s.input(b"\r");

    let late_frames = until_exited(&late_rx);
    let late_seqs = seqs(&late_frames);
    assert!(!late_seqs.is_empty(), "the stream went on after attach");
    assert_eq!(late_seqs[0], late_snap.seq + 1, "no gap, no overlap");
    let mut late_replica = Replica::new(&late_snap);
    late_frames.iter().for_each(|f| late_replica.apply(f));
    assert_same_screen(&mut late_replica, &s);

    let mut first_replica = Replica::new(&first_snap);
    first_frames.extend(until_exited(&first_rx));
    first_frames.iter().for_each(|f| first_replica.apply(f));
    assert_same_screen(&mut first_replica, &s);
}

#[test]
fn attach_during_a_synchronized_update_misses_nothing() {
    let s = spawn(r"stty -echo; printf '\033[?2026hpart1'; read go; printf ' part2\033[?2026l'");
    let (first, first_rx) = subscriber(1, QUEUE_CAPACITY);
    s.attach(first);
    recv_until(&first_rx, |f| matches!(f, Frame::Output { .. }));
    let (late, late_rx) = subscriber(2, QUEUE_CAPACITY);
    let snap = s.attach(late);
    s.input(b"\r");
    let mut replica = Replica::new(&snap);
    until_exited(&late_rx).iter().for_each(|f| replica.apply(f));
    assert_same_screen(&mut replica, &s);
    assert!(s.text(TextScope::Screen).contains("part1 part2"));
}

#[test]
fn a_cursor_position_query_is_answered_with_no_client_attached() {
    let dir = temp_dir("cpr");
    let mut spec = sh_spec(
        r#"stty raw -echo min 0 time 30; printf '\033[6n'; dd bs=64 count=1 2>/dev/null > "$OUT/cpr""#,
        40,
        6,
    );
    spec.env.insert("OUT".into(), dir.display().to_string());
    let s = DaemonSession::spawn(ID, spec).unwrap();
    let (sub, rx) = subscriber(1, QUEUE_CAPACITY);
    s.attach(sub); // only to see the exit: nothing is answered through it
    until_exited(&rx);
    assert_eq!(read(&dir, "cpr"), "\x1b[1;1R");
}

#[test]
fn colour_attribute_and_size_queries_are_answered_from_the_last_theme_and_cell() {
    let dir = temp_dir("queries");
    let mut spec = sh_spec(
        r#"read go; stty raw -echo min 0 time 30
               q() { printf "$1"; dd bs=64 count=1 2>/dev/null > "$OUT/$2"; }
               q '\033[c' da1; q '\033]11;?\007' bg; q '\033[14t' px"#,
        80,
        24,
    );
    spec.env.insert("OUT".into(), dir.display().to_string());
    spec.cell = CellPx {
        width: 8,
        height: 17,
    };
    let s = DaemonSession::spawn(ID, spec).unwrap();
    let theme = TermColors {
        background: crate::term_colors::parse_color("#123456").unwrap(),
        ..TermColors::default()
    };
    s.set_theme(theme);
    let (sub, rx) = subscriber(1, QUEUE_CAPACITY);
    s.attach(sub);
    s.input(b"\r"); // only now does the child ask
    until_exited(&rx);
    assert_eq!(read(&dir, "da1"), "\x1b[?6c");
    assert_eq!(read(&dir, "bg"), "\x1b]11;rgb:1212/3434/5656\x07");
    assert_eq!(read(&dir, "px"), "\x1b[4;408;640t");
}

#[test]
fn resize_is_numbered_into_the_output_stream() {
    let s = spawn(
        "stty -echo; printf 'a long line that wraps past forty columns, then some'; read go; stty size",
    );
    let (sub, rx) = subscriber(1, QUEUE_CAPACITY);
    let snap = s.attach(sub);
    let mut frames = until_output(&rx, "then some");
    let cell = CellPx {
        width: 8,
        height: 17,
    };
    s.resize(TermDims { cols: 30, rows: 9 }, cell);
    s.resize(TermDims { cols: 30, rows: 9 }, cell); // unchanged: no frame
    s.resize(TermDims { cols: 0, rows: 0 }, cell); // ignored
    s.input(b"\r");
    frames.extend(until_exited(&rx));

    let seqs = seqs(&frames);
    let expected: Vec<u64> = (snap.seq + 1..=snap.seq + seqs.len() as u64).collect();
    assert_eq!(seqs, expected, "Resized takes its own seq");
    let resized: Vec<_> = frames
        .iter()
        .filter_map(|f| match f {
            Frame::Resized(r) => Some(r.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(resized.len(), 1, "{frames:?}");
    assert_eq!(
        (resized[0].id, resized[0].cols, resized[0].rows),
        (ID, 30, 9)
    );
    let resized_at = frames
        .iter()
        .position(|f| matches!(f, Frame::Resized(_)))
        .unwrap();
    assert!(
        output_text(&frames[resized_at..]).contains("9 30"),
        "the child saw the new size after the Resized frame"
    );
    let mut replica = Replica::new(&snap);
    frames.iter().for_each(|f| replica.apply(f));
    assert_same_screen(&mut replica, &s);
    assert_eq!(s.info().dims, Dims { cols: 30, rows: 9 });
}

#[test]
fn an_overflowing_subscriber_gets_resync() {
    let s = spawn("sleep 30");
    let (slow, slow_rx) = subscriber(1, 4);
    let (watch, watch_rx) = subscriber(2, QUEUE_CAPACITY);
    s.attach(slow);
    s.attach(watch);
    for i in 1..=20 {
        feed(&s, format!("{i}\r\n").as_bytes());
    }
    assert_eq!(
        seqs(&std::iter::from_fn(|| watch_rx.try_recv().ok()).collect::<Vec<_>>()).len(),
        20
    );
    assert_eq!(slow_rx.try_recv(), Ok(Frame::Resync { id: ID }));
    assert_eq!(slow_rx.try_recv(), Err(TryRecvError::Disconnected));
    // Re-attaching gets a fresh snapshot.
    let (again, _rx) = subscriber(1, 4);
    assert!(String::from_utf8_lossy(&s.attach(again).vt_bytes).contains("20"));
}

#[test]
fn status_goes_working_then_settles_once_quiet() {
    let s = spawn("stty -echo; sleep 30");
    let (sub, rx) = subscriber(1, QUEUE_CAPACITY);
    s.attach(sub);
    s.input(b"go");
    // Output well past the echo window, as the reader would report it.
    let out_at = Instant::now() + Duration::from_millis(500);
    s.state.lock().output(b"busy\r\n", 0, out_at);
    recv_until(
        &rx,
        |f| matches!(f, Frame::Status { id: ID, status } if status == "working"),
    );
    assert_eq!(s.info().status, "working");
    assert!(s.tick(out_at).is_empty(), "not quiet yet");
    let later = out_at + crate::status::IDLE_AFTER;
    let done = Frame::Status {
        id: ID,
        status: "done".into(),
    };
    assert_eq!(s.tick(later), vec![done.clone()]);
    recv_until(&rx, |f| *f == done);
    assert_eq!(s.info().status, "done");
}

/// The status frames among `frames`.
fn statuses(frames: &[Frame]) -> Vec<&str> {
    frames
        .iter()
        .filter_map(|f| match f {
            Frame::Status { status, .. } => Some(status.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn an_end_mark_settles_the_service_s_status_at_once() {
    // A typed line starts it; `sh` prints each part well past the echo window, as the real
    // shell's output comes. The first command: C, text, D. The second has no keystroke
    // before it (pasted lines, or marks a program printed): it is named and re-arms
    // nothing. `END` closes the run.
    let s = spawn(
        r"stty -echo; read go; sleep 0.3; printf '\033]133;C;cmdline_url=sleep%%205\007'; sleep 0.3; printf 'text\r\n'; sleep 0.3; printf '\033]133;D;0\007'; printf 'prompt\r\n'; sleep 0.4; printf '\033]133;C;cmdline_url=sleep%%206\007'; sleep 0.4; printf 'more\r\n'; sleep 0.4; printf '\033]133;D;0\007'; sleep 0.4; printf 'END'; sleep 30",
    );
    let (sub, rx) = subscriber(1, QUEUE_CAPACITY);
    s.attach(sub);
    let started = Instant::now();
    s.input(b"\r");
    let done = Frame::Status {
        id: ID,
        status: "done".into(),
    };
    let frames = recv_until(&rx, |f| *f == done);
    assert!(
        started.elapsed() < crate::status::IDLE_AFTER,
        "the end mark settled it, not the silence guess"
    );
    // The bytes first: an Output frame holding the D comes before the Done.
    let end_mark = frames.iter().position(
        |f| matches!(f, Frame::Output { bytes, .. } if bytes.windows(7).any(|w| w == b"133;D;0")),
    );
    assert!(
        end_mark.is_some(),
        "no Output with the end mark: {frames:?}"
    );
    assert_eq!(statuses(&frames), ["working", "done"], "{frames:?}");
    assert_eq!(s.info().status, "done");
    assert_eq!(
        s.take_ended().map(|f| f.name().to_string()).as_deref(),
        Some("sleep") // `sleep` takes no subcommand: its argument isn't shown
    );
    // The prompt printed after the mark, and a second command with no keystroke before it,
    // make no Working and no second Done (and nothing is left to settle later).
    let rest = recv_until(
        &rx,
        |f| matches!(f, Frame::Output { bytes, .. } if bytes.ends_with(b"END")),
    );
    assert!(statuses(&rest).is_empty(), "a second status: {rest:?}");
    assert_eq!(s.info().status, "done");
    assert!(
        s.tick(Instant::now() + 10 * crate::status::IDLE_AFTER)
            .is_empty(),
        "a later tick settled again"
    );
    assert_eq!(s.take_ended(), None, "nothing new ended");
}

#[test]
fn the_service_knows_the_running_command() {
    let s = spawn(
        r"stty -echo; read a; printf '\033]133;C;cmdline_url=sleep%%205\007'; sleep 0.4; printf 'text\r\n'; read b; printf '\033]133;D;0\007'; read c; sleep 30",
    );
    let (sub, rx) = subscriber(1, QUEUE_CAPACITY);
    s.attach(sub);
    assert_eq!(s.command(), None);
    s.input(b"\r");
    let deadline = Instant::now() + Duration::from_secs(5);
    while s.command().is_none() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(s.command().as_deref(), Some("sleep"));
    assert_eq!(s.take_ended(), None, "nothing has ended");
    // It works (the text came past the echo window), so its end settles Done.
    recv_until(
        &rx,
        |f| matches!(f, Frame::Status { status, .. } if status == "working"),
    );
    s.input(b"\r");
    while s.command().is_some() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(s.command(), None);
    let fin = s.take_ended().expect("the ending is kept");
    assert_eq!(fin.name(), "sleep");
    assert_eq!(fin.ending, crate::command_name::Ending::Done);
    assert_eq!(s.take_ended(), None, "given once");
}

#[test]
fn the_redraw_after_a_resize_is_not_work() {
    let s = spawn("stty -echo; sleep 30");
    let (sub, rx) = subscriber(1, QUEUE_CAPACITY);
    s.attach(sub);
    s.input(b"go");
    s.resize(TermDims { cols: 50, rows: 12 }, CellPx::default());
    // The child's redraw for the new size, past the echo window but inside the resize one.
    let out_at = Instant::now() + Duration::from_millis(300);
    s.state.lock().output(b"prompt\r\n", 0, out_at);
    assert_eq!(s.info().status, "idle");
    assert!(
        !std::iter::from_fn(|| rx.try_recv().ok()).any(|f| matches!(f, Frame::Status { .. })),
        "a redraw changed the status"
    );
    // Past the window, output is work again.
    let later = out_at + crate::status::RESIZE_WINDOW;
    s.state.lock().output(b"busy\r\n", 0, later);
    assert_eq!(s.info().status, "working");
}

#[test]
fn title_bell_and_exit_go_out_as_frames() {
    let s = spawn(r"stty -echo; read go; printf '\033]2;hello\007'; printf '\007'; read go");
    let (sub, rx) = subscriber(1, QUEUE_CAPACITY);
    s.attach(sub);
    s.input(b"\r");
    let frames = recv_until(&rx, |f| matches!(f, Frame::Bell { .. }));
    assert!(frames.contains(&Frame::Title {
        id: ID,
        title: Some("hello".into())
    }));
    let (again, _rx) = subscriber(2, QUEUE_CAPACITY);
    assert_eq!(s.attach(again).title.as_deref(), Some("hello"));
    assert_eq!(s.info().title.as_deref(), Some("hello"));
    s.input(b"\r");
    until_exited(&rx);
}

#[test]
fn startup_env_and_metadata() {
    let mut spec = sh_spec(
        r#"read line; printf "got:$line term:$TERM t:$FUXX_T user:[$USER]""#,
        60,
        4,
    );
    spec.env = BTreeMap::from([
        ("PATH".into(), "/usr/bin:/bin".into()),
        ("FUXX_T".into(), "yes".into()),
    ]);
    spec.startup = Some("hi".into());
    spec.name = Some("agent".into());
    let s = DaemonSession::spawn(ID, spec).unwrap();
    let (sub, rx) = subscriber(1, QUEUE_CAPACITY);
    s.attach(sub);
    until_exited(&rx);
    let text = s.text(TextScope::Screen);
    assert!(
        text.contains("got:hi term:xterm-256color t:yes user:[]"),
        "{text}"
    );
    let info = s.info();
    assert_eq!((info.id, info.name.as_str()), (ID, "agent"));
    s.set_meta(&SetMeta {
        id: ID,
        name: None,
        project: Some(Some("p".into())),
        preset: None,
        note: Some(Some("n".into())),
        progress: None,
    });
    s.set_meta(&SetMeta {
        id: ID,
        name: None,
        project: None,
        preset: None,
        note: Some(None),
        progress: None,
    });
    let info = s.info();
    assert_eq!(info.name, "agent");
    assert_eq!(info.project.as_deref(), Some("p"));
    assert_eq!(info.note, None);
}

#[test]
fn close_kills_the_child() {
    let s = spawn("sleep 30");
    let (sub, rx) = subscriber(1, QUEUE_CAPACITY);
    s.attach(sub);
    s.close();
    until_exited(&rx);
    assert!(!s.info().alive);
}

#[test]
fn the_service_tags_its_session() {
    use crate::blocks::{self, Outcome};
    let s = spawn(
        r"printf '\033]133;A\007$ \033]133;B\007ls\n\033]133;C;cmdline_url=ls\007a\n\033]133;D;0\007\033]133;A\007$ \033]133;B\007'; sleep 5",
    );
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut found = Vec::new();
    while Instant::now() < deadline {
        found = blocks::list(&s.state.lock().term);
        if found.first().is_some_and(|b| b.outcome != Outcome::Running) {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].outcome, Outcome::Ok);
    assert_eq!(found[0].cmd.as_deref(), Some("ls"));
    assert_eq!(
        blocks::output_text(&s.state.lock().term, &found[0].id).as_deref(),
        Some("a")
    );
}
