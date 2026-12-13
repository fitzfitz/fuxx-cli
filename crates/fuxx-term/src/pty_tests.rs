use super::*;

#[test]
fn shell_env_removes_then_sets() {
    let mut cmd = CommandBuilder::new("sh");
    cmd.env_clear();
    cmd.env("GONE", "inherited");
    cmd.env("KEPT", "inherited");
    cmd.env("SET", "inherited");
    apply_env(
        &mut cmd,
        &ShellEnv {
            base: None,
            set: vec![("SET".into(), "ours".into())],
            remove: vec!["GONE", "SET"],
        },
    );
    assert_eq!(cmd.get_env("GONE"), None);
    assert_eq!(
        cmd.get_env("KEPT").and_then(|v| v.to_str()),
        Some("inherited")
    );
    assert_eq!(cmd.get_env("SET").and_then(|v| v.to_str()), Some("ours"));
    // The real command applies it too.
    let cmd = command(
        None,
        None,
        &ShellEnv {
            base: None,
            set: Vec::new(),
            remove: vec!["FUXX_SESSION"],
        },
    );
    assert_eq!(cmd.get_env("FUXX_SESSION"), None);
    assert_eq!(
        cmd.get_env("TERM").and_then(|v| v.to_str()),
        Some("xterm-256color")
    );
}

#[test]
fn a_base_environment_replaces_fuxx_s_own() {
    let base = [
        ("PATH", "/login/bin:/usr/bin"),
        ("SSH_AUTH_SOCK", "/agent"),
        ("TERM", "dumb"),
        ("FUXX_SESSION", "s9"),
    ];
    let env = ShellEnv {
        base: Some(base.map(|(k, v)| (k.to_string(), v.to_string())).to_vec()),
        set: vec![("FUXX_SOCKET".into(), "/ours.sock".into())],
        remove: vec!["FUXX_SESSION"],
    };
    let cmd = command(Some(&["ssh".to_string()]), None, &env);
    let var = |k: &str| cmd.get_env(k).and_then(|v| v.to_str()).map(String::from);
    assert_eq!(var("PATH").as_deref(), Some("/login/bin:/usr/bin"));
    assert_eq!(var("SSH_AUTH_SOCK").as_deref(), Some("/agent"));
    // fuxx's own variables on top.
    assert_eq!(var("TERM").as_deref(), Some("xterm-256color"));
    assert_eq!(var("COLORTERM").as_deref(), Some("truecolor"));
    assert_eq!(var("FUXX_SOCKET").as_deref(), Some("/ours.sock"));
    assert_eq!(var("FUXX_SESSION"), None);
    // Nothing of fuxx's own environment that the base doesn't have.
    assert!(std::env::var_os("HOME").is_some());
    assert_eq!(var("HOME"), None);
}

/// splitmix64, so the inbox test's piece sizes and pauses are the same every run.
fn splitmix(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

#[test]
fn the_inbox_keeps_order_and_blocks_when_full() {
    // One thread pushes 3 MiB in random-sized pieces while another takes with random pauses.
    let mut state = 7;
    let input: Vec<u8> = (0..3 << 20).map(|_| splitmix(&mut state) as u8).collect();
    let inbox = Arc::new(Inbox::new());
    let pusher = {
        let inbox = inbox.clone();
        let input = input.clone();
        std::thread::spawn(move || {
            let mut state = 11;
            let mut at = 0;
            while at < input.len() {
                let n = (1 + splitmix(&mut state) % 20_000) as usize;
                let end = (at + n).min(input.len());
                assert!(inbox.push(&input[at..end]));
                at = end;
            }
            inbox.close();
        })
    };
    let mut state = 13;
    let mut got = Vec::new();
    let mut batch = Vec::new();
    while inbox.take(&mut batch) {
        assert!(
            !batch.is_empty() && batch.len() <= BATCH_MAX,
            "{}",
            batch.len()
        );
        got.extend_from_slice(&batch);
        if splitmix(&mut state).is_multiple_of(8) {
            std::thread::sleep(Duration::from_millis(splitmix(&mut state) % 3));
        }
    }
    pusher.join().unwrap();
    assert!(
        got == input,
        "the bytes taken are not the bytes pushed, in order"
    );

    // With no taker, a push past INBOX_CAP waits, and returns once 64 KiB is taken.
    let inbox = Arc::new(Inbox::new());
    for _ in 0..INBOX_CAP / 8192 {
        assert!(inbox.push(&[b'x'; 8192]));
    }
    let (done_tx, done_rx) = std::sync::mpsc::channel();
    let pusher = {
        let inbox = inbox.clone();
        std::thread::spawn(move || {
            let pushed = inbox.push(b"more");
            let _ = done_tx.send(pushed);
        })
    };
    assert!(
        done_rx.recv_timeout(Duration::from_millis(200)).is_err(),
        "a push past INBOX_CAP didn't wait"
    );
    assert!(inbox.take(&mut batch));
    assert_eq!(batch.len(), BATCH_MAX);
    assert_eq!(done_rx.recv_timeout(Duration::from_secs(2)), Ok(true));
    pusher.join().unwrap();
}

#[test]
fn eof_comes_after_the_last_batch() {
    let inbox = Inbox::new();
    assert!(inbox.push(b"last words"));
    inbox.close();
    let mut batch = Vec::new();
    assert!(inbox.take(&mut batch));
    assert_eq!(batch, b"last words");
    assert!(!inbox.take(&mut batch));
    assert!(batch.is_empty());
}

#[test]
fn a_push_fails_once_the_parser_is_gone() {
    let inbox = Arc::new(Inbox::new());
    for _ in 0..INBOX_CAP / 8192 {
        assert!(inbox.push(&[b'x'; 8192]));
    }
    // A reader waiting for room hears that no one will ever take.
    let waiting = {
        let inbox = inbox.clone();
        std::thread::spawn(move || inbox.push(b"more"))
    };
    std::thread::sleep(Duration::from_millis(50));
    inbox.parser_gone();
    assert!(!waiting.join().unwrap());
    assert!(!inbox.push(b"x"));
}

/// The plan's idle bound is a total: the inbox and the parser's batch buffer (which starts
/// empty, as `spawn_reader`'s does) together keep at most `IDLE_KEEP` once drained.
#[test]
fn a_drained_inbox_keeps_at_most_idle_keep() {
    let inbox = Inbox::new();
    let mut batch = Vec::new();
    let total = |inbox: &Inbox, batch: &Vec<u8>| inbox.capacity() + batch.capacity();
    // A flood, drained.
    for _ in 0..INBOX_CAP / 8192 {
        assert!(inbox.push(&[b'x'; 8192]));
    }
    let mut taken = 0;
    while taken < INBOX_CAP {
        assert!(inbox.take(&mut batch));
        taken += batch.len();
    }
    assert!(
        total(&inbox, &batch) <= IDLE_KEEP,
        "{}",
        total(&inbox, &batch)
    );
    // Then ordinary small output: still within the bound after each take.
    for n in [1, 100, 5000, 40_000, 7] {
        assert!(inbox.push(&vec![b'y'; n]));
        assert!(inbox.take(&mut batch));
        assert_eq!(batch.len(), n);
        assert!(
            total(&inbox, &batch) <= IDLE_KEEP,
            "{}",
            total(&inbox, &batch)
        );
    }
    // And a flood of an uneven size, drained.
    for _ in 0..INBOX_CAP / 8192 - 1 {
        assert!(inbox.push(&[b'z'; 8192]));
    }
    assert!(inbox.push(&[b'z'; 5000]));
    loop {
        assert!(inbox.take(&mut batch));
        if lock(&inbox.queue).queued() == 0 {
            break;
        }
    }
    assert!(
        total(&inbox, &batch) <= IDLE_KEEP,
        "{}",
        total(&inbox, &batch)
    );
}

/// Sets its flag when dropped: the thread that owns it has finished.
struct DropFlag(Arc<std::sync::atomic::AtomicBool>);

impl Drop for DropFlag {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// A PTY reader that says when the reader thread lets go of it.
struct FlaggedReader {
    inner: Box<dyn Read + Send>,
    _done: DropFlag,
}

impl Read for FlaggedReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.inner.read(buf)
    }
}

#[test]
fn both_threads_end_when_the_pty_goes_mid_flood() {
    use std::sync::atomic::AtomicBool;
    let (pty, reader, _writer) = Pty::spawn(
        {
            let mut cmd = CommandBuilder::new("/bin/sh");
            cmd.args(["-c", "yes fuxx-flood"]);
            cmd
        },
        TermDims { cols: 80, rows: 24 },
    )
    .unwrap();
    let reader_done = Arc::new(AtomicBool::new(false));
    let parser_done = Arc::new(AtomicBool::new(false));
    let eof = Arc::new(AtomicBool::new(false));
    let seen = Arc::new(AtomicUsize::new(0));
    let flag = DropFlag(parser_done.clone());
    let counted = seen.clone();
    let ended = eof.clone();
    spawn_reader(
        Box::new(FlaggedReader {
            inner: reader,
            _done: DropFlag(reader_done.clone()),
        }),
        move |bytes| {
            let _keep = &flag;
            counted.fetch_add(bytes.len(), Ordering::SeqCst);
        },
        move || ended.store(true, Ordering::SeqCst),
    )
    .unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while seen.load(Ordering::SeqCst) < 1 << 20 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(seen.load(Ordering::SeqCst) >= 1 << 20, "no flood");
    drop(pty); // the pane closed: the child is killed
    let deadline = Instant::now() + Duration::from_secs(1);
    while !(reader_done.load(Ordering::SeqCst) && parser_done.load(Ordering::SeqCst))
        && Instant::now() < deadline
    {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        reader_done.load(Ordering::SeqCst),
        "the reader thread is still running"
    );
    assert!(
        parser_done.load(Ordering::SeqCst),
        "the parser thread is still running"
    );
    assert!(eof.load(Ordering::SeqCst), "on_eof never ran");
}

#[test]
fn pty_size_carries_pixels() {
    let s = pty_size(
        TermDims { cols: 80, rows: 24 },
        CellPx {
            width: 8,
            height: 17,
        },
    );
    assert_eq!(
        (s.cols, s.rows, s.pixel_width, s.pixel_height),
        (80, 24, 640, 408)
    );
}
