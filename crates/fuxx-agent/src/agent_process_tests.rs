use super::*;

unsafe extern "C" {
    /// Only to ask whether a group still exists (signal 0 sends nothing); signals that act go
    /// through `fuxx_base::proc`.
    fn kill(pid: c_int, sig: c_int) -> c_int;
}

/// The perf chore: what the process said while the tab was busy comes as one batch (one
/// row sync for a burst), never more than `PUMP_BATCH`.
#[test]
fn a_burst_is_drained_as_one_batch() {
    let (tx, mut rx) = futures::channel::mpsc::unbounded();
    for n in 0..5 {
        tx.unbounded_send(n).unwrap();
    }
    assert_eq!(drain_ready(100, &mut rx, 10), vec![100, 0, 1, 2, 3, 4]);
    assert_eq!(drain_ready(7, &mut rx, 10), vec![7], "nothing more ready");
    for n in 0..(PUMP_BATCH * 2) {
        tx.unbounded_send(n).unwrap();
    }
    assert_eq!(drain_ready(0, &mut rx, PUMP_BATCH).len(), PUMP_BATCH);
}
use futures::channel::mpsc::{TryRecvError, UnboundedReceiver, unbounded};

fn argv(script: &str) -> Vec<String> {
    vec!["/bin/sh".into(), "-c".into(), script.into()]
}

fn start(argv: &[String]) -> (AgentProcess, UnboundedReceiver<ProcessEvent>) {
    let (tx, rx) = unbounded();
    (spawn(argv, Path::new("/"), None, &[], tx), rx)
}

/// The next event other than `Ended`, or panic after 5 s.
fn next(rx: &mut UnboundedReceiver<ProcessEvent>) -> ProcessEvent {
    loop {
        match next_raw(rx) {
            ProcessEvent::Ended { .. } | ProcessEvent::ErrLine(_) => {}
            event => return event,
        }
    }
}

/// The next event, `Ended` included, or panic after 5 s.
fn next_raw(rx: &mut UnboundedReceiver<ProcessEvent>) -> ProcessEvent {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match rx.try_recv() {
            Ok(event) => return event,
            Err(TryRecvError::Closed) => panic!("event channel closed"),
            Err(TryRecvError::Empty) if Instant::now() > deadline => {
                panic!("timed out waiting for an event")
            }
            Err(TryRecvError::Empty) => std::thread::sleep(Duration::from_millis(5)),
        }
    }
}

fn line(text: &str) -> ProcessEvent {
    ProcessEvent::Line(text.to_string())
}

/// The provider's environment (prompt suggestions' switch) reaches the agent's process.
#[test]
fn extra_env_reaches_the_process() {
    let (tx, mut rx) = unbounded();
    let env = vec![("FUXX_TEST_SUGGEST".to_string(), "1".to_string())];
    let _process = spawn(
        &argv("echo \"[$FUXX_TEST_SUGGEST]\""),
        Path::new("/"),
        None,
        &env,
        tx,
    );
    assert_eq!(next(&mut rx), line("[1]"));
}

#[test]
fn echoes_lines_back() {
    let (process, mut rx) = start(&argv("cat"));
    process.send("a".into());
    process.send("b".into());
    assert_eq!(next(&mut rx), line("a"));
    assert_eq!(next(&mut rx), line("b"));
}

#[test]
fn lines_survive_split_reads() {
    let (_process, mut rx) = start(&argv(r#"printf '{"x":'; sleep 0.2; printf '1}\n'"#));
    assert_eq!(next(&mut rx), line(r#"{"x":1}"#));
    assert!(matches!(next(&mut rx), ProcessEvent::Exited { .. }));
}

#[test]
fn overlong_line_dropped() {
    let (_process, mut rx) = start(&argv(
        "head -c 9437184 /dev/zero | tr '\\0' a; echo; echo ok",
    ));
    assert_eq!(next(&mut rx), line(OVERLONG_MARKER));
    assert_eq!(next(&mut rx), line("ok"));
    assert!(matches!(
        next(&mut rx),
        ProcessEvent::Exited { code: Some(0), .. }
    ));
}

/// 2026-11-24: stderr lines come as they are written (agy's refused mode), before the
/// end, and still in the tail.
#[test]
fn stderr_lines_come_one_by_one() {
    let (_process, mut rx) = start(&argv("echo warn one >&2; echo warn two >&2; exit 0"));
    let mut lines = Vec::new();
    let tail = loop {
        match next_raw(&mut rx) {
            ProcessEvent::ErrLine(l) => lines.push(l),
            ProcessEvent::Exited { stderr_tail, .. } => break stderr_tail,
            _ => {}
        }
    };
    assert_eq!(lines, ["warn one", "warn two"]);
    assert!(tail.contains("warn two"), "{tail:?}");
}

#[test]
fn exit_code_and_stderr_reported() {
    let (_process, mut rx) = start(&argv("echo out; echo nope >&2; exit 3"));
    assert_eq!(next(&mut rx), line("out"));
    match next(&mut rx) {
        ProcessEvent::Exited { code, stderr_tail } => {
            assert_eq!(code, Some(3));
            assert!(stderr_tail.contains("nope"), "{stderr_tail:?}");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn ended_comes_once_before_exited_and_nothing_follows() {
    let (_process, mut rx) = start(&argv("echo out; exit 4"));
    let mut events = Vec::new();
    loop {
        let event = next_raw(&mut rx);
        let exited = matches!(event, ProcessEvent::Exited { .. });
        events.push(event);
        if exited {
            break;
        }
    }
    let ended: Vec<usize> = (0..events.len())
        .filter(|i| matches!(events[*i], ProcessEvent::Ended { .. }))
        .collect();
    assert_eq!(ended.len(), 1, "{events:?}");
    assert_eq!(events[ended[0]], ProcessEvent::Ended { code: Some(4) });
    assert!(matches!(
        events.last(),
        Some(ProcessEvent::Exited { code: Some(4), .. })
    ));
    assert!(events.contains(&line("out")));
    std::thread::sleep(Duration::from_millis(100));
    assert!(matches!(
        rx.try_recv(),
        Err(TryRecvError::Empty | TryRecvError::Closed)
    ));
}

#[test]
fn a_straggler_delays_exited_but_not_ended() {
    // The shell exits at once; the backgrounded sleep keeps stdout open for ~1 s.
    let (_process, mut rx) = start(&argv("sleep 1 & exit 0"));
    let began = Instant::now();
    assert_eq!(next_raw(&mut rx), ProcessEvent::Ended { code: Some(0) });
    assert!(began.elapsed() < Duration::from_millis(800));
    assert!(matches!(next_raw(&mut rx), ProcessEvent::Exited { .. }));
}

#[test]
fn missing_program_is_spawn_failed() {
    let (_process, mut rx) = start(&["/nonexistent/agent".to_string()]);
    assert!(matches!(next(&mut rx), ProcessEvent::SpawnFailed(_)));
}

/// Reads `data` after failing once with EINTR.
struct InterruptedOnce<'a> {
    data: &'a [u8],
    interrupted: bool,
}

impl Read for InterruptedOnce<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if !self.interrupted {
            self.interrupted = true;
            return Err(std::io::ErrorKind::Interrupted.into());
        }
        self.data.read(buf)
    }
}

#[test]
fn eintr_does_not_end_reading() {
    let (tx, mut rx) = unbounded();
    read_lines(
        InterruptedOnce {
            data: b"a\nb\n",
            interrupted: false,
        },
        &tx,
    );
    assert_eq!(next(&mut rx), line("a"));
    assert_eq!(next(&mut rx), line("b"));
    let tail = read_tail(
        InterruptedOnce {
            data: b"oops",
            interrupted: false,
        },
        &tx,
    );
    assert_eq!(tail, "oops");
}

fn group_gone(pgid: i32, within: Duration) -> bool {
    let deadline = Instant::now() + within;
    loop {
        // SAFETY: signal 0 only probes whether the group exists.
        if unsafe { kill(-pgid, 0) } == -1
            && std::io::Error::last_os_error().raw_os_error() == Some(3)
        {
            return true; // ESRCH
        }
        if Instant::now() > deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

fn sent_to(pgid: i32) -> usize {
    SENT.lock()
        .unwrap()
        .iter()
        .filter(|(p, _)| *p == pgid)
        .count()
}

#[test]
fn kill_after_exit_signals_nothing() {
    let (process, mut rx) = start(&argv("exit 0"));
    assert!(matches!(next(&mut rx), ProcessEvent::Exited { .. }));
    let pgid = process.pid().unwrap();
    process.kill();
    drop(process);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(sent_to(pgid), 0, "signalled a reaped group");
}

#[test]
fn kill_escalates_when_term_is_ignored() {
    let (process, mut rx) = start(&argv("trap '' TERM; sleep 100"));
    let deadline = Instant::now() + Duration::from_secs(5);
    while process.pid().is_none() {
        assert!(Instant::now() < deadline, "never spawned");
        std::thread::sleep(Duration::from_millis(5));
    }
    std::thread::sleep(Duration::from_millis(300)); // let the trap be set
    let pgid = process.pid().unwrap();
    process.kill();
    assert!(matches!(next(&mut rx), ProcessEvent::Exited { .. }));
    assert!(group_gone(pgid, Duration::from_secs(3)));
}

#[test]
fn kill_right_after_spawn_escalates() {
    let (process, mut rx) = start(&argv("trap '' TERM; sleep 100"));
    process.kill(); // races the child's start
    assert!(matches!(next(&mut rx), ProcessEvent::Exited { .. }));
    if let Some(pgid) = process.pid() {
        assert!(group_gone(pgid, Duration::from_secs(3)));
    }
}

#[test]
fn end_all_ends_a_term_ignoring_agent() {
    let spawned = |p: &AgentProcess| {
        let deadline = Instant::now() + Duration::from_secs(5);
        while p.pid().is_none() {
            assert!(Instant::now() < deadline, "never spawned");
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    let (a, mut rx_a) = start(&argv("trap '' TERM; sleep 100"));
    let (b, mut rx_b) = start(&argv("trap '' TERM; sleep 100"));
    spawned(&a);
    spawned(&b);
    std::thread::sleep(Duration::from_millis(300)); // let the traps be set
    let (pa, pb) = (a.pid().unwrap(), b.pid().unwrap());
    let (a, b) = (Arc::new(a), Arc::new(b));
    let began = Instant::now();
    end_all(&[a.clone(), b.clone()], Duration::from_secs(2));
    assert!(
        began.elapsed() < Duration::from_secs(3),
        "{:?}",
        began.elapsed()
    );
    // `end_all` waited for the reaps; the groups' last members (SIGKILLed with them) are
    // gone a moment later.
    for pgid in [pa, pb] {
        assert!(
            group_gone(pgid, Duration::from_millis(500)),
            "group {pgid} still alive"
        );
    }
    assert!(matches!(next(&mut rx_a), ProcessEvent::Exited { .. }));
    assert!(matches!(next(&mut rx_b), ProcessEvent::Exited { .. }));
}

#[test]
fn quitting_ends_a_closed_tabs_agent_still_dying() {
    let (process, mut rx) = start(&argv("trap '' TERM; sleep 100"));
    let deadline = Instant::now() + Duration::from_secs(5);
    while process.pid().is_none() {
        assert!(Instant::now() < deadline, "never spawned");
        std::thread::sleep(Duration::from_millis(5));
    }
    std::thread::sleep(Duration::from_millis(300)); // let the trap be set
    let pgid = process.pid().unwrap();
    // The tab closed: its handle is gone; the killer thread would SIGKILL after 2 s.
    drop(process);
    let ids: Vec<Ids> = STARTED
        .lock()
        .unwrap()
        .iter()
        .filter(|i| i.pid.load(Ordering::SeqCst) == pgid)
        .cloned()
        .collect();
    assert_eq!(ids.len(), 1, "still listed as started");
    let began = Instant::now();
    end_ids(&ids, Duration::from_millis(200));
    assert!(
        began.elapsed() < Duration::from_millis(1500),
        "{:?}",
        began.elapsed()
    );
    assert!(
        group_gone(pgid, Duration::from_millis(500)),
        "ended at quit"
    );
    assert!(matches!(next(&mut rx), ProcessEvent::Exited { .. }));
}

#[test]
fn kill_ends_process_group() {
    let (process, mut rx) = start(&argv("sleep 100 & sleep 100"));
    let deadline = Instant::now() + Duration::from_secs(5);
    while process.pid().is_none() {
        assert!(Instant::now() < deadline, "never spawned");
        std::thread::sleep(Duration::from_millis(5));
    }
    std::thread::sleep(Duration::from_millis(300)); // let sh fork its sleeps
    let pgid = process.pid().unwrap();
    process.kill();
    assert!(matches!(next(&mut rx), ProcessEvent::Exited { .. }));
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        // SAFETY: signal 0 only probes whether the group exists.
        let gone = unsafe { kill(-pgid, 0) } == -1
            && std::io::Error::last_os_error().raw_os_error() == Some(3); // ESRCH
        if gone {
            break;
        }
        assert!(Instant::now() < deadline, "process group still alive");
        std::thread::sleep(Duration::from_millis(25));
    }
}
