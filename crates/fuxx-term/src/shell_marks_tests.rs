use super::*;

fn feed(bytes: &[u8]) -> Vec<(usize, Mark)> {
    MarkScanner::new().feed(bytes)
}

fn marks(bytes: &[u8]) -> Vec<Mark> {
    feed(bytes).into_iter().map(|(_, m)| m).collect()
}

#[test]
fn reads_the_four_marks() {
    assert_eq!(
        feed(b"\x1b]133;A\x07x\x1b]133;B\x1b\\"),
        vec![
            (8, Mark::PromptStart { redraw: true }),
            (18, Mark::CommandStart)
        ]
    );
    assert_eq!(
        marks(b"\x1b]133;C;cmdline_url=echo%20hi\x07"),
        vec![Mark::OutputStart {
            cmd: Some("echo hi".into()),
            truncated: false
        }]
    );
    assert_eq!(
        marks(b"\x1b]133;D;1\x07"),
        vec![Mark::Done { exit: Some(1) }]
    );
    assert_eq!(marks(b"\x1b]133;D\x07"), vec![Mark::Done { exit: None }]);
    // Other keys after the letter are ignored.
    assert_eq!(
        marks(b"\x1b]133;A;cl=m;aid=7\x07"),
        vec![Mark::PromptStart { redraw: true }]
    );
    // `redraw=0`: the shell does not redraw its prompt after a resize (kitty's key), so it
    // is left as it is; anything else, it does (2026-11-20).
    assert_eq!(
        marks(b"\x1b]133;A;aid=7;redraw=0\x07"),
        vec![Mark::PromptStart { redraw: false }]
    );
    assert_eq!(
        marks(b"\x1b]133;A;redraw=1\x07"),
        vec![Mark::PromptStart { redraw: true }]
    );
    assert_eq!(
        marks(b"\x1b]133;C\x07"),
        vec![Mark::OutputStart {
            cmd: None,
            truncated: false
        }]
    );
    assert_eq!(
        marks(b"\x1b]133;D;-3;aid=7\x07"),
        vec![Mark::Done { exit: Some(-3) }]
    );
}

#[test]
fn a_mark_split_at_every_byte_is_found_once() {
    let all: &[u8] = b"ab\x1b]133;C;cmdline_url=ls\x07cd";
    let end = all.len() - 2; // just past the BEL
    for split in 0..=all.len() {
        let mut scanner = MarkScanner::new();
        let first = scanner.feed(&all[..split]);
        let second = scanner.feed(&all[split..]);
        let want = Mark::OutputStart {
            cmd: Some("ls".into()),
            truncated: false,
        };
        if split >= end {
            assert_eq!(first, vec![(end, want)], "split {split}");
            assert!(second.is_empty(), "split {split}: {second:?}");
        } else {
            // Before the mark or inside it: the second feed ends it.
            assert!(first.is_empty(), "split {split}: {first:?}");
            assert_eq!(second, vec![(end - split, want)], "split {split}");
        }
    }
    // `ESC \` split between its two bytes.
    let mut scanner = MarkScanner::new();
    assert!(scanner.feed(b"\x1b]133;B\x1b").is_empty());
    assert_eq!(scanner.feed(b"\\z"), vec![(1, Mark::CommandStart)]);
}

#[test]
fn ignores_other_letters_and_bad_input() {
    assert!(marks(b"\x1b]133;P\x07").is_empty());
    assert!(marks(b"\x1b]133;Z\x07").is_empty());
    assert!(marks(b"\x1b]1330;A\x07").is_empty());
    assert!(marks(b"\x1b]133;AB\x07").is_empty());
    assert!(marks(b"\x1b]133;\x07").is_empty());
    assert_eq!(marks(b"\x1b]133;D;x\x07"), vec![Mark::Done { exit: None }]);
    assert_eq!(
        marks(b"\x1b]133;C;cmdline_url=a%G1\x07"),
        vec![Mark::OutputStart {
            cmd: None,
            truncated: false
        }]
    );
    assert_eq!(
        marks(b"\x1b]133;C;cmdline_url=a%2\x07"),
        vec![Mark::OutputStart {
            cmd: None,
            truncated: false
        }]
    );
    // Not UTF-8 once decoded.
    assert_eq!(
        marks(b"\x1b]133;C;cmdline_url=%FF\x07"),
        vec![Mark::OutputStart {
            cmd: None,
            truncated: false
        }]
    );
    // An ESC inside a mark abandons it; one that begins a new mark still counts.
    assert!(marks(b"\x1b]133;A\x1b[0m\x07").is_empty());
    assert_eq!(
        feed(b"\x1b]133;A\x1b]133;B\x07"),
        vec![(15, Mark::CommandStart)]
    );
    // A BEL outside a mark is just a bell.
    assert!(marks(b"\x07\x1b\\x").is_empty());
}

#[test]
fn drops_an_overlong_mark() {
    // An overlong C still says output started, without its command (fix round 1).
    let mut bytes = b"\x1b]133;C;cmdline_url=".to_vec();
    bytes.extend(std::iter::repeat_n(b'a', 9000));
    bytes.push(0x07);
    let mut scanner = MarkScanner::new();
    assert_eq!(
        scanner.feed(&bytes),
        vec![(
            bytes.len(),
            Mark::OutputStart {
                cmd: None,
                truncated: true
            }
        )]
    );
    // Split across reads, ended by `ESC \`.
    let mut scanner = MarkScanner::new();
    assert!(scanner.feed(&bytes[..9010]).is_empty());
    let mut rest = bytes[9010..bytes.len() - 1].to_vec();
    rest.extend_from_slice(b"\x1b\\");
    assert_eq!(
        scanner.feed(&rest),
        vec![(
            rest.len(),
            Mark::OutputStart {
                cmd: None,
                truncated: true
            }
        )]
    );
    // Any other overlong mark is dropped; the next mark is still found.
    let mut overlong_a = b"\x1b]133;A;".to_vec();
    overlong_a.extend(std::iter::repeat_n(b'k', 9000));
    overlong_a.push(0x07);
    assert!(scanner.feed(&overlong_a).is_empty());
    let mut not_c = b"\x1b]133;Cx".to_vec();
    not_c.extend(std::iter::repeat_n(b'k', 9000));
    not_c.push(0x07);
    assert!(scanner.feed(&not_c).is_empty());
    // An ESC still abandons an overlong mark.
    let mut abandoned = b"\x1b]133;C;".to_vec();
    abandoned.extend(std::iter::repeat_n(b'k', 9000));
    abandoned.extend_from_slice(b"\x1b[0m\x07");
    assert!(scanner.feed(&abandoned).is_empty());
    assert_eq!(
        scanner.feed(b"\x1b]133;A\x07"),
        vec![(8, Mark::PromptStart { redraw: true })]
    );
    // Exactly at the cap is kept.
    let mut at_cap = b"\x1b]133;D;0;".to_vec();
    at_cap.extend(std::iter::repeat_n(b'k', MARK_CAP - 4));
    at_cap.push(0x07);
    assert_eq!(marks(&at_cap), vec![Mark::Done { exit: Some(0) }]);
    let mut over = b"\x1b]133;D;0;".to_vec();
    over.extend(std::iter::repeat_n(b'k', MARK_CAP - 3));
    over.push(0x07);
    assert!(marks(&over).is_empty());
}

/// `clear`'s erase-everything pair (macOS: `ESC[3J ESC[H ESC[2J`) is found where its 2J
/// ends, also split over reads; a plain 2J (⌃L) or output between the two isn't one.
#[test]
fn full_clears_are_found_after_their_2j() {
    let mut f = FullClear::default();
    assert_eq!(f.feed(b"ab\x1b[3J\x1b[H\x1b[2Jcd"), vec![13]);
    assert_eq!(
        f.feed(b"\x1b[H\x1b[2J"),
        Vec::<usize>::new(),
        "a plain 2J keeps it"
    );
    assert_eq!(
        f.feed(b"\x1b[3Jout\x1b[2J"),
        Vec::<usize>::new(),
        "output between"
    );
    let mut split = FullClear::default();
    assert_eq!(split.feed(b"\x1b[3"), Vec::<usize>::new());
    assert_eq!(split.feed(b"J\x1b[H\x1b["), Vec::<usize>::new());
    assert_eq!(split.feed(b"2Jx"), vec![2]);
}
