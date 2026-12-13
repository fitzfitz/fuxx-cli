use super::*;
use crate::pty::BATCH_MAX;

/// A report counts as a change only when it names another folder (or host): the same
/// folder at every prompt changes nothing (2026-11-11).
#[test]
fn a_folder_report_changes_the_count_only_when_the_folder_changes() {
    let cell = CwdCell::default();
    let at = |path: &str| CwdReport {
        host: "mac".into(),
        path: path.into(),
    };
    assert_eq!((cell.get(), cell.changes()), (None, 0));
    cell.store(at("/w/api"));
    assert_eq!(cell.changes(), 1);
    cell.store(at("/w/api"));
    cell.store(at("/w/api"));
    assert_eq!(cell.changes(), 1, "the same folder again");
    cell.store(at("/w/api/src"));
    assert_eq!((cell.get(), cell.changes()), (Some(at("/w/api/src")), 2));
}
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::SelectionType;
use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use std::time::Duration;

/// Poll the channel until `pred` matches or 5 s pass. These tests never acknowledge an
/// `Output` (`output_seen`), so the gate sends one plain `Output` and the rest of the
/// output arrives quietly: while the channel is quiet, `pred` is asked again (with a
/// `Wakeup`), so a predicate that reads the screen still sees it change.
fn wait_for(
    rx: &mut UnboundedReceiver<TermEvent>,
    mut pred: impl FnMut(&TermEvent) -> bool,
) -> bool {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        match rx.try_recv() {
            Ok(ev) if pred(&ev) => return true,
            Ok(_) => {}
            Err(_) => {
                if pred(&TermEvent::Term(Event::Wakeup)) {
                    return true;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }
    false
}

/// The flood of Review Focus 1: 300000 lines (about 2 MB), a notification, then `END`.
const FLOOD: &str = "seq 1 300000; printf '\\033]9;done\\007'; echo END";

/// Run `FLOOD` without ever acknowledging an `Output`; every event until `Exited` (30 s).
fn flood_events() -> (TerminalCore, Vec<TermEvent>) {
    let (tx, mut rx) = unbounded();
    let core = TerminalCore::spawn(
        sh(FLOOD),
        TermDims { cols: 40, rows: 10 },
        tx,
        TermColors::default(),
    )
    .unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut events = Vec::new();
    while Instant::now() < deadline {
        match rx.try_recv() {
            Ok(e) => {
                let exited = matches!(e, TermEvent::Exited { .. });
                events.push(e);
                if exited {
                    break;
                }
            }
            Err(_) => std::thread::sleep(Duration::from_millis(5)),
        }
    }
    // Nothing after `Exited`.
    std::thread::sleep(Duration::from_millis(100));
    while let Ok(e) = rx.try_recv() {
        events.push(e);
    }
    (core, events)
}

#[test]
fn every_byte_of_a_flood_reaches_the_screen() {
    let (core, events) = flood_events();
    assert_eq!(core.tail_text(3), "299999\n300000\nEND");
    // One plain `Output` for the whole unacknowledged flood (one per ~1 KiB read before
    // M11n), the notification's own, then `Exited`, last.
    let shape: Vec<String> = events.iter().map(|e| format!("{e:?}")).collect();
    assert_eq!(events.len(), 3, "{shape:?}");
    assert!(
        matches!(events[0], TermEvent::Output { notifications: 0 }),
        "{shape:?}"
    );
    assert!(
        matches!(events[1], TermEvent::Output { notifications: 1 }),
        "{shape:?}"
    );
    assert!(matches!(events[2], TermEvent::Exited { .. }), "{shape:?}");
}

#[test]
fn an_agent_still_settles_after_a_batched_flood() {
    use crate::status::{IDLE_AFTER, StatusTracker};
    let (_core, events) = flood_events();
    let outputs: Vec<usize> = events
        .iter()
        .filter_map(|e| match e {
            TermEvent::Output { notifications } => Some(*notifications),
            _ => None,
        })
        .collect();
    assert!(!outputs.is_empty());
    let t0 = Instant::now();
    let at = |i: usize| t0 + Duration::from_millis(500 + 10 * i as u64);
    let prompt = || "% ".to_string();

    // The plain batches: Working, then Done once quiet for IDLE_AFTER.
    let mut plain = StatusTracker::new();
    plain.on_input(t0); // typed first, outside the echo window
    let mut last = t0;
    for (i, _) in outputs.iter().enumerate().filter(|(_, n)| **n == 0) {
        last = at(i);
        plain.on_output(last, 0);
    }
    assert_eq!(plain.status(), Status::Working);
    assert_eq!(
        plain.tick(last + IDLE_AFTER - Duration::from_millis(1), prompt),
        None
    );
    assert_eq!(plain.tick(last + IDLE_AFTER, prompt), Some(Status::Done));

    // Every gate event, the notification's included: settles on the next tick, as today.
    let mut noted = StatusTracker::new();
    noted.on_input(t0);
    for (i, n) in outputs.iter().enumerate() {
        last = at(i);
        noted.on_output(last, *n);
    }
    assert_eq!(noted.status(), Status::Working);
    assert_eq!(
        noted.tick(last + Duration::from_millis(1), prompt),
        Some(Status::Done)
    );
}

#[test]
fn a_notification_batch_always_sends_its_own_output() {
    let gate = OutputGate::default();
    assert!(matches!(
        gate.after_batch(0),
        Some(TermEvent::Output { notifications: 0 })
    ));
    assert!(gate.after_batch(0).is_none());
    assert!(matches!(
        gate.after_batch(2),
        Some(TermEvent::Output { notifications: 2 })
    ));
    // Over a seeded run of batches, never acknowledged: every notification is delivered.
    let gate = OutputGate::default();
    let mut state = 5;
    let (mut fed, mut delivered) = (0, 0);
    for _ in 0..10_000 {
        let n = match crate::detector::fixtures::splitmix(&mut state) % 10 {
            0 => 1,
            1 => 3,
            _ => 0,
        };
        fed += n;
        if let Some(TermEvent::Output { notifications }) = gate.after_batch(n) {
            assert!(n == 0 || notifications == n);
            delivered += notifications;
        }
    }
    assert!(fed > 0);
    assert_eq!(delivered, fed);
}

#[test]
fn the_batch_after_an_acknowledged_output_always_sends() {
    let gate = OutputGate::default();
    assert!(gate.after_batch(0).is_some());
    gate.seen();
    assert!(gate.after_batch(0).is_some());
    assert!(gate.after_batch(0).is_none());
}

#[test]
fn output_seen_lets_the_next_batch_send() {
    let (tx, mut rx) = unbounded();
    let core = TerminalCore::spawn(
        sh("printf one; sleep 0.3; printf two; sleep 0.3; printf three; sleep 5"),
        TermDims { cols: 40, rows: 5 },
        tx,
        TermColors::default(),
    )
    .unwrap();
    // As the view does: acknowledge each `Output` as it is handled.
    let mut outputs = 0;
    let deadline = Instant::now() + Duration::from_secs(5);
    while outputs < 3 && Instant::now() < deadline {
        match rx.try_recv() {
            Ok(TermEvent::Output { .. }) => {
                core.output_seen();
                outputs += 1;
            }
            Ok(_) => {}
            Err(_) => std::thread::sleep(Duration::from_millis(5)),
        }
    }
    assert_eq!(outputs, 3);
    assert!(screen_text(&core).contains("onetwothree"));
}

#[test]
fn command_marks_pass_the_output_gate() {
    let (tx, mut rx) = unbounded();
    let _core = TerminalCore::spawn(
            sh("printf text; sleep 0.3; printf '\\033]133;C;cmdline_url=sleep%%205\\007\\033]133;D;0\\007'; sleep 5"),
            TermDims { cols: 40, rows: 5 },
            tx,
            TermColors::default(),
        )
        .unwrap();
    // No `output_seen`: the gate sends one plain `Output` for all of this.
    let (mut outputs, mut started, mut ended) = (0, false, false);
    assert!(wait_for(&mut rx, |e| {
        match e {
            TermEvent::Output { .. } => outputs += 1,
            TermEvent::Command(CommandMark::Started { short }) => {
                started = short.as_deref() == Some("sleep"); // `sleep` takes no subcommand
            }
            TermEvent::Command(CommandMark::Ended { exit: Some(0) }) => ended = true,
            _ => {}
        }
        started && ended
    }));
    assert!(
        outputs <= 1,
        "more than one Output for one burst: {outputs}"
    );
}

#[test]
fn a_batch_sends_its_command_marks_before_its_output() {
    let (tx, mut rx) = unbounded();
    // ONE write: a start mark, text and an end mark reach the reader as one batch.
    let _core = TerminalCore::spawn(
        sh("printf '\\033]133;C;cmdline_url=sleep%%205\\007text\\033]133;D;0\\007'; sleep 5"),
        TermDims { cols: 40, rows: 5 },
        tx,
        TermColors::default(),
    )
    .unwrap();
    // 'o' output, 's' started, 'e' ended, in arrival order.
    let mut kinds = String::new();
    assert!(wait_for(&mut rx, |e| {
        match e {
            TermEvent::Output { .. } => kinds.push('o'),
            TermEvent::Command(CommandMark::Started { .. }) => kinds.push('s'),
            TermEvent::Command(CommandMark::Ended { .. }) => kinds.push('e'),
            _ => {}
        }
        kinds.contains('o') && kinds.contains('s') && kinds.contains('e')
    }));
    let first_output = kinds.find('o').unwrap();
    assert!(
        kinds.find('s').unwrap() < first_output && kinds.find('e').unwrap() < first_output,
        "a command mark came after the output: {kinds}"
    );
}

#[test]
fn marks_survive_batch_boundaries() {
    // Three prompts and commands (zsh integration's OSC 133 A/B/C/D), the second with
    // enough output for several full batches.
    let mut stream = Vec::new();
    let mut marks = Vec::new();
    let mut mark = |stream: &mut Vec<u8>, m: &str| {
        marks.push(stream.len());
        stream.extend_from_slice(format!("\x1b]133;{m}\x07").as_bytes());
    };
    for (i, cmd) in ["ls", "seq -w 1 1500", "true"].iter().enumerate() {
        mark(&mut stream, "A");
        stream.extend_from_slice(b"% ");
        mark(&mut stream, "B");
        stream.extend_from_slice(format!("{cmd}\r\n").as_bytes());
        mark(
            &mut stream,
            &format!("C;cmdline_url={}", cmd.replace(' ', "%20")),
        );
        // Wide lines, so the output fills batches without scrolling the first block out
        // of the history.
        let lines = if i == 1 { 1500 } else { 2 };
        for n in 1..=lines {
            stream.extend_from_slice(format!("{n:0>150}\r\n").as_bytes());
        }
        mark(&mut stream, "D;0");
    }
    mark(&mut stream, "A");
    stream.extend_from_slice(b"% ");
    mark(&mut stream, "B");
    assert!(stream.len() > 3 * BATCH_MAX);
    // Cut inside every mark (3 bytes in), and nowhere more than BATCH_MAX apart.
    let mut cuts: Vec<usize> = marks.iter().map(|m| m + 3).collect();
    cuts.push(stream.len());
    let mut pieces = Vec::new();
    let mut from = 0;
    for cut in cuts {
        while cut - from > BATCH_MAX {
            pieces.push(&stream[from..from + BATCH_MAX]);
            from += BATCH_MAX;
        }
        pieces.push(&stream[from..cut]);
        from = cut;
    }
    assert!(pieces.iter().any(|p| p.len() == BATCH_MAX));
    assert!(pieces.iter().all(|p| p.len() <= BATCH_MAX));

    let dims = TermDims {
        cols: 160,
        rows: 10,
    };
    let (tx, _rx) = unbounded();
    let batched = TerminalCore::spawn(sh("sleep 5"), dims, tx, TermColors::default()).unwrap();
    let (tx, _rx) = unbounded();
    let mut feed = LocalFeed::new(
        batched.shared.clone(),
        Arc::new(CwdCell::default()),
        Arc::new(OutputGate::default()),
        tx,
    );
    for piece in &pieces {
        feed.batch(piece);
    }
    let (tx, _rx) = unbounded();
    let whole = TerminalCore::spawn(sh("sleep 5"), dims, tx, TermColors::default()).unwrap();
    whole.show_local(std::str::from_utf8(&stream).unwrap());

    // The taggers' ids are seeded per terminal: compare everything else.
    let read = |core: &TerminalCore| {
        core.blocks()
            .into_iter()
            .map(|b| {
                let out = core.block_output(&b.id);
                (b.outcome, b.prompt_top, b.cmd_row, b.output, b.cmd, out)
            })
            .collect::<Vec<_>>()
    };
    let (got, want) = (read(&batched), read(&whole));
    assert_eq!(want.len(), 3, "{want:?}");
    assert_eq!(got, want);
    assert_eq!(batched.prompt_ready(), whole.prompt_ready());
}

#[test]
fn dropping_a_terminal_mid_flood_ends_its_threads() {
    let (tx, mut rx) = unbounded();
    let core = TerminalCore::spawn(
        sh("yes fuxx-flood"),
        TermDims { cols: 40, rows: 5 },
        tx,
        TermColors::default(),
    )
    .unwrap();
    assert!(wait_for(&mut rx, |e| matches!(e, TermEvent::Output { .. })));
    std::thread::sleep(Duration::from_millis(100)); // mid-flood
    drop(core); // the pane closed
    // The parser thread sends `Exited` after the last batch, then lets go of the last
    // sender (the Term's listener with it): the channel closes.
    let deadline = Instant::now() + Duration::from_secs(1);
    let mut exited = false;
    let closed = loop {
        match rx.try_recv() {
            Ok(TermEvent::Exited { .. }) => exited = true,
            Ok(_) => {}
            Err(futures::channel::mpsc::TryRecvError::Closed) => break true,
            Err(_) if Instant::now() >= deadline => break false,
            Err(_) => std::thread::sleep(Duration::from_millis(5)),
        }
    };
    assert!(exited, "no Exited");
    assert!(
        closed,
        "the parser thread still holds the terminal after 1 s"
    );
}

fn sh(script: &str) -> CommandBuilder {
    let mut cmd = CommandBuilder::new("/bin/sh");
    cmd.args(["-c", script]);
    cmd
}

fn screen_text(core: &TerminalCore) -> String {
    core.snapshot()
        .lines
        .iter()
        .map(|l| l.iter().map(|c| c.ch).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn scrolling_moves_the_view_and_input_snaps_back() {
    let (tx, mut rx) = unbounded();
    let core = TerminalCore::spawn(
        sh("for i in $(seq 1 40); do echo line$i; done; sleep 2"),
        TermDims { cols: 20, rows: 5 },
        tx,
        TermColors::default(),
    )
    .unwrap();
    assert!(wait_for(&mut rx, |_| screen_text(&core).contains("line40")));
    core.scroll(Scroll::Delta(5));
    assert_eq!(core.display_offset(), 5);
    core.write(b"x"); // a query reply must not move the view
    assert_eq!(core.display_offset(), 5);
    core.input(b"x"); // typing does
    assert_eq!(core.display_offset(), 0);
}

#[test]
fn child_output_reaches_the_screen_and_exit_is_reported() {
    let (tx, mut rx) = unbounded();
    let core = TerminalCore::spawn(
        sh("printf 'hello fuxx'"),
        TermDims { cols: 40, rows: 5 },
        tx,
        TermColors::default(),
    )
    .unwrap();
    assert!(wait_for(&mut rx, |e| matches!(e, TermEvent::Exited { .. })));
    assert!(screen_text(&core).contains("hello fuxx"));
}

/// The code of the first `Exited`, if one comes within 5 s.
fn exit_code(rx: &mut UnboundedReceiver<TermEvent>) -> Option<Option<u32>> {
    let mut code = None;
    wait_for(rx, |e| match e {
        TermEvent::Exited { code: c } => {
            code = Some(*c);
            true
        }
        _ => false,
    });
    code
}

fn argv(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| w.to_string()).collect()
}

#[test]
fn pty_runs_argv_without_a_shell() {
    let env = pty::ShellEnv {
        base: None,
        set: Vec::new(),
        remove: Vec::new(),
    };
    let cmd = pty::command(Some(&argv(&["/bin/sh", "-c", "exit 255"])), None, &env);
    assert_eq!(
        cmd.get_env("TERM").and_then(|v| v.to_str()),
        Some("xterm-256color")
    );
    let (tx, mut rx) = unbounded();
    let _core = TerminalCore::spawn(
        cmd,
        TermDims { cols: 40, rows: 5 },
        tx,
        TermColors::default(),
    )
    .unwrap();
    assert_eq!(exit_code(&mut rx), Some(Some(255)));
    // One argument as given: a shell would have run `a` and `b`.
    let (tx, mut rx) = unbounded();
    let core = TerminalCore::spawn(
        pty::command(Some(&argv(&["/bin/echo", "a;b"])), None, &env),
        TermDims { cols: 40, rows: 5 },
        tx,
        TermColors::default(),
    )
    .unwrap();
    assert_eq!(exit_code(&mut rx), Some(Some(0)));
    assert!(screen_text(&core).contains("a;b"), "{}", screen_text(&core));
    // Killed by a signal: portable-pty reports 1.
    let (tx, mut rx) = unbounded();
    let _core = TerminalCore::spawn(
        pty::command(Some(&argv(&["/bin/sh", "-c", "kill -9 $$"])), None, &env),
        TermDims { cols: 40, rows: 5 },
        tx,
        TermColors::default(),
    )
    .unwrap();
    assert_eq!(exit_code(&mut rx), Some(Some(1)));
}

#[test]
fn first_output_is_when_the_program_first_printed() {
    let (tx, mut rx) = unbounded();
    let core = TerminalCore::spawn(
        sh("sleep 1; echo hi; sleep 5"),
        TermDims { cols: 40, rows: 5 },
        tx,
        TermColors::default(),
    )
    .unwrap();
    // Text fuxx writes into the screen itself is not the program's.
    core.show_local("Connecting\r\n");
    assert_eq!(core.first_output(), None);
    assert!(wait_for(&mut rx, |_| screen_text(&core).contains("hi")));
    let first = core.first_output().expect("printed");
    assert!(first.elapsed() < Duration::from_secs(5));
}

#[test]
fn clears_are_counted_across_chunks() {
    let mut c = ClearCounter::default();
    c.feed(b"a\x1b[2Jb");
    assert_eq!(c.count, 1);
    // Split over reads, and the other two kinds.
    c.feed(b"x\x1b[");
    c.feed(b"3");
    c.feed(b"J\x1bc");
    assert_eq!(c.count, 3);
    // Not a clear: erase below, erase line, a cursor move, a stray ESC before a clear.
    c.feed(b"\x1b[J\x1b[K\x1b[2;3H\x1b[2K");
    assert_eq!(c.count, 3);
    c.feed(b"\x1b\x1b[2J");
    assert_eq!(c.count, 4);
}

#[test]
fn a_local_program_clearing_the_screen_is_counted() {
    let (tx, mut rx) = unbounded();
    let core = TerminalCore::spawn(
        sh("printf 'one\\n'; printf '\\033[2J\\033[Hdone'; sleep 5"),
        TermDims { cols: 40, rows: 5 },
        tx,
        TermColors::default(),
    )
    .unwrap();
    assert!(wait_for(&mut rx, |_| screen_text(&core).contains("done")));
    assert_eq!(core.snapshot().clears, 1);
}

#[test]
fn show_local_writes_to_the_screen_only() {
    // The child prints the first line it reads: had the text reached it, that would be it.
    let (tx, mut rx) = unbounded();
    let core = TerminalCore::spawn(
        sh("stty -echo; echo ready; IFS= read -r l; printf 'got[%s]' \"$l\"; sleep 5"),
        TermDims { cols: 40, rows: 5 },
        tx,
        TermColors::default(),
    )
    .unwrap();
    assert!(wait_for(&mut rx, |_| screen_text(&core).contains("ready")));
    core.show_local("\r\nDisconnected from devbox\r\n");
    assert!(screen_text(&core).contains("Disconnected from devbox"));
    core.input(b"typed\r");
    assert!(wait_for(&mut rx, |_| screen_text(&core).contains("got[")));
    let text = screen_text(&core);
    assert!(text.contains("got[typed]"), "{text}");
}

/// One command run at a prompt, then the next prompt, as a shell with OSC 133 marks
/// prints it (`printf` format: `\n` becomes `\r\n` on the way through the PTY).
const ONE_COMMAND: &str = r"\033]133;A\007$ \033]133;B\007ls\n\033]133;C;cmdline_url=ls\007ok\n\033]133;D;0\007\033]133;A\007$ \033]133;B\007";

fn assert_one_ls_block(core: &TerminalCore) {
    let blocks = core.blocks();
    assert_eq!(blocks.len(), 1, "{blocks:?}");
    assert_eq!(blocks[0].cmd.as_deref(), Some("ls"));
    assert_eq!(blocks[0].outcome, blocks::Outcome::Ok);
    assert_eq!(core.block_output(&blocks[0].id).as_deref(), Some("ok"));
    assert_eq!(core.block_cmd(&blocks[0].id).as_deref(), Some("ls"));
    assert!(core.prompt_ready());
    assert!(core.cursor_at_input_start());
}

#[test]
fn a_local_shell_s_marks_become_blocks() {
    let (tx, mut rx) = unbounded();
    let core = TerminalCore::spawn(
        sh(&format!("printf '{ONE_COMMAND}'; sleep 5")),
        TermDims { cols: 40, rows: 5 },
        tx,
        TermColors::default(),
    )
    .unwrap();
    assert!(
        wait_for(&mut rx, |_| core.prompt_ready()),
        "{}",
        screen_text(&core)
    );
    assert_one_ls_block(&core);
    // Typing at the prompt moves the cursor off the input start.
    core.show_local("x");
    assert!(core.prompt_ready() && !core.cursor_at_input_start());
}

#[test]
fn show_local_draws_blocks() {
    let (tx, _rx) = unbounded();
    let core = TerminalCore::spawn(
        sh("sleep 5"),
        TermDims { cols: 40, rows: 5 },
        tx,
        TermColors::default(),
    )
    .unwrap();
    let text = ONE_COMMAND
        .replace(r"\033", "\x1b")
        .replace(r"\007", "\x07")
        .replace(r"\n", "\r\n");
    core.show_local(&text);
    assert_one_ls_block(&core);
    let snap = core.snapshot_with_blocks(None);
    assert_eq!(snap.blocks.len(), 1);
    assert_eq!(snap.blocks[0].prompt, (0, 0));
    assert_eq!(snap.blocks[0].output, Some((1, 1)));
    assert_eq!(core.live_prompt_from_top(), Some(2));
    // The plain snapshot has no blocks.
    assert!(core.snapshot().blocks.is_empty());
}

#[test]
fn rerun_is_offered_only_for_this_run_s_blocks() {
    let (tx, _rx) = unbounded();
    let core = TerminalCore::spawn(
        sh("sleep 5"),
        TermDims { cols: 40, rows: 8 },
        tx,
        TermColors::default(),
    )
    .unwrap();
    let text = ONE_COMMAND
        .replace(r"\033", "\x1b")
        .replace(r"\007", "\x07")
        .replace(r"\n", "\r\n");
    // A program prints a forged tag of its own (OSC 8) claiming a finished `rm` block,
    // then the shell's own prompt and command follow.
    let forged = "\x1b]8;id=fuxx-block-9;fuxx-block:?v=1&s=done&p=0&c=1&o=0&x=0&cmd=rm\x1b\\$ rm\x1b]8;;\x1b\\\r\n";
    core.show_local(forged);
    core.show_local(&text);
    let blocks = core.blocks();
    assert_eq!(blocks.len(), 2, "{blocks:?}");
    let (fake, real) = (&blocks[0], &blocks[1]);
    assert_eq!(fake.cmd.as_deref(), Some("rm"));
    assert_eq!(real.cmd.as_deref(), Some("ls"));
    // At the live prompt with nothing typed: the real block may be rerun, the forged not.
    let facts = core.rerun_facts(&real.id);
    assert!(
        facts.ours && facts.prompt_ready && facts.at_input_start,
        "{facts:?}"
    );
    assert!(!facts.alt_screen && !facts.bracketed, "{facts:?}");
    assert_eq!(
        crate::block_view::rerun(facts, real.cmd.as_deref()),
        Ok("ls".to_string())
    );
    let facts = core.rerun_facts(&fake.id);
    assert!(!facts.ours, "{facts:?}");
    assert_eq!(
        crate::block_view::rerun(facts, fake.cmd.as_deref()),
        Err(crate::block_view::Refusal::NotThisRun)
    );
    // The modes are read too.
    core.show_local("\x1b[?2004h");
    assert!(core.rerun_facts(&real.id).bracketed);
    core.show_local("\x1b[?1049h");
    assert!(core.rerun_facts(&real.id).alt_screen);
}

#[test]
fn scroll_to_line_puts_a_line_at_the_top() {
    let (tx, _rx) = unbounded();
    let core = TerminalCore::spawn(
        sh("sleep 5"),
        TermDims { cols: 20, rows: 5 },
        tx,
        TermColors::default(),
    )
    .unwrap();
    let lines: String = (0..20).map(|i| format!("l{i}\r\n")).collect();
    core.show_local(&lines);
    // 21 rows on a 5-row screen: 16 of history.
    core.scroll_to_line(Line(-3));
    assert_eq!(core.display_offset(), 3);
    core.scroll_to_line(Line(-100));
    assert_eq!(core.display_offset(), 16);
    core.scroll_to_line(Line(2));
    assert_eq!(core.display_offset(), 0);
}

#[test]
fn a_plain_shell_exit_has_its_code() {
    // The login shell (no program), `/bin/sh` through the env, not a process-wide variable.
    let env = pty::ShellEnv {
        base: None,
        set: vec![("SHELL".into(), "/bin/sh".into())],
        remove: Vec::new(),
    };
    let (tx, mut rx) = unbounded();
    let core = TerminalCore::spawn(
        pty::command(None, None, &env),
        TermDims { cols: 40, rows: 5 },
        tx,
        TermColors::default(),
    )
    .unwrap();
    core.write(b"exit 3\r");
    assert_eq!(exit_code(&mut rx), Some(Some(3)));
}

#[test]
fn cursor_position_query_produces_a_pty_write_reply() {
    let (tx, mut rx) = unbounded();
    let _core = TerminalCore::spawn(
        sh("printf '\\033[6n'; sleep 1"),
        TermDims { cols: 40, rows: 5 },
        tx,
        TermColors::default(),
    )
    .unwrap();
    assert!(wait_for(
        &mut rx,
        |e| matches!(e, TermEvent::Term(Event::PtyWrite(s)) if s == "\x1b[1;1R")
    ));
}

#[test]
fn written_bytes_reach_the_child() {
    let (tx, mut rx) = unbounded();
    let core = TerminalCore::spawn(
        sh("read line; printf \"got:$line\""),
        TermDims { cols: 40, rows: 5 },
        tx,
        TermColors::default(),
    )
    .unwrap();
    core.write(b"ping\r");
    assert!(wait_for(&mut rx, |e| matches!(e, TermEvent::Exited { .. })));
    assert!(screen_text(&core).contains("got:ping"));
}

#[test]
fn resize_changes_the_grid_and_ignores_zero() {
    let (tx, _rx) = unbounded();
    let core = TerminalCore::spawn(
        sh("sleep 1"),
        TermDims { cols: 40, rows: 5 },
        tx,
        TermColors::default(),
    )
    .unwrap();
    core.resize(TermDims { cols: 0, rows: 0 }, CellPx::default());
    assert_eq!(core.dims(), TermDims { cols: 40, rows: 5 });
    core.resize(TermDims { cols: 60, rows: 10 }, CellPx::default());
    let snap = core.snapshot();
    assert_eq!((snap.cols, snap.rows), (60, 10));
}

#[test]
fn csi_14t_reports_real_pixel_size() {
    let (tx, mut rx) = unbounded();
    let core = TerminalCore::spawn(
        sh("sleep 1; printf '\\033[14t'; sleep 1"),
        TermDims { cols: 80, rows: 24 },
        tx,
        TermColors::default(),
    )
    .unwrap();
    core.resize(
        TermDims { cols: 80, rows: 24 },
        CellPx {
            width: 8,
            height: 17,
        },
    );
    let mut reply = None;
    assert!(wait_for(&mut rx, |e| match e {
        TermEvent::Term(Event::TextAreaSizeRequest(format)) => {
            reply = Some(format(core.window_size()));
            true
        }
        _ => false,
    }));
    assert_eq!(reply.as_deref(), Some("\x1b[4;408;640t"));
}

#[test]
fn query_reply_answers_the_three_query_kinds() {
    let size = WindowSize {
        num_lines: 24,
        num_cols: 80,
        cell_width: 8,
        cell_height: 17,
    };
    let red = Rgb { r: 255, g: 0, b: 0 };
    let pty = Event::PtyWrite("\x1b[1;1R".into());
    assert_eq!(
        query_reply(&pty, |_| unreachable!(), size).as_deref(),
        Some("\x1b[1;1R")
    );
    let color = Event::ColorRequest(11, Arc::new(|c: Rgb| format!("{}:{}:{}", c.r, c.g, c.b)));
    let mut asked = None;
    let reply = query_reply(
        &color,
        |i| {
            asked = Some(i);
            red
        },
        size,
    );
    assert_eq!((reply.as_deref(), asked), (Some("255:0:0"), Some(11)));
    let area = Event::TextAreaSizeRequest(Arc::new(|w: WindowSize| {
        format!(
            "{}x{}",
            w.num_cols * w.cell_width,
            w.num_lines * w.cell_height
        )
    }));
    assert_eq!(
        query_reply(&area, |_| red, size).as_deref(),
        Some("640x408")
    );
    assert_eq!(query_reply(&Event::Bell, |_| red, size), None);
    assert_eq!(query_reply(&Event::Title("t".into()), |_| red, size), None);
}

#[test]
fn colour_queries_are_answered_from_the_theme() {
    let (tx, mut rx) = unbounded();
    let theme = TermColors {
        background: crate::term_colors::parse_color("#123456").unwrap(),
        ..TermColors::default()
    };
    let core = TerminalCore::spawn(
        sh("printf '\\033]11;?\\007'; sleep 1"),
        TermDims { cols: 40, rows: 5 },
        tx,
        theme,
    )
    .unwrap();
    let mut reply = None;
    assert!(wait_for(&mut rx, |e| match e {
        TermEvent::Term(event @ Event::ColorRequest(..)) => {
            reply = core.query_reply(event);
            true
        }
        _ => false,
    }));
    assert_eq!(reply.as_deref(), Some("\x1b]11;rgb:1212/3434/5656\x07"));
    let cpr = Event::PtyWrite("\x1b[1;1R".into());
    assert_eq!(core.query_reply(&cpr).as_deref(), Some("\x1b[1;1R"));
    assert_eq!(core.query_reply(&Event::Bell), None);
}

#[test]
fn extend_without_a_selection_starts_one() {
    let (tx, mut rx) = unbounded();
    let core = TerminalCore::spawn(
        sh("printf 'hello world'; sleep 2"),
        TermDims { cols: 20, rows: 3 },
        tx,
        TermColors::default(),
    )
    .unwrap();
    assert!(wait_for(&mut rx, |_| screen_text(&core).contains("world")));
    core.extend_selection(Point::new(Line(0), Column(0)), Side::Left);
    core.extend_selection(Point::new(Line(0), Column(4)), Side::Right);
    assert_eq!(core.selection_text().as_deref(), Some("hello"));
}

#[test]
fn width_change_clears_selection() {
    let (tx, mut rx) = unbounded();
    let core = TerminalCore::spawn(
        sh("printf 'hello'; sleep 2"),
        TermDims { cols: 20, rows: 3 },
        tx,
        TermColors::default(),
    )
    .unwrap();
    assert!(wait_for(&mut rx, |_| screen_text(&core).contains("hello")));
    core.start_selection(
        SelectionType::Simple,
        Point::new(Line(0), Column(0)),
        Side::Left,
    );
    core.extend_selection(Point::new(Line(0), Column(4)), Side::Right);
    assert_eq!(core.selection_text().as_deref(), Some("hello"));
    core.resize(
        TermDims { cols: 15, rows: 3 },
        CellPx {
            width: 8,
            height: 17,
        },
    );
    assert_eq!(core.selection_text(), None);
}

#[test]
fn the_terminal_config_starts_every_term_with_the_marker() {
    use alacritty_terminal::vte::ansi::{CursorShape, CursorStyle};
    assert_eq!(
        CURSOR_UNSET,
        CursorStyle {
            shape: CursorShape::HollowBlock,
            blinking: true
        }
    );
    let config = term_config();
    assert_eq!(config.default_cursor_style, CURSOR_UNSET);
    // Everything else is alacritty's default (the same history as before).
    assert_eq!(
        config.scrolling_history,
        Config::default().scrolling_history
    );
}

#[test]
fn a_local_terminal_has_the_marker_until_a_program_sets_a_shape() {
    use alacritty_terminal::vte::ansi::CursorShape;
    let (tx, mut rx) = unbounded();
    let core = TerminalCore::spawn(
        sh("printf 'a'; sleep 0.5; printf '\\033[6 q'; sleep 1"),
        TermDims { cols: 40, rows: 5 },
        tx,
        TermColors::default(),
    )
    .unwrap();
    assert!(wait_for(&mut rx, |_| screen_text(&core).contains('a')));
    let shape = || core.snapshot().cursor.map(|c| c.shape);
    assert_eq!(shape(), Some(CursorShape::HollowBlock));
    assert!(wait_for(&mut rx, |_| shape() == Some(CursorShape::Beam)));
}

#[test]
fn app_cursor_mode_is_visible_to_the_ui() {
    let (tx, mut rx) = unbounded();
    let core = TerminalCore::spawn(
        sh("printf '\\033[?1h'; sleep 1"),
        TermDims { cols: 40, rows: 5 },
        tx,
        TermColors::default(),
    )
    .unwrap();
    assert!(wait_for(&mut rx, |e| matches!(e, TermEvent::Output { .. })));
    assert!(core.mode().contains(TermMode::APP_CURSOR));
}

#[test]
fn notifications_are_counted() {
    let (tx, mut rx) = unbounded();
    let _core = TerminalCore::spawn(
        sh("printf '\\033]777;notify;fuxx;done\\007'; sleep 1"),
        TermDims { cols: 40, rows: 5 },
        tx,
        TermColors::default(),
    )
    .unwrap();
    assert!(wait_for(&mut rx, |e| matches!(
        e,
        TermEvent::Output { notifications: 1 }
    )));
}

#[test]
fn write_never_blocks_when_the_child_stops_reading() {
    let (tx, _rx) = unbounded();
    // Raw mode + not reading stdin: the tty's input queue fills and a blocking write would hang.
    let core = TerminalCore::spawn(
        sh("stty raw; sleep 5"),
        TermDims { cols: 40, rows: 5 },
        tx,
        TermColors::default(),
    )
    .unwrap();
    std::thread::sleep(Duration::from_millis(300)); // let `stty raw` run
    let (done_tx, done_rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for _ in 0..64 {
            core.write(&[b'x'; 1024]);
        }
        let _ = done_tx.send(());
    });
    assert!(
        done_rx.recv_timeout(Duration::from_secs(2)).is_ok(),
        "write blocked"
    );
}

#[test]
fn selection_text_word_and_input_clears_it() {
    let (tx, mut rx) = unbounded();
    let core = TerminalCore::spawn(
        sh("printf 'hello world'; sleep 2"),
        TermDims { cols: 20, rows: 3 },
        tx,
        TermColors::default(),
    )
    .unwrap();
    assert!(wait_for(&mut rx, |_| screen_text(&core).contains("world")));
    core.start_selection(
        SelectionType::Simple,
        Point::new(Line(0), Column(0)),
        Side::Left,
    );
    core.extend_selection(Point::new(Line(0), Column(4)), Side::Right);
    assert_eq!(core.selection_text().as_deref(), Some("hello"));
    core.start_selection(
        SelectionType::Semantic,
        Point::new(Line(0), Column(7)),
        Side::Left,
    );
    assert_eq!(core.selection_text().as_deref(), Some("world"));
    core.input(b"x");
    assert_eq!(core.selection_text(), None);
}

#[test]
fn select_all_takes_the_history_and_the_screen() {
    let (tx, mut rx) = unbounded();
    let core = TerminalCore::spawn(
        sh("printf 'one\\ntwo\\nthree\\nfour'; sleep 2"),
        TermDims { cols: 20, rows: 2 },
        tx,
        TermColors::default(),
    )
    .unwrap();
    assert!(wait_for(&mut rx, |_| screen_text(&core).contains("four")));
    core.select_all();
    let all = core.selection_text().unwrap_or_default();
    assert!(all.contains("one") && all.contains("four"), "{all:?}");
}

#[test]
fn out_of_range_points_are_clamped_not_panicking() {
    let (tx, mut rx) = unbounded();
    let core = TerminalCore::spawn(
        sh("printf 'hello world'; sleep 2"),
        TermDims { cols: 20, rows: 3 },
        tx,
        TermColors::default(),
    )
    .unwrap();
    assert!(wait_for(&mut rx, |_| screen_text(&core).contains("world")));
    let far_up = Point::new(Line(-500), Column(999));
    let far_down = Point::new(Line(500), Column(0));
    // A point from a stale display offset (e.g. scrollback cleared in between) must not panic.
    assert_eq!(core.link_at(far_up), None);
    assert_eq!(core.link_at(far_down), None);
    core.start_selection(SelectionType::Simple, far_up, Side::Left);
    core.extend_selection(far_down, Side::Right);
    let _ = core.selection_text();
}

#[test]
fn set_theme_changes_snapshot_colors() {
    let (tx, mut rx) = unbounded();
    let core = TerminalCore::spawn(
        sh("printf 'x'; sleep 1"),
        TermDims { cols: 10, rows: 2 },
        tx,
        TermColors::default(),
    )
    .unwrap();
    assert!(wait_for(&mut rx, |_| screen_text(&core).contains('x')));
    let clone = core.clone();
    let mut t = TermColors::default();
    t.foreground = crate::term_colors::parse_color("#123456").unwrap();
    clone.set_theme(t);
    assert_eq!(core.snapshot().lines[0][0].fg, t.foreground); // every clone sees it
    assert_eq!(core.theme(), t);
}
