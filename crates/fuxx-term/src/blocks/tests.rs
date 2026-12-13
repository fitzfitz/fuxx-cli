use super::*;
use crate::terminal::term_config;
use alacritty_terminal::event::VoidListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::Column;
use alacritty_terminal::term::{Config, TermMode};

const A: &[u8] = b"\x1b]133;A\x07";
const B: &[u8] = b"\x1b]133;B\x1b\\";

fn c(cmd: Option<&str>) -> Vec<u8> {
    match cmd {
        Some(cmd) => format!("\x1b]133;C;cmdline_url={cmd}\x07").into_bytes(),
        None => b"\x1b]133;C\x07".to_vec(),
    }
}

fn d(exit: Option<i32>) -> Vec<u8> {
    match exit {
        Some(x) => format!("\x1b]133;D;{x}\x07").into_bytes(),
        None => b"\x1b]133;D\x07".to_vec(),
    }
}

/// A p10k-style prompt (left part, then a right prompt reaching the last column), marked as
/// p10k marks it (a plain A), and zsh's redraw after a resize: `\r`, clear to the end of
/// the screen from the cursor's row, the prompt again.
const A_REDRAW: &[u8] = A;
const A_NO_REDRAW: &[u8] = b"\x1b]133;A;redraw=0\x07";
fn right_prompt(cols: usize) -> Vec<u8> {
    // "~ " on the left; "12:00" ending at the last column; the cursor back after "~ ".
    let mut v = A_REDRAW.to_vec();
    v.extend_from_slice(b"~ \x1b[K");
    // (Written in the last column, the cursor stays there: back `cols - 3` to column 2.)
    v.extend_from_slice(format!("\x1b[{}C12:00\x1b[{}D", cols - 7, cols - 3).as_bytes());
    v.extend_from_slice(B);
    v
}
fn zsh_redraw(cols: usize) -> Vec<u8> {
    let mut v = b"\r\x1b[J".to_vec();
    v.extend(right_prompt(cols));
    v
}
/// How many rows, history included, start with the prompt's "~ ".
fn prompt_rows(term: &Term<VoidListener>) -> usize {
    let grid = term.grid();
    (grid.topmost_line().0..=grid.bottommost_line().0)
        .filter(|&l| {
            let row = &grid[Line(l)];
            row[Column(0)].c == '~' && row[Column(1)].c == ' '
        })
        .count()
}

/// Your report (2026-11-20, a p10k prompt after a window resize: copies of the prompt
/// stacked up): the reflow put the cursor on the prompt row's wrapped tail, so zsh's redraw
/// (from the cursor's row down) left the prompt's head behind, a copy per resize step. With
/// a shell that redraws its prompt, the prompt is emptied before a width change (as kitty
/// and Ghostty do), so nothing reflows under it.
#[test]
fn resizing_at_a_redrawing_prompt_leaves_one_prompt() {
    for out in [0, 2, 8] {
        let mut sh = Shell::new();
        for i in 0..out {
            sh.feed(format!("line {i}\r\n").as_bytes());
        }
        sh.feed(&right_prompt(20));
        assert_eq!(prompt_rows(&sh.term), 1, "{out} lines above: drawn once");
        for cols in [17, 14, 11, 16, 20, 9, 20] {
            resize(&mut sh.term, &mut sh.tagger, TermDims { cols, rows: 6 });
            sh.feed(&zsh_redraw(cols));
            assert_eq!(
                prompt_rows(&sh.term),
                1,
                "{out} lines above, at {cols} cols: one prompt"
            );
            assert_eq!(sh.term.grid().cursor.point.column, Column(2), "{cols} cols");
        }
        // The output above it is still there.
        if out > 0 {
            let grid = sh.term.grid();
            let text: String = (grid.topmost_line().0..=grid.bottommost_line().0)
                .map(|l| {
                    (0..grid.columns())
                        .map(|c| grid[Line(l)][Column(c)].c)
                        .collect::<String>()
                })
                .collect();
            assert!(
                text.contains(&format!("line {}", out - 1)),
                "{out}: output kept"
            );
        }
    }
}

/// Your report (2026-11-21, a tab resized 50 times or more: right-prompt pieces and blank
/// rows piling up above the prompt, the cards pushed up): Powerlevel10k writes a redraw in
/// two pieces, `A`, the left side and `B`, then the right side placed for the width zsh
/// knew. A resize between them makes the second piece stale: in the narrower grid its
/// right side wraps and the cursor ends a row lower, where zsh's next redraw starts. That
/// next redraw's A puts the prompt back on the row the resize emptied, and the stale piece
/// is cleared.
#[test]
fn a_resize_mid_redraw_leaves_no_pieces() {
    let left = |sh: &mut Shell| {
        let mut v = b"\r\r\x1b[J".to_vec();
        v.extend_from_slice(A_REDRAW);
        v.extend_from_slice(b"~ ");
        v.extend_from_slice(B);
        sh.feed(&v);
    };
    let right = |sh: &mut Shell, cols: usize| {
        sh.feed(format!("\x1b[K\x1b[{}C12:00\x1b[{}D", cols - 7, cols - 3).as_bytes());
    };
    let mut sh = Shell::new();
    sh.feed(b"out\r\n");
    left(&mut sh);
    right(&mut sh, 20);
    let row = sh.term.grid().cursor.point.line;
    for (zsh_knew, now) in [(16, 9), (20, 10), (18, 9), (20, 12), (17, 9)] {
        // zsh's redraw for the width it knew: its first piece, then the window narrows,
        // then its second piece (stale), then the redraw for the new width.
        resize(
            &mut sh.term,
            &mut sh.tagger,
            TermDims {
                cols: zsh_knew,
                rows: 6,
            },
        );
        left(&mut sh);
        resize(
            &mut sh.term,
            &mut sh.tagger,
            TermDims { cols: now, rows: 6 },
        );
        right(&mut sh, zsh_knew);
        left(&mut sh);
        right(&mut sh, now);
        let grid = sh.term.grid();
        let rows_with = |needle: &str| {
            (grid.topmost_line().0..=grid.bottommost_line().0)
                .filter(|&l| {
                    let text: String = (0..grid.columns())
                        .map(|c| grid[Line(l)][Column(c)].c)
                        .collect();
                    text.contains(needle)
                })
                .count()
        };
        assert_eq!(rows_with("12:00"), 1, "{zsh_knew} → {now}: one right side");
        assert_eq!(rows_with(":00"), 1, "{zsh_knew} → {now}: no piece of one");
        assert_eq!(prompt_rows(&sh.term), 1, "{zsh_knew} → {now}: one prompt");
        assert_eq!(
            grid.cursor.point.line, row,
            "{zsh_knew} → {now}: on its row"
        );
    }
}

/// Two resizes before the shell's redraw (the first emptied the prompt and its tag, so the
/// second finds no tag): the second empties the same rows again, so they never reflow, and
/// the redraw lands on the prompt's row whatever reflowed above it. The output stays.
#[test]
fn two_resizes_before_the_redraw_keep_the_output() {
    let left = |sh: &mut Shell| {
        let mut v = b"\r\r\x1b[J".to_vec();
        v.extend_from_slice(A_REDRAW);
        v.extend_from_slice(b"~ ");
        v.extend_from_slice(B);
        sh.feed(&v);
    };
    let right = |sh: &mut Shell, cols: usize| {
        sh.feed(format!("\x1b[K\x1b[{}C12:00\x1b[{}D", cols - 7, cols - 3).as_bytes());
    };
    let text_of = |sh: &Shell, l: i32| -> String {
        let grid = sh.term.grid();
        (0..grid.columns())
            .map(|c| grid[Line(l)][Column(c)].c)
            .collect()
    };
    let mut sh = Shell::new();
    // A full screen: narrower reflows push rows into the scrollback.
    for i in 0..4 {
        sh.feed(format!("line{i} 3456789abcdefgh\r\n").as_bytes());
    }
    left(&mut sh);
    right(&mut sh, 20);
    for (first, second) in [(16, 9), (12, 20), (18, 9), (9, 14)] {
        // The first resize empties the prompt and its tag; the stale second piece of the
        // redraw before it arrives; the second resize finds no tag; then the redraw.
        resize(
            &mut sh.term,
            &mut sh.tagger,
            TermDims {
                cols: first,
                rows: 6,
            },
        );
        right(&mut sh, 20);
        resize(
            &mut sh.term,
            &mut sh.tagger,
            TermDims {
                cols: second,
                rows: 6,
            },
        );
        left(&mut sh);
        right(&mut sh, second);
        resize(&mut sh.term, &mut sh.tagger, TermDims { cols: 20, rows: 6 });
        left(&mut sh);
        right(&mut sh, 20);
        // The last output line (21 cells, two rows at 20 columns) right above the prompt.
        let row = sh.term.grid().cursor.point.line;
        let above = format!(
            "{}{}",
            text_of(&sh, row.0 - 2),
            text_of(&sh, row.0 - 1).trim_end()
        );
        assert_eq!(
            above, "line3 3456789abcdefgh",
            "{first} → {second}: the output's end right above the prompt"
        );
        assert_eq!(prompt_rows(&sh.term), 1, "{first} → {second}: one prompt");
    }
}

/// A prompt whose A says the shell doesn't redraw it (`redraw=0`) is left alone, and so is
/// a running command's screen: only a redrawing shell's live prompt is emptied.
#[test]
fn only_a_redrawing_prompt_is_emptied_on_resize() {
    let mut plain = Shell::new();
    plain.feed(A_NO_REDRAW).feed(b"$ ").feed(B).feed(b"typed");
    resize(
        &mut plain.term,
        &mut plain.tagger,
        TermDims { cols: 12, rows: 6 },
    );
    let row0: String = (0..7)
        .map(|c| plain.term.grid()[Line(0)][Column(c)].c)
        .collect();
    assert_eq!(row0, "$ typed", "redraw=0: left alone");
    let mut running = Shell::new();
    running
        .feed(A_REDRAW)
        .feed(b"$ ")
        .feed(B)
        .feed(b"ls\r\n")
        .feed(&c(Some("ls")));
    running.feed(b"output");
    resize(
        &mut running.term,
        &mut running.tagger,
        TermDims { cols: 12, rows: 6 },
    );
    let row1: String = (0..6)
        .map(|c| running.term.grid()[Line(1)][Column(c)].c)
        .collect();
    assert_eq!(row1, "output", "a running command: left alone");
    // Same width (a height change): nothing emptied either.
    let mut tall = Shell::new();
    tall.feed(A_REDRAW).feed(b"$ ").feed(B).feed(b"typed");
    resize(
        &mut tall.term,
        &mut tall.tagger,
        TermDims { cols: 20, rows: 9 },
    );
    let row0: String = (0..7)
        .map(|c| tall.term.grid()[Line(0)][Column(c)].c)
        .collect();
    assert_eq!(row0, "$ typed", "a height change: left alone");
}

/// A Term of 20 × 6 with 50 lines of history, fed through `advance`.
struct Shell {
    term: Term<VoidListener>,
    processor: Processor<StdSyncHandler>,
    tagger: Tagger,
    scanner: MarkScanner,
}

impl Shell {
    fn new() -> Self {
        let config = Config {
            scrolling_history: 50,
            ..term_config()
        };
        Shell {
            term: Term::new(config, &TermDims { cols: 20, rows: 6 }, VoidListener),
            processor: Processor::new(),
            tagger: Tagger::new(),
            scanner: MarkScanner::new(),
        }
    }

    fn feed(&mut self, bytes: &[u8]) -> &mut Self {
        advance(
            &mut self.processor,
            &mut self.term,
            &mut self.tagger,
            &mut self.scanner,
            bytes,
        );
        self
    }

    /// Like `feed`, keeping the marks `advance` returns.
    fn feed_marks(&mut self, bytes: &[u8]) -> Vec<CommandMark> {
        advance(
            &mut self.processor,
            &mut self.term,
            &mut self.tagger,
            &mut self.scanner,
            bytes,
        )
    }

    fn prompt(&mut self) -> &mut Self {
        self.feed(A).feed(b"$ ").feed(B)
    }

    /// A prompt, `cmd` typed and run, its output, and its end.
    fn command(&mut self, cmd: &str, output: &str, exit: Option<i32>) -> &mut Self {
        self.prompt()
            .feed(cmd.as_bytes())
            .feed(b"\r\n")
            .feed(&c(Some(cmd)))
            .feed(output.as_bytes())
            .feed(&d(exit))
    }

    /// Like `feed`, at a given time (M11ab: the tagger stamps C and D with it).
    fn feed_at(&mut self, bytes: &[u8], now: Now) -> &mut Self {
        advance_at(
            &mut self.processor,
            &mut self.term,
            &mut self.tagger,
            &mut self.scanner,
            bytes,
            now,
        );
        self
    }

    /// `command`, its C at `start` and its D at `end`.
    fn command_at(
        &mut self,
        cmd: &str,
        output: &str,
        exit: Option<i32>,
        start: Now,
        end: Now,
    ) -> &mut Self {
        self.prompt()
            .feed(cmd.as_bytes())
            .feed(b"\r\n")
            .feed_at(&c(Some(cmd)), start)
            .feed(output.as_bytes())
            .feed_at(&d(exit), end)
    }

    fn blocks(&self) -> Vec<Block> {
        list(&self.term)
    }

    fn cursor(&self) -> Point {
        self.term.grid().cursor.point
    }
}

/// Every tag on column 0 of the active grid, top to bottom.
fn tags(term: &Term<VoidListener>) -> Vec<(Line, Tag)> {
    let grid = term.grid();
    let top = grid.topmost_line().0;
    let bottom = grid.bottommost_line().0;
    (top..=bottom)
        .filter_map(|l| {
            let link = grid[Line(l)][Column(0)].hyperlink()?;
            Some((Line(l), decode(&link)?))
        })
        .collect()
}

fn tag(state: BlockState, cmd: Option<&str>) -> Tag {
    Tag {
        id: "fuxx-block-7".into(),
        state,
        prompt_lines: 3,
        cmd_lines: Some(2),
        out_lines: Some(40),
        exit: Some(-1),
        cmd: cmd.map(String::from),
        truncated: false,
        t0: None,
        ms: None,
        input: None,
    }
}

#[test]
fn tag_round_trips() {
    for t in [
        tag(BlockState::Done, Some("ls -la")),
        tag(BlockState::Running, Some("a; b & c % é \n=?")),
        Tag {
            id: "fuxx-block-1".into(),
            state: BlockState::Prompt,
            prompt_lines: 0,
            cmd_lines: None,
            out_lines: None,
            exit: None,
            cmd: None,
            truncated: true,
            t0: None,
            ms: None,
            input: None,
        },
    ] {
        let link = encode(&t);
        let uri = link.uri();
        assert!(uri.starts_with(URI_PREFIX), "{uri}");
        assert!(
            uri.bytes().all(|b| (0x21..=0x7e).contains(&b) && b != b';'),
            "{uri}"
        );
        assert_eq!(link.id(), t.id);
        assert_eq!(decode(&link), Some(t));
    }
    // Not ours, or not this version.
    let other = Hyperlink::new(Some("x"), "https://example.com".into());
    assert_eq!(decode(&other), None);
    let v2 = Hyperlink::new(Some("x"), "fuxx-block:?v=2&s=done&p=0".into());
    assert_eq!(decode(&v2), None);
    let bad = Hyperlink::new(Some("x"), "fuxx-block:?v=1&s=gone&p=0".into());
    assert_eq!(decode(&bad), None);
    // A prompt count over the cap reads as the cap.
    let big = Hyperlink::new(Some("x"), "fuxx-block:?v=1&s=prompt&p=200".into());
    assert_eq!(decode(&big).map(|t| t.prompt_lines), Some(PROMPT_LINES_CAP));
}

#[test]
fn one_command_is_one_block() {
    let mut sh = Shell::new();
    sh.command("ls", "a\r\nb\r\n", Some(0)).prompt();
    let blocks = sh.blocks();
    assert_eq!(blocks.len(), 1, "{blocks:?}");
    let b = &blocks[0];
    assert_eq!(b.outcome, Outcome::Ok);
    assert_eq!(b.cmd.as_deref(), Some("ls"));
    assert_eq!(b.prompt_top, b.cmd_row);
    assert_eq!(b.cmd_row, Line(0));
    assert_eq!(b.output, Some((Line(1), Line(2))));
    assert!(b.id.starts_with("fuxx-block-"), "{}", b.id);
    assert_eq!(output_text(&sh.term, &b.id).as_deref(), Some("a\nb"));
    assert_eq!(output_text(&sh.term, "fuxx-block-nope"), None);
    assert_eq!(live_prompt(&sh.term), Some(Line(3)));
    assert_eq!(live_prompt(&sh.term), Some(sh.cursor().line));
}

#[test]
fn a_two_line_prompt_and_a_wrapped_command() {
    let mut sh = Shell::new();
    let cmd = "echo 0123456789abcdefghijklmno"; // 30 chars, wraps at 20 cols
    assert_eq!(cmd.len(), 30);
    sh.feed(A)
        .feed(b"dir\r\n$ ")
        .feed(B)
        .feed(cmd.as_bytes())
        .feed(b"\r\n")
        .feed(&c(Some("echo")))
        .feed(b"out\r\n")
        .feed(&d(Some(0)));
    let blocks = sh.blocks();
    assert_eq!(blocks.len(), 1, "{blocks:?}");
    let b = &blocks[0];
    assert_eq!(b.prompt_top, b.cmd_row - 1);
    assert_eq!(b.output.map(|o| o.0), Some(b.cmd_row + 2));
    assert_eq!(output_text(&sh.term, &b.id).as_deref(), Some("out"));
    let t = &tags(&sh.term)[0].1;
    assert_eq!(
        (t.prompt_lines, t.cmd_lines, t.out_lines),
        (1, Some(1), Some(1))
    );
    // The counts are logical lines: at any width the prompt is one line up and the output
    // starts just past the command's last row.
    for cols in [12, 50, 9] {
        sh.term.resize(TermDims { cols, rows: 6 });
        let b = &sh.blocks()[0];
        // "$ " + 30 chars = 32 cells of command.
        assert_eq!(b.prompt_top, b.cmd_row - 1, "{cols} cols");
        assert_eq!(
            b.output.map(|o| o.0),
            Some(b.cmd_row + (2 + cmd.len()).div_ceil(cols) as i32),
            "{cols} cols"
        );
        assert_eq!(
            output_text(&sh.term, &b.id).as_deref(),
            Some("out"),
            "{cols} cols"
        );
    }
}

#[test]
fn failed_and_unknown_exits() {
    let mut sh = Shell::new();
    sh.command("false", "\r\n", Some(2))
        .command("x", "y\r\n", None)
        .prompt()
        .feed(b"sleep\r\n")
        .feed(&c(Some("sleep")))
        .feed(b"x\r\ny");
    let blocks = sh.blocks();
    let outcomes: Vec<_> = blocks.iter().map(|b| b.outcome).collect();
    assert_eq!(
        outcomes,
        vec![Outcome::Failed(2), Outcome::Unknown, Outcome::Running]
    );
    let running = &blocks[2];
    assert_eq!(
        running.output,
        Some((running.cmd_row + 1, sh.cursor().line))
    );
    assert_eq!(output_text(&sh.term, &running.id).as_deref(), Some("x\ny"));
    // No live prompt while a command runs.
    assert_eq!(live_prompt(&sh.term), None);
}

#[test]
fn output_and_outcome_reads_the_block_as_it_is_now() {
    // A block dragged while it ran (M11aa Task 11) is read as it is when dropped.
    let mut sh = Shell::new();
    sh.prompt()
        .feed(b"make\r\n")
        .feed(&c(Some("make")))
        .feed(b"x\r\n");
    let id = sh.blocks()[0].id.clone();
    assert_eq!(
        output_and_outcome(&sh.term, &id),
        Some(("x".to_string(), Outcome::Running))
    );
    sh.feed(&d(Some(2))).prompt();
    assert_eq!(
        output_and_outcome(&sh.term, &id),
        Some(("x".to_string(), Outcome::Failed(2)))
    );
    assert_eq!(output_and_outcome(&sh.term, "fuxx-block-nope"), None);
}

#[test]
fn duplicate_marks_are_idempotent() {
    let mut sh = Shell::new();
    // Two integrations both marking the prompt, then a redraw of it.
    sh.feed(A).feed(A).feed(b"$ ").feed(B);
    let first = tags(&sh.term);
    sh.feed(B);
    assert_eq!(
        tags(&sh.term),
        first,
        "a second B re-tags the same row, same id"
    );
    assert_eq!(first.len(), 1);
    // A redraw overwrites column 0 (dropping the old tag) and re-marks it.
    sh.feed(b"\r").feed(A).feed(b"$ ").feed(B);
    let found = tags(&sh.term);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0, first[0].0);
    assert_eq!(found[0].1.state, BlockState::Prompt);
    let id = found[0].1.id.clone();
    // A second C only fills a missing command.
    sh.feed(b"ls\r\n").feed(&c(None));
    assert_eq!(tags(&sh.term)[0].1.cmd, None);
    sh.feed(&c(Some("ls")));
    assert_eq!(tags(&sh.term)[0].1.cmd.as_deref(), Some("ls"));
    sh.feed(&c(Some("other")));
    assert_eq!(tags(&sh.term)[0].1.cmd.as_deref(), Some("ls"));
    // A second D finds a done tag and is ignored.
    sh.feed(b"a\r\n").feed(&d(Some(0))).feed(&d(Some(1)));
    let blocks = sh.blocks();
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].id, id);
    assert_eq!(blocks[0].outcome, Outcome::Ok);
    assert_eq!(blocks[0].cmd.as_deref(), Some("ls"));
}

#[test]
fn tags_survive_reflow() {
    let mut sh = Shell::new();
    let long = "0123456789abcdefghijklmnopqrst"; // 30 chars
    sh.command("ls", &format!("a\r\n{long}\r\n"), Some(0))
        .prompt();
    let before = sh.blocks();
    assert_eq!(before.len(), 1);
    let id = before[0].id.clone();
    let text = output_text(&sh.term, &id);
    assert_eq!(text, Some(format!("a\n{long}")));
    for cols in [10, 40, 7, 20] {
        sh.term.resize(TermDims { cols, rows: 6 });
        let after = sh.blocks();
        assert_eq!(after.len(), 1, "{cols} cols: {after:?}");
        assert_eq!(after[0].id, id, "{cols} cols");
        assert_eq!(after[0].cmd.as_deref(), Some("ls"), "{cols} cols");
        assert_eq!(after[0].outcome, Outcome::Ok, "{cols} cols");
        assert_eq!(output_text(&sh.term, &id), text, "{cols} cols");
        assert!(live_prompt(&sh.term).is_some(), "{cols} cols");
    }
}

#[test]
fn an_evicted_tag_removes_only_its_block() {
    // 56 rows in all (50 of history + 6). Blocks 1 and 2 take rows 0–5 (tags on 0 and 3),
    // block 3's command row is row 6; with 53 lines of output and the next prompt, 61 rows
    // were written: rows 0–4 are evicted, block 2's last output line (row 5) is left as a
    // plain line at the top.
    let lines = |n: usize| (0..n).map(|i| format!("{i}\r\n")).collect::<String>();
    let mut sh = Shell::new();
    sh.command("one", "a\r\nb\r\n", Some(0))
        .command("two", "a\r\nb\r\n", Some(0))
        .command("seq", &lines(53), Some(0))
        .prompt();
    let blocks = sh.blocks();
    assert_eq!(blocks.len(), 1, "{blocks:?}");
    assert_eq!(blocks[0].cmd.as_deref(), Some("seq"));
    let top = sh.term.grid().topmost_line();
    assert_eq!(blocks[0].cmd_row, top + 1);
    assert_eq!(
        sh.term
            .bounds_to_string(Point::new(top, Column(0)), Point::new(top, Column(19))),
        "b"
    );
    let text = output_text(&sh.term, &blocks[0].id).unwrap();
    assert_eq!(text.lines().count(), 53);

    // 60 lines evict the third block's own tag too: nothing is left, nothing panics.
    let mut sh = Shell::new();
    sh.command("one", "a\r\nb\r\n", Some(0))
        .command("two", "a\r\nb\r\n", Some(0))
        .command("seq", &lines(60), Some(0))
        .prompt();
    assert!(sh.blocks().is_empty(), "{:?}", sh.blocks());
    assert!(live_prompt(&sh.term).is_some());
}

#[test]
fn an_evicted_first_tag_keeps_the_later_blocks() {
    // As above, with 50 lines: 58 rows written, rows 0–1 evicted: block 1's tag (row 0)
    // goes, blocks 2 (row 3) and 3 (row 6) stay.
    let lines = |n: usize| (0..n).map(|i| format!("{i}\r\n")).collect::<String>();
    let mut sh = Shell::new();
    sh.command("one", "a\r\nb\r\n", Some(0))
        .command("two", "a\r\nb\r\n", Some(0))
        .command("seq", &lines(50), Some(0))
        .prompt();
    let blocks = sh.blocks();
    let cmds: Vec<_> = blocks.iter().map(|b| b.cmd.as_deref()).collect();
    assert_eq!(cmds, vec![Some("two"), Some("seq")], "{blocks:?}");
    assert_eq!(
        output_text(&sh.term, &blocks[0].id).as_deref(),
        Some("a\nb")
    );
    assert_eq!(blocks[0].cmd_row, sh.term.grid().topmost_line() + 1);
}

/// zsh's PROMPT_SP after output without a final newline: the EOL mark, `cols - 1` spaces
/// (which soft-wrap the line), `\r`, a space, `\r`.
fn prompt_sp(cols: usize) -> Vec<u8> {
    format!("%{}\r \r", " ".repeat(cols - 1)).into_bytes()
}

#[test]
fn prompt_sp_does_not_join_the_next_prompt_to_the_output() {
    let mut sh = Shell::new();
    sh.prompt()
        .feed(b"printf abc\r\n")
        .feed(&c(Some("printf%20abc")))
        .feed(b"abc")
        .feed(&prompt_sp(20))
        .feed(&d(Some(0)))
        .prompt()
        .feed(b"ls\r\n")
        .feed(&c(Some("ls")))
        .feed(b"x\r\n")
        .feed(&prompt_sp(20))
        .feed(&d(Some(0)))
        .prompt();
    let check = |sh: &Shell, when: &str| {
        let blocks = sh.blocks();
        assert_eq!(blocks.len(), 2, "{when}: {blocks:?}");
        let (printf, ls) = (&blocks[0], &blocks[1]);
        assert_eq!(printf.cmd.as_deref(), Some("printf abc"), "{when}");
        assert_eq!(
            output_text(&sh.term, &printf.id).as_deref(),
            Some("abc%"),
            "{when}"
        );
        let (_, out_end) = printf.output.unwrap();
        assert!(out_end < ls.prompt_top, "{when}: {blocks:?}");
        // The ls command row is the prompt's row, below the printf output.
        assert_eq!(ls.cmd.as_deref(), Some("ls"), "{when}");
        assert_eq!(ls.prompt_top, ls.cmd_row, "{when}");
        assert_eq!(ls.cmd_row, out_end + 1, "{when}");
        let row = sh.term.bounds_to_string(
            Point::new(ls.cmd_row, Column(0)),
            Point::new(ls.cmd_row, sh.term.grid().last_column()),
        );
        assert_eq!(row.trim_end(), "$ ls", "{when}");
        assert_eq!(
            output_text(&sh.term, &ls.id).as_deref(),
            Some("x"),
            "{when}"
        );
        assert_eq!(live_prompt(&sh.term), Some(sh.cursor().line), "{when}");
    };
    check(&sh, "20 cols");
    // Reflow does not re-join them.
    for cols in [10, 40, 6, 20] {
        sh.term.resize(TermDims { cols, rows: 6 });
        check(&sh, &format!("{cols} cols"));
    }
}

#[test]
fn a_c_over_the_mark_cap_still_starts_output() {
    let mut sh = Shell::new();
    let long = "a".repeat(9 * 1024);
    sh.prompt().feed(b"x\r\n");
    assert!(sh.tagger.prompt_ready());
    sh.feed(&c(Some(&long)));
    assert!(!sh.tagger.prompt_ready());
    let t = &tags(&sh.term)[0].1;
    assert_eq!(t.state, BlockState::Running);
    assert_eq!(t.cmd, None);
    assert!(t.truncated);
    assert!(encode(t).uri().contains("&t=1"));
    let blocks = sh.blocks();
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].outcome, Outcome::Running);
    assert_eq!(blocks[0].cmd, None);
}

#[test]
fn a_storm_of_d_marks_after_a_miss_scans_nothing() {
    let mut sh = Shell::new();
    sh.command("ls", "a\r\n", Some(0));
    // The second D misses (the tag is done), and so do all after it.
    for _ in 0..1000 {
        sh.feed(&d(Some(1)));
    }
    assert_eq!(sh.blocks()[0].outcome, Outcome::Ok);
    // Proof the scan is skipped: a running tag written by hand above the cursor is not
    // finished by another D while the tagger stays Unknown after a miss…
    let (line, mut t) = tags(&sh.term)[0].clone();
    t.state = BlockState::Running;
    t.out_lines = None;
    t.exit = None;
    sh.term.grid_mut()[line][Column(0)].set_hyperlink(Some(encode(&t)));
    sh.feed(&d(Some(0)));
    assert_eq!(sh.blocks()[0].outcome, Outcome::Running);
    // …but a C (output of some command started) re-arms it.
    sh.feed(&c(None)).feed(&d(Some(0)));
    assert_eq!(sh.blocks()[0].outcome, Outcome::Ok);
    // A fresh tagger (a reattach) scans on its first D.
    let mut sh = Shell::new();
    sh.prompt().feed(b"ls\r\n").feed(&c(Some("ls")));
    sh.tagger = Tagger::new();
    sh.feed(&d(Some(0)));
    assert_eq!(sh.blocks()[0].outcome, Outcome::Ok);
}

#[test]
fn clears_keep_or_drop_tags() {
    let mut sh = Shell::new();
    sh.command("ls", "a\r\nb\r\n", Some(0)).prompt();
    sh.feed(b"\x1b[H\x1b[2J");
    let blocks = sh.blocks();
    assert_eq!(blocks.len(), 1, "ESC[2J keeps tags in scrollback");
    assert!(blocks[0].cmd_row < Line(0));
    sh.feed(b"\x1b[3J");
    assert!(sh.blocks().is_empty(), "ESC[3J drops them");
    assert!(tags(&sh.term).is_empty());
    sh.command("ls", "a\r\n", Some(0));
    assert_eq!(sh.blocks().len(), 1);
    sh.feed(b"\x1bc");
    assert!(sh.blocks().is_empty(), "ESC c drops them");
    assert!(tags(&sh.term).is_empty());
}

#[test]
fn counts_past_the_grid_are_clamped() {
    let mut sh = Shell::new();
    sh.command("ls", "a\r\nb\r\n", Some(0)).prompt();
    let (line, mut t) = tags(&sh.term)[0].clone();
    let last = Line(sh.term.screen_lines() as i32 - 1);
    t.out_lines = Some(999);
    sh.term.grid_mut()[line][Column(0)].set_hyperlink(Some(encode(&t)));
    let b = &sh.blocks()[0];
    // The next prompt's tag cuts it short; without it, the grid's bottom does.
    assert_eq!(b.output, Some((Line(1), Line(2))));
    let next = tags(&sh.term)[1].0;
    sh.term.grid_mut()[next][Column(0)].set_hyperlink(None);
    let b = &sh.blocks()[0];
    assert_eq!(b.output, Some((Line(1), last)));
    assert!(output_text(&sh.term, &b.id).is_some());
    // Output that would start past the grid: none; a prompt taller than the scrollback
    // starts at its top.
    t.cmd_lines = Some(999);
    t.prompt_lines = PROMPT_LINES_CAP;
    sh.term.grid_mut()[line][Column(0)].set_hyperlink(Some(encode(&t)));
    let b = &sh.blocks()[0];
    assert_eq!(b.output, None);
    assert_eq!(b.prompt_top, sh.term.grid().topmost_line());
    assert_eq!(output_text(&sh.term, &b.id).as_deref(), Some(""));
}

#[test]
fn advance_returns_the_command_marks() {
    let mut sh = Shell::new();
    let mut got = Vec::new();
    got.extend(sh.feed_marks(A));
    got.extend(sh.feed_marks(b"$ "));
    got.extend(sh.feed_marks(B));
    got.extend(sh.feed_marks(b"npm\r\n"));
    got.extend(sh.feed_marks(&c(Some("API_KEY=sk-123 npm run deploy --token abc"))));
    got.extend(sh.feed_marks(b"out\r\n"));
    got.extend(sh.feed_marks(&d(Some(0))));
    assert_eq!(
        got,
        vec![
            CommandMark::Prompt,
            CommandMark::Started {
                short: Some("npm run deploy".to_string())
            },
            CommandMark::Ended { exit: Some(0) },
        ]
    );
}

#[test]
fn a_mark_split_over_two_reads_is_returned_once() {
    let mut sh = Shell::new();
    let bytes = c(Some("cargo test"));
    let (a, b) = bytes.split_at(9);
    let mut got = sh.feed_marks(a);
    assert!(got.is_empty(), "{got:?}");
    got.extend(sh.feed_marks(b));
    assert_eq!(
        got,
        vec![CommandMark::Started {
            short: Some("cargo test".to_string())
        }]
    );
}

#[test]
fn marks_on_the_alt_screen_return_nothing() {
    let mut sh = Shell::new();
    assert!(sh.feed_marks(b"\x1b[?1049h").is_empty());
    assert!(sh.feed_marks(A).is_empty());
    assert!(sh.feed_marks(&c(Some("x"))).is_empty());
    assert!(sh.feed_marks(&d(Some(0))).is_empty());
    assert!(sh.term.mode().contains(TermMode::ALT_SCREEN));
}

#[test]
fn marks_inside_a_sync_update_return_nothing() {
    let mut sh = Shell::new();
    assert!(sh.feed_marks(b"\x1b[?2026h").is_empty());
    assert!(sh.feed_marks(A).is_empty());
    assert!(sh.feed_marks(&c(Some("x"))).is_empty());
    assert!(sh.processor.sync_bytes_count() > 0);
    // Once the update ends, marks count again.
    assert!(sh.feed_marks(b"\x1b[?2026l").is_empty());
    assert_eq!(sh.feed_marks(A), vec![CommandMark::Prompt]);
}

#[test]
fn an_overlong_command_starts_with_no_short_form() {
    let mut sh = Shell::new();
    let long = "x".repeat(CMD_CAP + 1);
    assert_eq!(
        sh.feed_marks(&c(Some(&long))),
        vec![CommandMark::Started { short: None }]
    );
}

#[test]
fn marks_on_the_alt_screen_are_ignored() {
    let mut sh = Shell::new();
    sh.feed(b"\x1b[?1049h");
    sh.command("x", "y\r\n", Some(0)).prompt();
    assert!(sh.term.mode().contains(TermMode::ALT_SCREEN));
    assert!(tags(&sh.term).is_empty());
    assert!(!sh.tagger.prompt_ready());
    sh.feed(b"\x1b[?1049l");
    assert!(tags(&sh.term).is_empty());
    assert!(sh.blocks().is_empty());

    // A running block whose program uses the alt screen still finishes on D.
    sh.prompt()
        .feed(b"vim\r\n")
        .feed(&c(Some("vim")))
        .feed(b"\x1b[?1049h");
    assert!(
        sh.blocks().is_empty(),
        "nothing listed while the alt screen is up"
    );
    assert_eq!(live_prompt(&sh.term), None);
    sh.feed(b"hello\r\n").feed(b"\x1b[?1049l").feed(&d(Some(0)));
    let blocks = sh.blocks();
    assert_eq!(blocks.len(), 1, "{blocks:?}");
    assert_eq!(blocks[0].outcome, Outcome::Ok);
    assert_eq!(blocks[0].cmd.as_deref(), Some("vim"));
}

#[test]
fn marks_inside_a_sync_update_are_ignored() {
    let mut sh = Shell::new();
    sh.feed(b"\x1b[?2026h").prompt();
    assert!(sh.processor.sync_bytes_count() > 0);
    assert!(tags(&sh.term).is_empty());
    sh.feed(b"\x1b[?2026l");
    assert_eq!(sh.processor.sync_bytes_count(), 0);
    assert!(tags(&sh.term).is_empty());
    assert!(!sh.tagger.prompt_ready());
    sh.feed(b"\r\n").prompt();
    assert_eq!(tags(&sh.term).len(), 1);
    assert!(sh.tagger.prompt_ready());
    // In one chunk: the sync part dropped, the rest tagged.
    let mut sh = Shell::new();
    let mut chunk = b"\x1b[?2026h".to_vec();
    chunk.extend_from_slice(A);
    chunk.extend_from_slice(b"$ ");
    chunk.extend_from_slice(B);
    chunk.extend_from_slice(b"\x1b[?2026l\r\n");
    chunk.extend_from_slice(A);
    chunk.extend_from_slice(b"$ ");
    chunk.extend_from_slice(B);
    sh.feed(&chunk);
    let found = tags(&sh.term);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0, Line(1));
}

#[test]
fn an_overlong_command_is_kept_without_text() {
    let mut sh = Shell::new();
    let long = "a".repeat(3000);
    sh.prompt().feed(b"x\r\n").feed(&c(Some(&long)));
    let t = &tags(&sh.term)[0].1;
    assert_eq!(t.state, BlockState::Running);
    assert_eq!(t.cmd, None);
    assert!(t.truncated);
    sh.feed(&d(Some(0)));
    let blocks = sh.blocks();
    assert_eq!(blocks[0].cmd, None);
    // Exactly at the cap is kept.
    let mut sh = Shell::new();
    let at_cap = "b".repeat(CMD_CAP);
    sh.prompt().feed(b"x\r\n").feed(&c(Some(&at_cap)));
    let t = &tags(&sh.term)[0].1;
    assert_eq!(t.cmd.as_deref(), Some(at_cap.as_str()));
    assert!(!t.truncated);
}

#[test]
fn empty_prompts_are_not_blocks() {
    let mut sh = Shell::new();
    sh.prompt().feed(b"\r\n").prompt();
    assert!(sh.blocks().is_empty());
    assert_eq!(tags(&sh.term).len(), 2);
    assert_eq!(live_prompt(&sh.term), Some(Line(1)));
}

/// A powerlevel10k two-line prompt: `\r\n` then cursor up (it makes room below), then the
/// two lines. `split` cuts the cursor-up between two reads.
fn p10k_prompt(sh: &mut Shell, split: bool) {
    sh.feed(A);
    if split {
        sh.feed(b"\r\n\x1b").feed(b"[A");
    } else {
        sh.feed(b"\r\n\x1b[A");
    }
    sh.feed(b"top\r\n> ").feed(B);
}

#[test]
fn a_cursor_up_in_the_prompt_cancels_a_line_feed() {
    for split in [false, true] {
        let mut sh = Shell::new();
        sh.command("ls", "a\r\nb\r\n", Some(0));
        p10k_prompt(&mut sh, split);
        sh.feed(b"pwd\r\n")
            .feed(&c(Some("pwd")))
            .feed(b"/x\r\n")
            .feed(&d(Some(0)));
        p10k_prompt(&mut sh, split);
        let blocks = sh.blocks();
        assert_eq!(blocks.len(), 2, "{blocks:?}");
        // The prompt is two lines: "top" and the command row; the row above it is the
        // output of the command before, not the prompt's.
        assert_eq!(blocks[1].prompt_top, blocks[1].cmd_row - 1, "{blocks:?}");
        assert_eq!(
            output_text(&sh.term, &blocks[0].id).as_deref(),
            Some("a\nb")
        );
        assert_eq!(output_text(&sh.term, &blocks[1].id).as_deref(), Some("/x"));
        assert_eq!(live_prompt(&sh.term), Some(sh.cursor().line - 1));
        // "$ " for `ls`, then the two p10k prompts.
        let counts: Vec<u8> = tags(&sh.term).iter().map(|(_, t)| t.prompt_lines).collect();
        assert_eq!(counts, [0, 1, 1]);
    }
    // A cursor up cancels only line feeds before it, and takes its count (`ESC [ 2 A`);
    // other sequences (colors, a private `?` one, cursor right) count nothing. Three
    // lines down, two up, one down: B is two rows below A.
    let mut sh = Shell::new();
    sh.feed(A)
        .feed(b"\x1b[A\x1b[1;31m1\r\n2\r\n3\r\n\x1b[2A\r\n\x1b[?25h\x1b[5C> ")
        .feed(B);
    assert_eq!(tags(&sh.term)[0].1.prompt_lines, 2);
    assert_eq!(sh.cursor().line, Line(2));
}

#[test]
fn the_tagger_knows_the_prompt() {
    let mut sh = Shell::new();
    assert!(!sh.tagger.prompt_ready());
    sh.feed(A).feed(b"$ ");
    assert!(!sh.tagger.prompt_ready());
    sh.feed(B);
    assert!(sh.tagger.prompt_ready());
    assert_eq!(sh.tagger.input_start(), Some(sh.cursor()));
    assert_eq!(
        sh.tagger.input_start(),
        Some(Point::new(Line(0), Column(2)))
    );
    sh.feed(b"ls\r\n").feed(&c(Some("ls")));
    assert!(!sh.tagger.prompt_ready());
    assert_eq!(sh.tagger.input_start(), None);
    sh.feed(&d(Some(0)));
    assert!(!sh.tagger.prompt_ready());
    // An Unknown tagger (e.g. after a reattach) still finishes a block it finds.
    let mut sh = Shell::new();
    sh.prompt()
        .feed(b"ls\r\n")
        .feed(&c(Some("ls")))
        .feed(b"a\r\n");
    sh.tagger = Tagger::new();
    sh.feed(&d(Some(0)));
    assert_eq!(sh.blocks()[0].outcome, Outcome::Ok);
}

#[test]
fn visible_rows_and_the_chosen_block() {
    use alacritty_terminal::grid::Scroll;
    let mut sh = Shell::new();
    let ten: String = (1..=10).map(|i| format!("{i}\r\n")).collect();
    sh.command("one", &ten, Some(0))
        .command("two", "x\r\n", Some(1))
        .command("three", "y\r\n", None)
        .prompt();
    // 16 rows on a 6-row screen: block 1's command row is Line(-10), above the view.
    let ids: Vec<String> = sh.blocks().into_iter().map(|b| b.id).collect();
    assert_eq!(ids.len(), 3);
    let names = ["one", "two", "three"];
    let view = |i: usize, outcome, prompt: (i32, i32), output, chosen| BlockView {
        id: ids[i].clone(),
        outcome,
        prompt,
        cmd_row: prompt.1,
        cmd: Some(names[i].to_string()),
        output,
        chosen,
    };
    let one = |chosen| view(0, Outcome::Ok, (-10, -10), Some((-9, 0)), chosen);
    let two = |shift: i32| {
        let o = Some((2 + shift, 2 + shift));
        view(1, Outcome::Failed(1), (1 + shift, 1 + shift), o, false)
    };
    let three = |shift: i32| {
        let o = Some((4 + shift, 4 + shift));
        view(2, Outcome::Unknown, (3 + shift, 3 + shift), o, false)
    };
    assert_eq!(
        visible(&sh.term, None),
        vec![two(0), three(0)],
        "block 1 is above the view"
    );
    assert_eq!(live_prompt(&sh.term), Some(Line(5)));
    assert_eq!(
        visible(&sh.term, Some(&ids[0])),
        vec![one(true), two(0), three(0)],
        "the chosen block is found in scrollback"
    );
    // An unknown id changes nothing.
    assert_eq!(
        visible(&sh.term, Some("fuxx-block-0")),
        vec![two(0), three(0)]
    );
    // Scrolled back 4: rows move down 4; block 3's tag is under the view (rows 0..=5),
    // within 8 rows: its prompt is there, its output (under the view) is not.
    sh.term.scroll_display(Scroll::Delta(4));
    let no_output = |v: BlockView| BlockView { output: None, ..v };
    assert_eq!(visible(&sh.term, None), vec![two(4), no_output(three(4))]);
    // Scrolled back 10: block 1's tag is the top row and its output runs past the view's
    // bottom (row 6 = "continues below"); block 3's tag is 8 rows under the view.
    sh.term.scroll_display(Scroll::Delta(6));
    let blocks = visible(&sh.term, None);
    let one_here = BlockView {
        prompt: (0, 0),
        cmd_row: 0,
        output: Some((1, 6)),
        ..one(false)
    };
    assert_eq!(
        blocks,
        vec![one_here, no_output(two(10)), no_output(three(10))]
    );
    // Nothing on the alternate screen.
    sh.term.scroll_display(Scroll::Bottom);
    sh.feed(b"\x1b[?1049h");
    assert_eq!(visible(&sh.term, None), vec![]);
    assert_eq!(visible(&sh.term, Some(&ids[0])), vec![]);
}

/// Each block's rows, top to bottom: no row belongs to two blocks.
fn assert_apart(blocks: &[Block]) {
    let extent = |b: &Block| (b.prompt_top, b.output.map_or(b.cmd_row, |(_, last)| last));
    for pair in blocks.windows(2) {
        let (a, b) = (extent(&pair[0]), extent(&pair[1]));
        assert!(a.0 <= a.1 && a.1 < b.0, "{a:?} overlaps {b:?}");
    }
}

/// A forged tag (program output with an OSC 8 link of ours) claiming a finished block
/// with 8 prompt lines and `o` lines of output, on a row reading `text`.
fn forged(id: &str, o: u32, text: &str) -> String {
    format!("\x1b]8;id={id};fuxx-block:?v=1&s=done&p=8&c=1&o={o}&x=0\x1b\\{text}\x1b]8;;\x1b\\\r\n")
}

#[test]
fn forged_tags_cut_blocks_short() {
    // A forged tag in a real command's output: each keeps to its own rows.
    let mut sh = Shell::new();
    let output = format!("a\r\n{}c\r\n", forged("x", 10_000, "b"));
    sh.command("ls", &output, Some(0)).prompt();
    let blocks = sh.blocks();
    assert_eq!(blocks.len(), 2, "{blocks:?}");
    assert_apart(&blocks);
    // The forged tag is the nearest to `ls`'s D, which is ignored on a finished tag, so
    // `ls` stays running and, like any stranded running block, leaves the next tag's
    // prompt (p=8, as far as the command row above) its rows.
    assert_eq!(blocks[0].outcome, Outcome::Running);
    assert_eq!(output_text(&sh.term, &blocks[0].id).as_deref(), Some(""));
    assert_eq!(output_text(&sh.term, "x").as_deref(), Some("c"));
    assert_eq!(
        blocks[1].prompt_top,
        blocks[0].cmd_row + 1,
        "p=8 stops at the block above"
    );
    let views = visible(&sh.term, None);
    assert_eq!(views.len(), 2);
    assert_eq!(views[0].output, None, "{views:?}");
    assert!(views[0].prompt.1 < views[1].prompt.0, "{views:?}");
}

#[test]
fn a_grid_of_forged_tags_is_cheap_and_apart() {
    use alacritty_terminal::grid::Scroll;
    use std::time::{Duration, Instant};
    let config = Config {
        scrolling_history: 10_000,
        ..term_config()
    };
    let mut term = Term::new(config, &TermDims { cols: 20, rows: 10 }, VoidListener);
    let bytes: String = (0..10_000)
        .map(|i| forged(&format!("f{i}"), 10_000, "X"))
        .collect();
    Processor::<StdSyncHandler>::new().advance(&mut term, bytes.as_bytes());
    let started = Instant::now();
    let blocks = list(&term);
    let took = started.elapsed();
    assert_eq!(blocks.len(), 10_000);
    assert_apart(&blocks);
    // Every block but the last ends at the next one's tag: no output.
    assert!(
        blocks[..9_999]
            .iter()
            .all(|b| b.output.is_none() && b.prompt_top == b.cmd_row)
    );
    // Each walk stops at the next tag: one pass over the grid, not one per block.
    assert!(took < Duration::from_secs(2), "list took {took:?}");
    // Scrolled to the top: the viewport and 8 rows under it, each block one row.
    term.scroll_display(Scroll::Top);
    let started = Instant::now();
    let views = visible(&term, None);
    let took = started.elapsed();
    assert_eq!(views.len(), 18);
    for (i, v) in views.iter().enumerate() {
        assert_eq!((v.prompt, v.output), ((i as i32, i as i32), None), "{v:?}");
    }
    assert!(took < Duration::from_millis(200), "visible took {took:?}");
}

#[test]
fn a_stranded_running_block_leaves_the_next_prompt_its_rows() {
    let mut sh = Shell::new();
    // `sleep` never reports its end (a bare A after it, as a recorded session replays),
    // then a command at a two-line prompt.
    sh.prompt()
        .feed(b"sleep\r\n")
        .feed(&c(Some("sleep")))
        .feed(b"x\r\n")
        .feed(A)
        .feed(b"dir\r\n$ ")
        .feed(B)
        .feed(b"ls\r\n")
        .feed(&c(Some("ls")))
        .feed(b"y\r\n")
        .feed(&d(Some(0)))
        .prompt();
    let blocks = sh.blocks();
    assert_eq!(blocks.len(), 2, "{blocks:?}");
    let (stranded, next) = (&blocks[0], &blocks[1]);
    assert_eq!(stranded.outcome, Outcome::Running);
    // The next block keeps its two prompt rows; the stranded output stops above them.
    assert_eq!(next.prompt_top, next.cmd_row - 1, "{blocks:?}");
    assert_eq!(
        stranded.output,
        Some((stranded.cmd_row + 1, next.prompt_top - 1)),
        "{blocks:?}"
    );
    assert_apart(&blocks);
    assert_eq!(output_text(&sh.term, &stranded.id).as_deref(), Some("x"));
    assert_eq!(output_text(&sh.term, &next.id).as_deref(), Some("y"));
    // The view reads them alike.
    let views = visible(&sh.term, None);
    assert_eq!(views.len(), 2, "{views:?}");
    assert_eq!(views[1].prompt.0, next.prompt_top.0, "{views:?}");
    assert_eq!(
        views[1].cmd_row, next.cmd_row.0,
        "the command row, under the prompt's"
    );
    assert_eq!(views[1].cmd.as_deref(), Some("ls"));
    assert_eq!(views[0].output.map(|o| o.1), Some(next.prompt_top.0 - 1));
    // Chosen while its command row is just above the view, it stops there too.
    sh.feed(b"\r\n");
    let views = visible(&sh.term, Some(&stranded.id));
    assert_eq!(views.len(), 2, "{views:?}");
    assert_eq!(views[0].prompt, (-1, -1), "{views:?}");
    assert_eq!(views[1].prompt.0, 1, "{views:?}");
    assert_eq!(views[0].output, Some((0, 0)), "{views:?}");
}

#[test]
fn a_d_right_after_an_a_is_ignored() {
    let mut sh = Shell::new();
    sh.prompt()
        .feed(b"sleep\r\n")
        .feed(&c(Some("sleep")))
        .feed(b"x\r\n");
    // A prompt start with no B or C, then D (a storm of such pairs scans nothing): not the
    // running command's end.
    for _ in 0..3 {
        sh.feed(A).feed(&d(Some(0)));
    }
    assert_eq!(sh.blocks()[0].outcome, Outcome::Running);
    // A D before the prompt starts (as zsh's precmd sends it) still ends it.
    let mut sh2 = Shell::new();
    sh2.prompt()
        .feed(b"sleep\r\n")
        .feed(&c(Some("sleep")))
        .feed(b"x\r\n")
        .feed(&d(Some(0)))
        .prompt();
    assert_eq!(sh2.blocks()[0].outcome, Outcome::Ok);
}

#[test]
fn the_tagger_knows_its_own_ids() {
    let mut sh = Shell::new();
    sh.command("ls", "a\r\n", Some(0))
        .feed(forged("fuxx-block-42", 1, "b").as_bytes())
        .prompt();
    let blocks = sh.blocks();
    assert_eq!(blocks.len(), 2, "{blocks:?}");
    let (real, fake) = (&blocks[0].id, &blocks[1].id);
    assert_eq!(fake, "fuxx-block-42");
    // The real block is this tagger's; the forged one, though it reads like ours, isn't.
    assert!(sh.tagger.issued(real), "{real}");
    assert!(!sh.tagger.issued(fake));
    // Nor any other id it never wrote: the next one, an unprefixed or padded one.
    let n: u64 = real.strip_prefix(ID_PREFIX).unwrap().parse().unwrap();
    for other in [
        format!("{ID_PREFIX}{}", n.wrapping_add(100)),
        format!("{ID_PREFIX}0{n}"),
        format!("{ID_PREFIX}+{n}"),
        n.to_string(),
        String::new(),
    ] {
        assert!(!sh.tagger.issued(&other), "{other}");
    }
    // The live prompt's id was written too.
    let live = tags(&sh.term).last().unwrap().1.id.clone();
    assert!(sh.tagger.issued(&live));
    // After a reattach (a fresh tagger over the same screen), none of the older blocks is.
    sh.tagger = Tagger::new();
    assert!(!sh.tagger.issued(real));
    assert!(!sh.tagger.issued(&live));
    // A command typed at the restored prompt keeps that prompt's tag and id (a scan's id
    // is kept), so it isn't this run's either; the next prompt's block is.
    sh.feed(b"pwd\r\n")
        .feed(&c(Some("pwd")))
        .feed(b"/\r\n")
        .feed(&d(Some(0)));
    let at_restored = sh.blocks().last().unwrap().clone();
    assert_eq!(at_restored.id, live);
    assert!(!sh.tagger.issued(&at_restored.id));
    sh.command("date", "now\r\n", Some(0)).prompt();
    let newest = sh.blocks().last().unwrap().clone();
    assert_eq!(newest.cmd.as_deref(), Some("date"));
    assert!(sh.tagger.issued(&newest.id), "{newest:?}");
}

#[test]
fn two_taggers_get_unrelated_ranges() {
    // Each tagger's ids start at a random number (a std `RandomState` hash of the clock),
    // not at the clock itself, which a local process can learn (the shell's start time)
    // and macOS keeps to the microsecond. Two made back to back (well inside one
    // microsecond) are as far apart as random numbers: more than 2^32 either way, which
    // two clock seeds never are (they differ by the time between them, here under 1 ms).
    let (a, b) = (Tagger::new(), Tagger::new());
    let apart = a
        .first_id
        .wrapping_sub(b.first_id)
        .min(b.first_id.wrapping_sub(a.first_id));
    assert!(apart > 1 << 32, "{:#x} and {:#x}", a.first_id, b.first_id);
    // Each still issues its own range: its first id is its, not the other's.
    let (mut a, b) = (a, b);
    let id = a.fresh_id();
    assert!(a.issued(&id) && !b.issued(&id), "{id}");
}

/// M11ab: a start (`unix` 1,795,000,000) and an end 3.2 s later.
fn start_and_end() -> (Now, Now) {
    let at = std::time::Instant::now();
    (
        Now {
            unix: 1_795_000_000,
            at,
        },
        Now {
            unix: 1_795_000_003,
            at: at + std::time::Duration::from_millis(3_200),
        },
    )
}

fn done_tag(term: &Term<VoidListener>) -> Tag {
    tags(term)
        .into_iter()
        .map(|(_, t)| t)
        .find(|t| t.state == BlockState::Done)
        .expect("a done tag")
}

#[test]
fn a_finished_command_carries_its_start_and_duration() {
    let (start, end) = start_and_end();
    let mut sh = Shell::new();
    sh.command_at("make", "ok\r\n", Some(0), start, end);
    let done = done_tag(&sh.term);
    assert_eq!(done.t0, Some(1_795_000_000));
    assert_eq!(done.ms, Some(3_200));
    let block = &sh.blocks()[0];
    assert_eq!((block.t0, block.ms), (Some(1_795_000_000), Some(3_200)));
}

#[test]
fn times_round_trip_and_an_old_tag_has_none() {
    let t = Tag {
        t0: Some(1_795_000_000),
        ms: Some(3_200),
        ..tag(BlockState::Done, Some("ls"))
    };
    assert_eq!(decode(&encode(&t)), Some(t));
    let old = Hyperlink::new(
        Some("fuxx-block-1"),
        "fuxx-block:?v=1&s=done&p=0&x=0".into(),
    );
    let old = decode(&old).expect("an older tag reads");
    assert_eq!((old.t0, old.ms), (None, None));
    let bad = Hyperlink::new(
        Some("fuxx-block-1"),
        "fuxx-block:?v=1&s=done&p=0&t0=abc".into(),
    );
    assert_eq!(
        decode(&bad),
        None,
        "a bad t0 rejects the tag, as a bad o does"
    );
}

#[test]
fn times_survive_the_snapshot() {
    let (start, end) = start_and_end();
    let mut sh = Shell::new();
    sh.command_at("make", "ok\r\n", Some(0), start, end)
        .prompt();
    let bytes = crate::vt_snapshot::encode(&mut sh.term);
    let config = Config {
        scrolling_history: 50,
        ..term_config()
    };
    let mut fresh = Term::new(config, &TermDims { cols: 20, rows: 6 }, VoidListener);
    Processor::<StdSyncHandler>::new().advance(&mut fresh, &bytes);
    let done = done_tag(&fresh);
    assert_eq!((done.t0, done.ms), (Some(1_795_000_000), Some(3_200)));
}

#[test]
fn a_reattached_tagger_gives_no_duration() {
    let (start, end) = start_and_end();
    let mut sh = Shell::new();
    sh.prompt()
        .feed(b"make")
        .feed(b"\r\n")
        .feed_at(&c(Some("make")), start)
        .feed(b"ok\r\n");
    // A reattach: a fresh tagger (no start instant) sees the D.
    sh.tagger = Tagger::new();
    sh.feed_at(&d(Some(0)), end);
    let done = done_tag(&sh.term);
    assert_eq!(done.t0, Some(1_795_000_000), "the start is kept");
    assert_eq!(done.ms, None, "no duration without the start instant");
}

/// A prompt that fills its row to the last column (your powerlevel10k prompt in a long
/// folder, 2026-11-22): the cursor waits at the margin with the wrap pending, and zsh's
/// typing starts on the next row at column 0, as its right-hand prompt does. Typing
/// starts there, not at the margin.
#[test]
fn a_prompt_filling_its_row_starts_the_typing_on_the_next() {
    for lead in [0, 5] {
        let mut sh = Shell::new();
        for _ in 0..lead {
            sh.feed(b"x\r\n");
        }
        // 20 cells: the whole row. Then zsh moves on: a space and a carriage return.
        sh.feed(A)
            .feed(b"0123456789abcdefghi>")
            .feed(B)
            .feed(b" \r");
        let cursor = sh.term.grid().cursor.point;
        assert_eq!(cursor.column, Column(0), "lead {lead}");
        assert_eq!(
            sh.tagger.input_start(),
            Some(cursor),
            "lead {lead}: the typing starts where the cursor is"
        );
        let Some(Segment::Prompt { row, input, .. }) = segments(&sh.term).pop() else {
            panic!("lead {lead}: no prompt segment");
        };
        assert_eq!(input, Some((row + 1i32, 0)), "lead {lead}");
        assert_eq!(row + 1i32, cursor.line, "lead {lead}");
    }
}

#[test]
fn segments_keep_empty_prompts() {
    let mut sh = Shell::new();
    sh.command("ls", "a\r\n", Some(0));
    // An empty Return: A, B, then a new A (no C).
    sh.prompt().feed(b"\r\n");
    sh.command("npm test", "FAIL\r\n", Some(1)).prompt();
    let kinds: Vec<String> = segments(&sh.term)
        .into_iter()
        .map(|s| match s {
            Segment::Prompt { .. } => "prompt".to_string(),
            Segment::Command(b) => b.cmd.unwrap_or_default(),
        })
        .collect();
    assert_eq!(kinds, ["ls", "prompt", "npm test", "prompt"]);
}

/// Rework review #1/#2: the prompt's tag keeps where the typing starts, as rows below the
/// tag and a column, so it moves with the text (a wrapped prompt: one row below).
#[test]
fn the_prompt_tag_keeps_where_the_typing_starts() {
    let mut sh = Shell::new();
    sh.feed(A).feed(b"$ ").feed(B);
    let (row, tag) = tags(&sh.term).pop().expect("the prompt's tag");
    assert_eq!(tag.input, Some((0, 2)));
    // A prompt longer than the 20 columns: B on the wrapped row.
    sh.feed(b"\r\n")
        .feed(A)
        .feed(b"~/a/long/folder/name ")
        .feed(B);
    let (_, tag) = tags(&sh.term).pop().expect("the wrapped prompt's tag");
    assert_eq!(tag.input, Some((1, 1)));
    let segs = segments(&sh.term);
    let Some(Segment::Prompt { input, row: r, .. }) = segs.last() else {
        panic!("a prompt last")
    };
    assert_eq!(*input, Some((*r + 1i32, 1)));
    let _ = row;
}
