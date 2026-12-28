use super::super::{Shell, last_line};
use super::*;
use crate::providers::ShellEnd;
use std::io::{Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::time::Instant;

/// This test's own folder.
fn folder(name: &str) -> PathBuf {
    let dir = fuxx_base::test_temp::dir(name);
    std::fs::create_dir_all(&dir).expect("a folder");
    dir
}

#[test]
fn a_huge_or_broken_log_reads_only_its_end() {
    let dir = folder("agent-shells-huge");
    let huge = dir.join("huge.output");
    let mut file = std::fs::File::create(&huge).expect("a file");
    // 1 GB with nothing written in it but its end: no room taken on the disk.
    file.seek(SeekFrom::Start(1 << 30)).expect("a hole");
    file.write_all(b"\nlast\n").expect("its end");
    let FileEnd::Text(tail) = read_end(&huge, DETAIL_BYTES) else {
        panic!("it has words");
    };
    assert!(tail.len() <= DETAIL_BYTES as usize, "{}", tail.len());
    assert_eq!(last_lines(&tail, 1), ["last"]);

    let broken = dir.join("broken.output");
    std::fs::write(&broken, [0xff, b'\n', b'o', b'k']).expect("a file");
    let FileEnd::Text(tail) = read_end(&broken, DETAIL_BYTES) else {
        panic!("it has words");
    };
    assert_eq!(last_lines(&tail, DETAIL_LINES), ["\u{fffd}", "ok"]);

    let empty = dir.join("empty.output");
    std::fs::write(&empty, "").expect("a file");
    assert_eq!(read_end(&empty, DETAIL_BYTES), FileEnd::Empty);
    assert_eq!(read_end(&dir.join("none"), DETAIL_BYTES), FileEnd::Gone);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn the_last_ten_lines_without_colours() {
    let mut log: Vec<String> = (1..=12).map(|n| format!("  line {n}")).collect();
    log[10] = "\u{1b}[32m  line 11\u{1b}[0m".into();
    log[11] = "10%\r55%\r  line 12".into();
    let text = log.join("\n") + "\n\n   \n";
    let want: Vec<String> = (3..=12).map(|n| format!("  line {n}")).collect();
    assert_eq!(last_lines(&text, DETAIL_LINES), want);
    // An empty line between two stays; a progress bar's last rewrite can end in `\r`.
    assert_eq!(last_lines("a\n\nb\n", DETAIL_LINES), ["a", "", "b"]);
    assert_eq!(last_lines("a\r\nb\r\n", DETAIL_LINES), ["a", "b"]);
    assert_eq!(last_line("10%\r90%\r").as_deref(), Some("90%"));
}

/// A line still being written (a test run's dots) shows its newest end; one that is done, its start.
#[test]
fn an_unfinished_long_line_shows_its_end() {
    let dots = format!("{}{}", ".".repeat(16_000), "F..");
    let shown = &last_lines(&dots, DETAIL_LINES)[0];
    assert_eq!(shown.chars().count(), LINE_MAX);
    assert!(shown.ends_with("F.."), "{shown}");
    assert!(last_line(&format!("run\n{dots}")).is_some_and(|l| l.ends_with("F..")));
    let done = format!("start{dots}\n");
    assert!(last_lines(&done, 1)[0].starts_with("start"));
}

fn shell(running: bool, output: bool, line: Option<&str>) -> Shell {
    let now = Instant::now();
    Shell {
        id: "b1".into(),
        call: "c1".into(),
        description: String::new(),
        command: String::new(),
        output: output.then(|| PathBuf::from("/tmp/fx/b1.output")),
        started: now,
        ended: (!running).then_some((ShellEnd::Done, now)),
        stop: true,
        pid: None,
        last_line: line.map(String::from),
    }
}

#[test]
fn each_silence_has_its_words() {
    let words = |d: &Detail| detail_words(d, "Gemini");
    let empty = Some(&FileEnd::Empty);
    let quiet = detail(&shell(true, true, None), empty);
    assert_eq!(quiet, Detail::NothingYet);
    assert_eq!(
        words(&quiet).as_deref(),
        Some("No output yet. This command may only write when it ends.")
    );
    let ended = detail(&shell(false, true, None), empty);
    assert_eq!(ended, Detail::EndedEmpty);
    assert_eq!(
        words(&ended).as_deref(),
        Some("It ended without any output.")
    );
    let gone = detail(&shell(false, true, None), Some(&FileEnd::Gone));
    assert_eq!(gone, Detail::Gone);
    assert_eq!(words(&gone).as_deref(), Some("Its output file is gone."));
    let unshared = detail(&shell(true, false, None), None);
    assert_eq!(unshared, Detail::NotShared);
    assert_eq!(
        words(&unshared).as_deref(),
        Some("Gemini doesn't share this command's output.")
    );
    // Codex sends its lines: the last one.
    let sent = detail(&shell(true, false, Some("step 2")), None);
    assert_eq!(sent, Detail::Lines(vec!["step 2".into()]));
    assert_eq!(words(&sent), None);
}

#[test]
fn a_file_of_blank_lines_is_silent_and_an_unread_one_says_nothing() {
    let blank = FileEnd::Text("\n \n".into());
    assert_eq!(
        detail(&shell(true, true, None), Some(&blank)),
        Detail::NothingYet
    );
    let text = FileEnd::Text("one\ntwo\n".into());
    assert_eq!(
        detail(&shell(false, true, None), Some(&text)),
        Detail::Lines(vec!["one".into(), "two".into()])
    );
    // Before the first read: the line it had, or nothing (no words that the read takes back).
    let unread = detail(&shell(true, true, Some("one")), None);
    assert_eq!(unread, Detail::Lines(vec!["one".into()]));
    let unread = detail(&shell(false, true, None), None);
    assert_eq!(unread, Detail::Lines(Vec::new()));
}
