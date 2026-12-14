use super::*;

fn shell(id: &str, at: Instant) -> Shell {
    Shell {
        id: id.into(),
        call: format!("call-{id}"),
        description: format!("Run {id}"),
        command: "cargo test".into(),
        output: Some(PathBuf::from(format!("/tmp/fx/{id}.output"))),
        started: at,
        ended: None,
        last_line: None,
        stop: true,
        pid: None,
    }
}

fn three(now: Instant) -> Shells {
    let mut s = Shells::default();
    for id in ["a", "b", "c"] {
        s.start(shell(id, now));
    }
    s
}

#[test]
fn counts_and_tone_follow_the_shells() {
    let t0 = Instant::now();
    let mut s = three(t0);
    assert_eq!((s.counts(), s.tone()), ((0, 3), Tone::Running));
    assert_eq!(tab_words(&s), "0/3");
    let ended = s.end("a", ShellEnd::Done, None, t0 + Duration::from_secs(400));
    assert_eq!(ended.map(|e| e.id.as_str()), Some("a"));
    assert_eq!(s.header(), "1 of 3 done \u{b7} 2 running");
    s.end("b", ShellEnd::Stopped, None, t0);
    s.end("c", ShellEnd::Done, None, t0);
    assert_eq!((s.counts(), s.tone()), ((3, 3), Tone::Done));
    // Chore 34: all done, no words (the tab shrinks to its green icon).
    assert_eq!(tab_words(&s), "");
    assert_eq!(s.header(), "3 of 3 done");
    // An end told twice (or of no shell) is no news.
    assert!(s.end("a", ShellEnd::Done, None, t0).is_none());
    assert!(s.end("zz", ShellEnd::Done, None, t0).is_none());
}

#[test]
fn your_message_clears_the_finished_and_keeps_the_running() {
    let t0 = Instant::now();
    let mut s = three(t0);
    s.end("a", ShellEnd::Done, None, t0);
    s.you_sent();
    assert_eq!(s.counts(), (0, 2), "a dev server started before stays");
    s.end("b", ShellEnd::Done, None, t0);
    s.end("c", ShellEnd::Done, None, t0);
    s.you_sent();
    assert!(s.is_empty(), "the tab goes with your next message");
}

#[test]
fn a_failure_is_red_until_the_popover_opens() {
    let t0 = Instant::now();
    let mut s = three(t0);
    s.end("a", ShellEnd::Failed, None, t0);
    assert_eq!(s.tone(), Tone::Failed);
    assert_eq!(tab_words(&s), "1/3 \u{2715}");
    assert_eq!(s.header(), "1 of 3 done \u{b7} 2 running \u{b7} 1 failed");
    s.seen();
    assert_eq!(s.tone(), Tone::Running);
    assert_eq!(tab_words(&s), "1/3");
    // A stop is no failure.
    s.end("b", ShellEnd::Stopped, None, t0);
    assert_eq!(s.tone(), Tone::Running);
}

#[test]
fn finished_rows_drop_off_after_two_minutes() {
    let t0 = Instant::now();
    let mut s = three(t0);
    s.end("a", ShellEnd::Done, None, t0 + Duration::from_secs(10));
    let ids = |rows: Vec<&Shell>| rows.iter().map(|r| r.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(s.rows(t0 + Duration::from_secs(20))), ["b", "c", "a"]);
    assert_eq!(ids(s.rows(t0 + Duration::from_secs(131))), ["b", "c"]);
    assert_eq!(s.counts(), (1, 3), "the tab still counts it");
    assert_eq!(s.row_files(t0 + Duration::from_secs(131)).len(), 2);
}

#[test]
fn the_end_keeps_the_starts_file_when_it_names_none() {
    let t0 = Instant::now();
    let mut s = three(t0);
    s.end("a", ShellEnd::Done, None, t0);
    assert_eq!(
        s.get("a").and_then(|a| a.output.clone()),
        Some(PathBuf::from("/tmp/fx/a.output"))
    );
    s.end("b", ShellEnd::Done, Some(PathBuf::from("/tmp/fx/new")), t0);
    assert_eq!(
        s.get("b").and_then(|b| b.output.clone()),
        Some(PathBuf::from("/tmp/fx/new"))
    );
}

#[test]
fn the_process_gone_stops_what_runs() {
    let t0 = Instant::now();
    let mut s = three(t0);
    s.end("a", ShellEnd::Failed, None, t0);
    s.seen();
    s.gone(t0);
    assert_eq!(s.counts(), (3, 3));
    assert!(matches!(
        s.get("b").and_then(|b| b.ended),
        Some((ShellEnd::Stopped, _))
    ));
    assert_eq!(s.tone(), Tone::Done);
}

#[test]
fn the_chat_row_finds_a_running_shell_by_its_call() {
    let t0 = Instant::now();
    let mut s = three(t0);
    assert_eq!(
        s.running_for_call("call-a").map(|a| a.id.as_str()),
        Some("a")
    );
    s.end("a", ShellEnd::Done, None, t0);
    assert!(s.running_for_call("call-a").is_none());
    assert_eq!(
        row_words(Duration::from_secs(252)),
        "running in the background \u{b7} 4m 12s"
    );
}

#[test]
fn banner_words_say_how_it_ended() {
    let t0 = Instant::now();
    let mut s = three(t0);
    s.end("a", ShellEnd::Done, None, t0 + Duration::from_secs(400));
    s.end("b", ShellEnd::Failed, None, t0 + Duration::from_secs(5));
    s.end("c", ShellEnd::Stopped, None, t0 + Duration::from_secs(5));
    assert_eq!(
        banner_words(s.get("a").unwrap()),
        "Run a \u{b7} done in 6m 40s"
    );
    assert_eq!(banner_words(s.get("b").unwrap()), "Run b \u{b7} failed");
    assert_eq!(banner_words(s.get("c").unwrap()), "Run c \u{b7} stopped");
}

#[test]
fn the_last_line_is_the_last_with_words() {
    assert_eq!(
        last_line("step 1\nstep 2\n\n  \n").as_deref(),
        Some("step 2")
    );
    assert_eq!(
        last_line("Compiling 10%\rCompiling 55%\rCompiling 90%\n").as_deref(),
        Some("Compiling 90%")
    );
    assert_eq!(
        last_line("\u{1b}[1m\u{1b}[32m   Finished\u{1b}[0m test profile\n").as_deref(),
        Some("Finished test profile")
    );
    assert_eq!(last_line(""), None);
    assert_eq!(last_line("\n\n"), None);
    let long = "x".repeat(500);
    assert_eq!(last_line(&long).map(|l| l.chars().count()), Some(LINE_MAX));
}

#[test]
fn read_tail_reads_the_files_end() {
    let dir = fuxx_base::test_temp::dir("agent-shells-tail");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("b1.output");
    let mut text = "old line\n".repeat(1000);
    text.push_str("step 3\n");
    std::fs::write(&path, &text).unwrap();
    let tail = read_tail(&path).unwrap();
    assert!(tail.len() <= TAIL_BYTES as usize);
    assert_eq!(last_line(&tail).as_deref(), Some("step 3"));
    assert!(read_tail(&dir.join("none")).is_none());
    std::fs::remove_dir_all(&dir).ok();
}

/// M11bj: a shell known only by its process (Gemini's) ends when that process is gone; only running shells with a
/// pid are asked about.
#[test]
fn a_gone_pid_ends_the_shell() {
    let now = Instant::now();
    let mut s = Shells::default();
    let with_pid = |id: &str, pid| Shell {
        pid: Some(pid),
        stop: false,
        ..shell(id, now)
    };
    s.start(with_pid("p1", 101));
    s.start(with_pid("p2", 102));
    s.start(shell("t3", now));
    s.start(with_pid("p4", 104));
    s.end("p4", ShellEnd::Done, None, now);
    let asked = std::cell::RefCell::new(Vec::new());
    let gone = s.gone_pids(|pid| {
        asked.borrow_mut().push(pid);
        pid != 102
    });
    assert_eq!(gone, vec!["p2".to_string()]);
    assert_eq!(s.watched_pids(), vec![101, 102]);
    assert_eq!(
        *asked.borrow(),
        vec![101, 102],
        "only running shells with a pid"
    );
}
