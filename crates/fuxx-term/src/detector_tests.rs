use super::*;

#[test]
fn detects_full_intro_in_one_chunk() {
    let mut d = OscDetector::new();
    assert_eq!(d.feed(b"\x1b]9;hello\x07"), 1);
}

#[test]
fn detects_intro_split_across_chunks() {
    let mut d = OscDetector::new();
    assert_eq!(d.feed(b"some output\x1b"), 0);
    assert_eq!(d.feed(b"]9;done\x07"), 1);
}

#[test]
fn ignores_plain_text() {
    let mut d = OscDetector::new();
    assert_eq!(d.feed(b"hello world\n"), 0);
}

#[test]
fn counts_two_intros_in_one_chunk() {
    let mut d = OscDetector::new();
    assert_eq!(d.feed(b"\x1b]9;a\x07\x1b]9;b\x07"), 2);
}

#[test]
fn restarts_on_repeated_esc() {
    let mut d = OscDetector::new();
    // A stray ESC before the real intro must not swallow the match.
    assert_eq!(d.feed(b"\x1b\x1b]9;x\x07"), 1);
}

#[test]
fn detects_kitty_osc_99() {
    let mut d = OscDetector::new();
    // Claude Code's kitty notification: title, body, then "done + focus".
    let kitty = b"\x1b]99;i=1:d=0:p=title;Claude Code\x1b\\\x1b]99;i=1:p=body;Done\x1b\\\x1b]99;i=1:d=1:a=focus;\x1b\\";
    assert_eq!(d.feed(kitty), 3);
}

#[test]
fn detects_ghostty_osc_777_notify() {
    let mut d = OscDetector::new();
    assert_eq!(d.feed(b"\x1b]777;notify;Claude Code;Done\x07"), 1);
}

#[test]
fn ignores_other_osc_777() {
    let mut d = OscDetector::new();
    assert_eq!(d.feed(b"\x1b]777;preexec\x07"), 0);
}

#[test]
fn ignores_osc_9_progress_bar() {
    let mut d = OscDetector::new();
    assert_eq!(
        d.feed(b"\x1b]9;4;3;\x07\x1b]9;4;1;50\x07\x1b]9;4;0;\x07"),
        0
    );
}

#[test]
fn ignores_progress_bar_split_across_chunks() {
    let mut d = OscDetector::new();
    assert_eq!(d.feed(b"\x1b]9;"), 0);
    assert_eq!(d.feed(b"4"), 0);
    assert_eq!(d.feed(b";1;50\x07"), 0);
}

#[test]
fn osc_9_message_starting_with_4_still_counts() {
    let mut d = OscDetector::new();
    assert_eq!(d.feed(b"\x1b]9;42 tests passed\x07"), 1);
}

#[test]
fn osc_9_is_counted_in_the_chunk_after_its_intro() {
    let mut d = OscDetector::new();
    assert_eq!(d.feed(b"\x1b]9;"), 0);
    assert_eq!(d.feed(b"done\x07"), 1);
}

#[test]
fn a_reported_folder_is_read_whichever_way_it_ends() {
    let mut c = CwdReports::new();
    let bel = c.feed(b"$ cd api\r\n\x1b]7;file://mac.local/Users/me/code/api\x07$ ");
    assert_eq!(
        bel,
        Some(CwdReport {
            host: "mac.local".into(),
            path: "/Users/me/code/api".into()
        })
    );
    let st = c.feed(b"\x1b]7;file://mac.local/tmp\x1b\\").map(|r| r.path);
    assert_eq!(st, Some(PathBuf::from("/tmp")));
    assert_eq!(c.feed(b"plain output\n"), None);
}

#[test]
fn a_report_split_across_reads_is_still_read_and_the_last_wins() {
    let mut c = CwdReports::new();
    assert_eq!(c.feed(b"\x1b]7;file://h/Us"), None);
    assert_eq!(c.feed(b"ers/me\x1b"), None);
    assert_eq!(c.feed(b"\\").map(|r| r.path), Some("/Users/me".into()));
    let two = c
        .feed(b"\x1b]7;file://h/a\x07\x1b]7;file://h/b\x07")
        .map(|r| r.path);
    assert_eq!(two, Some(PathBuf::from("/b")));
}

#[test]
fn other_sequences_and_bad_reports_are_not_folders() {
    let mut c = CwdReports::new();
    // Notifications and titles aren't reports.
    assert_eq!(c.feed(b"\x1b]777;notify;x;y\x07\x1b]0;title\x07"), None);
    // An ESC that isn't the end abandons it.
    assert_eq!(c.feed(b"\x1b]7;file://h/x\x1b[0m\x07"), None);
    // Too long: dropped, and the next one still reads.
    let mut long = b"\x1b]7;file://h/".to_vec();
    long.extend(std::iter::repeat_n(b'a', CWD_LIMIT + 10));
    long.push(0x07);
    assert_eq!(c.feed(&long), None);
    assert_eq!(
        c.feed(b"\x1b]7;file://h/ok\x07").map(|r| r.path),
        Some(PathBuf::from("/ok"))
    );
}

#[test]
fn a_report_url_gives_its_decoded_path() {
    let path = |s: &str| cwd_from_report(s.as_bytes()).map(|r| r.path);
    assert_eq!(path("file://mac/Users/me"), Some("/Users/me".into()));
    // No host.
    assert_eq!(path("file:///Users/me"), Some("/Users/me".into()));
    // Percent-encoded, including a space and UTF-8.
    assert_eq!(
        path("file://mac/Users/me/My%20Code/caf%C3%A9"),
        Some("/Users/me/My Code/café".into())
    );
    assert_eq!(path("kitty-shell-cwd://mac/x"), None);
    assert_eq!(path("file://mac"), None);
    assert_eq!(path("file://mac/a%2"), None);
    assert_eq!(path("file://mac/a%zz"), None);
    assert_eq!(path(""), None);
    // Control characters (a newline, ESC, a right-to-left override) are no folder a row
    // should print.
    assert_eq!(path("file://mac/a%0Ab"), None);
    assert_eq!(path("file://mac/a%1B[31m"), None);
    assert_eq!(path("file://mac/a%E2%80%AEb"), None);
}

#[test]
fn a_report_keeps_the_host_it_names() {
    let host = |s: &str| cwd_from_report(s.as_bytes()).map(|r| r.host);
    assert_eq!(host("file://Mac.local/Users/me"), Some("Mac.local".into()));
    assert_eq!(host("file://devbox/home/me"), Some("devbox".into()));
    assert_eq!(host("file:///Users/me"), Some(String::new()));
}
