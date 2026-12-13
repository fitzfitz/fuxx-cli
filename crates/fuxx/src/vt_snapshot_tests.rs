use super::*;
use crate::term_dims::TermDims;
use crate::terminal::term_config;
use alacritty_terminal::event::VoidListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::vte::ansi::{Color, Processor, StdSyncHandler};

/// One cell, with everything `Cell` carries flattened (so `extra: None` and an empty
/// `extra` compare equal).
#[derive(Debug, PartialEq)]
struct CellView {
    c: char,
    fg: Color,
    bg: Color,
    flags: Flags,
    zerowidth: Vec<char>,
    underline: Option<Color>,
    link: Option<(String, String)>,
}

fn view(cell: &Cell) -> CellView {
    CellView {
        c: cell.c,
        fg: cell.fg,
        bg: cell.bg,
        flags: cell.flags,
        zerowidth: cell.zerowidth().map(<[char]>::to_vec).unwrap_or_default(),
        underline: cell.underline_color(),
        link: cell
            .hyperlink()
            .map(|l| (l.id().to_owned(), l.uri().to_owned())),
    }
}

/// Everything a round trip must preserve that alacritty lets us read.
#[derive(Debug, PartialEq)]
struct State {
    size: (usize, usize),
    history: usize,
    lines: Vec<Vec<CellView>>,
    cursor: Point,
    pending_wrap: bool,
    pen: CellView,
    saved_cursor: Point,
    saved_pen: CellView,
    mode: TermMode,
    cursor_style: CursorStyle,
}

fn state(term: &Term<VoidListener>) -> State {
    let grid = term.grid();
    let lines = (grid.topmost_line().0..=grid.bottommost_line().0)
        .map(|l| {
            let row = &grid[Line(l)];
            (0..grid.columns()).map(|c| view(&row[Column(c)])).collect()
        })
        .collect();
    State {
        size: (grid.columns(), grid.screen_lines()),
        history: grid.history_size(),
        lines,
        cursor: grid.cursor.point,
        pending_wrap: grid.cursor.input_needs_wrap,
        pen: view(&grid.cursor.template),
        saved_cursor: grid.saved_cursor.point,
        saved_pen: view(&grid.saved_cursor.template),
        mode: *term.mode(),
        cursor_style: term.cursor_style(),
    }
}

/// Line-by-line first, so a failure names the line instead of dumping the whole grid.
fn assert_same(a: &State, b: &State) {
    assert_eq!(a.size, b.size, "size");
    assert_eq!(a.history, b.history, "history size");
    for (i, (la, lb)) in a.lines.iter().zip(&b.lines).enumerate() {
        let line = i as i64 - a.history as i64;
        assert_eq!(la, lb, "line {line} differs");
    }
    assert_eq!(a, b);
}

/// A Term as fuxx makes them (the daemon's and the window's): its default cursor style is
/// the marker.
fn term(cols: usize, rows: usize) -> Term<VoidListener> {
    Term::new(term_config(), &TermDims { cols, rows }, VoidListener)
}

fn feed(term: &mut Term<VoidListener>, bytes: &[u8]) {
    let mut processor: Processor<StdSyncHandler> = Processor::new();
    processor.advance(term, bytes);
}

/// Feed `bytes` into Term A, encode A, feed that into a fresh Term B, and check A == B.
/// Also checks that encoding left A unchanged.
fn round_trip(bytes: &[u8], cols: usize, rows: usize) -> (Term<VoidListener>, Term<VoidListener>) {
    let mut a = term(cols, rows);
    feed(&mut a, bytes);
    let before = state(&a);
    let snapshot = encode(&mut a);
    assert_same(&before, &state(&a));
    let mut b = term(cols, rows);
    feed(&mut b, &snapshot);
    assert_same(&state(&a), &state(&b));
    (a, b)
}

#[test]
fn the_marker_restores_to_the_marker() {
    // No program has chosen a shape: nothing is written, and the rebuilt Term has the
    // marker from its own config.
    let (a, b) = round_trip(b"$ ", 20, 4);
    assert_eq!(a.cursor_style(), CURSOR_UNSET);
    assert_eq!(b.cursor_style(), CURSOR_UNSET);
    let mut fresh = term(20, 4);
    let snapshot = encode(&mut fresh);
    assert!(
        !snapshot.windows(2).any(|w| w == b" q"),
        "the marker writes no DECSCUSR: {snapshot:?}"
    );
}

#[test]
fn a_programs_cursor_style_restores_as_it_was() {
    use alacritty_terminal::vte::ansi::CursorShape;
    // A steady block was alacritty's own default, so it used to be left out; it is a
    // program's choice now, and must come back as one rather than as the marker.
    for (bytes, shape, blinking) in [
        ("\x1b[2 q", CursorShape::Block, false),
        ("\x1b[1 q", CursorShape::Block, true),
        ("\x1b[4 q", CursorShape::Underline, false),
        ("\x1b[5 q", CursorShape::Beam, true),
    ] {
        let (_, b) = round_trip(bytes.as_bytes(), 20, 4);
        assert_eq!(
            b.cursor_style(),
            CursorStyle { shape, blinking },
            "{bytes:?}"
        );
    }
    // `ESC [ ? 12 l` (part of xterm's "cursor normal", sent by curses programs as they
    // leave) stops the marker blinking without choosing a shape: still the marker's
    // shape, steady.
    let (_, b) = round_trip(b"\x1b[?12l", 20, 4);
    assert_eq!(
        b.cursor_style(),
        CursorStyle {
            shape: CursorShape::HollowBlock,
            blinking: false
        }
    );
}

#[test]
fn plain_coloured_text() {
    let bytes = concat!(
        "plain \x1b[31mred\x1b[0m \x1b[1;4;38;5;208mbold-ul-208\x1b[0m\r\n",
        "a\tb \x1b[48;2;10;20;30mrgb bg\x1b[0m \x1b[92;101mbright\x1b[0m\r\n",
        "\x1b[3;9;2mitalic strike dim\x1b[7;8m inv-hid\x1b[0m\r\n",
        "\x1b[4:3;58;2;255;0;0mcurl\x1b[4:2;58;5;9m dbl\x1b[0m \x1b[38;5;1mindexed1\x1b[0m\r\n",
        "\x1b[44m\x1b[Kerased with blue\x1b[0m\r\n",
        "\x1b[35;1mthis line is exactly forty columns wide!", // pending wrap, pen left magenta+bold
    );
    let (a, _) = round_trip(bytes.as_bytes(), 40, 8);
    assert!(a.grid().cursor.input_needs_wrap);
}

#[test]
fn wrapped_line_reflows_like_the_original() {
    // A wrapped line in the history, then a red line wrapped back on screen (no scroll in A;
    // rebuilding it scrolls B with a red pen, which must not tint the unwritten cells).
    let bytes = concat!(
        "0123456789abcdefghijKLMNO\r\nnext line\r\nmore\r\nlines\r\n",
        "\x1b[2;1H\x1b[41mred wraps around\x1b[0m!\x1b[K",
    );
    let (mut a, mut b) = round_trip(bytes.as_bytes(), 10, 4);
    assert!(
        a.grid()[Line(-3)][Column(9)]
            .flags
            .contains(Flags::WRAPLINE)
    );
    assert!(a.grid()[Line(1)][Column(9)].flags.contains(Flags::WRAPLINE));
    for cols in [6, 10, 4, 13] {
        a.resize(TermDims { cols, rows: 4 });
        b.resize(TermDims { cols, rows: 4 });
        assert_same(&state(&a), &state(&b));
    }
}

#[test]
fn wide_and_combining_characters() {
    let bytes = concat!(
        "漢字テスト\r\n",
        "e\u{301}a\u{308} 👍🏽 ❤\u{fe0f}\r\n",
        "1234567漢wraps\r\n", // the wide char does not fit: leading spacer, then wrap
        "abcdef字",           // ends on a wide char at the last two columns: pending wrap
    );
    let (a, _) = round_trip(bytes.as_bytes(), 8, 6);
    let row = &a.grid()[Line(3)]; // the first line wraps too
    assert!(
        row[Column(7)]
            .flags
            .contains(Flags::LEADING_WIDE_CHAR_SPACER)
    );
    assert!(a.grid().cursor.input_needs_wrap);
}

#[test]
fn alt_screen_with_primary_underneath() {
    let mut bytes = String::new();
    for i in 0..8 {
        bytes.push_str(&format!("\x1b[3{}mprimary {i}\x1b[0m\r\n", i % 8));
    }
    bytes.push_str("$ vim");
    bytes.push_str("\x1b[?1049h\x1b[H\x1b[44malt screen\x1b[0m\r\n~\r\n~ \x1b[1mstatus\x1b[2;3H");
    let (mut a, mut b) = round_trip(bytes.as_bytes(), 20, 4);
    assert!(a.mode().contains(TermMode::ALT_SCREEN));
    // Leaving the alt screen shows the primary screen and its history, in both.
    feed(&mut a, b"\x1b[?1049l");
    feed(&mut b, b"\x1b[?1049l");
    assert!(a.grid().history_size() > 0);
    assert_same(&state(&a), &state(&b));
}

#[test]
fn scroll_region_set() {
    // A region over rows 2-4; text scrolls inside it. The cells and cursor round-trip; the
    // region itself is private in alacritty (see the module docs).
    let bytes =
        b"header\x1b[2;4r\x1b[2;1Hone\r\ntwo\r\nthree\r\nfour\r\nfive\x1b[6;1Hfooter\x1b[3;2H";
    round_trip(bytes, 20, 6);
}

#[test]
fn bracketed_paste_app_cursor_and_mouse_modes() {
    let bytes = concat!(
        "\x1b[?2004h\x1b[?1h\x1b[?1002h\x1b[?1006h\x1b[?1004h\x1b=", // paste, DECCKM, mouse, focus, keypad
        "\x1b[?25l\x1b[5 q\x1b[20h",                                 // hidden beam cursor, LNM
        "\x1b[3;5H\x1b[32m\x1b7\x1b[0m\x1b[1;1H",                    // a saved cursor with a pen
        "prompt> \x1b[?7l\x1b[4h",                                   // no autowrap, insert mode
    );
    let (a, _) = round_trip(bytes.as_bytes(), 20, 5);
    let mode = *a.mode();
    assert!(mode.contains(TermMode::BRACKETED_PASTE | TermMode::APP_CURSOR));
    assert!(mode.contains(TermMode::MOUSE_DRAG | TermMode::SGR_MOUSE | TermMode::INSERT));
    assert!(!mode.contains(TermMode::LINE_WRAP | TermMode::SHOW_CURSOR));
}

#[test]
fn an_osc8_link() {
    let bytes = concat!(
        "see \x1b]8;id=doc;https://example.com/a;b\x1b\\the docs\x1b]8;;\x1b\\ and ",
        "\x1b]8;;https://x.y/z\x1b\\an auto-id link\x1b]8;;\x1b\\ end\r\n",
        "\x1b]8;;https://still.open\x1b\\open", // left open: the pen carries it
    );
    let (a, _) = round_trip(bytes.as_bytes(), 30, 4);
    assert!(a.grid()[Line(0)][Column(4)].hyperlink().is_some());
}

#[test]
fn a_long_history() {
    let mut bytes = String::new();
    for i in 0..500 {
        bytes.push_str(&format!(
            "line {i} \x1b[3{0}mcolour {i}\x1b[4{0}m!\x1b[0m\r\n",
            i % 8
        ));
    }
    let (a, _) = round_trip(bytes.as_bytes(), 30, 24);
    assert_eq!(a.grid().history_size(), 500 - 23);
}

#[test]
fn history_can_be_capped() {
    let mut a = term(30, 4);
    let mut bytes = String::new();
    for i in 0..50 {
        bytes.push_str(&format!("\x1b[3{}mline {i}\r\n", i % 8));
    }
    bytes.push_str("\x1b[?1049halt");
    feed(&mut a, bytes.as_bytes());
    let before = state(&a);
    let capped = encode_with_history(&mut a, 10);
    assert_same(&before, &state(&a));
    let mut b = term(30, 4);
    feed(&mut b, &capped);
    b.swap_alt(); // the primary screen, under the alt one
    a.swap_alt();
    assert_eq!(b.grid().history_size(), 10);
    let (sa, sb) = (state(&a), state(&b));
    assert_eq!(
        sa.lines[sa.lines.len() - 14..],
        sb.lines[..],
        "newest lines kept"
    );
    assert_eq!(encode_with_history(&mut a, usize::MAX), encode(&mut a));
}

#[test]
fn history_lines_counts_the_primary_screen_under_the_alt_one() {
    let mut a = term(30, 4);
    let lines: String = (0..50).map(|i| format!("line {i}\r\n")).collect();
    feed(&mut a, lines.as_bytes());
    assert_eq!(history_lines(&mut a), 47);
    feed(&mut a, b"\x1b[?1049halt");
    let before = state(&a);
    assert_eq!(history_lines(&mut a), 47);
    assert_same(&before, &state(&a));
}

#[test]
fn a_claude_code_redraw() {
    // Synthesised from what Claude Code (Ink) writes: bracketed paste on, hidden cursor,
    // erase-line + cursor-up redraws of the spinner and input box, truecolor SGR.
    let bytes = concat!(
        "\x1b[?2004h\x1b[?25l",
        "\x1b[38;2;215;119;87m✻\x1b[39m \x1b[1mWelcome to Claude Code!\x1b[22m\r\n\r\n",
        "\x1b[38;2;153;153;153m> \x1b[39mfix the failing test\r\n\r\n",
        "\x1b[38;2;215;119;87m● \x1b[39mI'll look at the test first.\r\n",
        "\x1b[38;2;215;119;87m✢ \x1b[39mThinking… \x1b[2m(3s · esc to interrupt)\x1b[22m\r\n",
        "\x1b[38;2;102;102;102m╭──────────────────────────────╮\x1b[39m\r\n",
        "\x1b[38;2;102;102;102m│\x1b[39m > \x1b[7m \x1b[27m                          \x1b[38;2;102;102;102m│\x1b[39m\r\n",
        "\x1b[38;2;102;102;102m╰──────────────────────────────╯\x1b[39m\r\n",
        "  \x1b[2m? for shortcuts\x1b[22m",
        // Redraw: up four lines, erase each, write the new spinner frame and box.
        "\x1b[2K\x1b[1A\x1b[2K\x1b[1A\x1b[2K\x1b[1A\x1b[2K\x1b[1A\x1b[2K\x1b[G",
        "\x1b[38;2;215;119;87m✳ \x1b[39mThinking… \x1b[2m(4s · esc to interrupt)\x1b[22m\r\n",
        "\x1b[38;2;102;102;102m╭──────────────────────────────╮\x1b[39m\r\n",
        "\x1b[38;2;102;102;102m│\x1b[39m > \x1b[7m \x1b[27m                          \x1b[38;2;102;102;102m│\x1b[39m\r\n",
        "\x1b[38;2;102;102;102m╰──────────────────────────────╯\x1b[39m\r\n",
        "  \x1b[2m? for shortcuts\x1b[22m\x1b[3A\x1b[6G",
    );
    round_trip(bytes.as_bytes(), 40, 12);
}

#[test]
fn the_alt_screen_does_not_inherit_the_primary_pen() {
    // `?1049h` copies the primary cursor's pen, and the alt grid is cleared with its
    // background; the snapshot must not leave the alt screen blue.
    round_trip(b"hello\x1b[44m\x1b[?1049h\x1b[0m\x1b[2J\x1b[Hvim", 20, 4);
}

#[test]
fn a_wrap_into_an_emptied_row_keeps_its_wrapline() {
    // Row 0 wraps into row 1, whose only character is then erased.
    let (a, _) = round_trip(b"0123456789x\x1b[1D\x1b[K\x1b[3;1Hz", 10, 4);
    assert!(a.grid()[Line(0)][Column(9)].flags.contains(Flags::WRAPLINE));
}

/// `bytes` fed through `blocks::advance`, as a shell with OSC 133 marks would be shown.
fn tagged(term: &mut Term<VoidListener>, bytes: &[u8]) {
    let _ = crate::blocks::advance(
        &mut Processor::new(),
        term,
        &mut crate::blocks::Tagger::new(),
        &mut crate::shell_marks::MarkScanner::new(),
        bytes,
    );
}

#[test]
fn snapshot_round_trip_keeps_blocks() {
    use crate::blocks::{Outcome, Tagger, list, live_prompt, output_text};
    use crate::shell_marks::MarkScanner;
    const A: &str = "\x1b]133;A\x07";
    const B: &str = "\x1b]133;B\x07";
    // Two blocks (one with output in scrollback) and the live prompt.
    let out: String = (1..=12).map(|i| format!("l{i}\r\n")).collect();
    let script = format!(
        "{A}$ {B}ls\r\n\x1b]133;C;cmdline_url=ls\x07{out}\x1b]133;D;0\x07\
             {A}$ {B}false\r\n\x1b]133;C;cmdline_url=false\x07\x1b]133;D;1\x07{A}$ {B}"
    );
    let mut a = term(30, 8);
    tagged(&mut a, script.as_bytes());
    let snapshot = encode(&mut a);
    let mut b = term(30, 8);
    feed(&mut b, &snapshot);
    assert_same(&state(&a), &state(&b));
    let blocks = list(&a);
    assert_eq!(blocks.len(), 2, "{blocks:?}");
    assert_eq!(blocks[0].outcome, Outcome::Ok);
    assert_eq!(blocks[1].outcome, Outcome::Failed(1));
    assert!(blocks[0].cmd_row.0 < 0, "the first block is in scrollback");
    assert_eq!(list(&b), blocks);
    assert!(live_prompt(&a).is_some());
    assert_eq!(live_prompt(&b), live_prompt(&a));
    let text = output_text(&a, &blocks[0].id);
    assert_eq!(
        text.as_deref(),
        Some(out.trim_end().replace("\r\n", "\n").as_str())
    );
    assert_eq!(output_text(&b, &blocks[0].id), text);
    assert_eq!(output_text(&b, &blocks[1].id).as_deref(), Some(""));

    // Encoded mid-command: the rebuilt Term's own (fresh) tagger finishes the block.
    let mut a = term(30, 8);
    tagged(
        &mut a,
        format!("{A}$ {B}make\r\n\x1b]133;C;cmdline_url=make\x07half\r\n").as_bytes(),
    );
    let snapshot = encode(&mut a);
    let mut b = term(30, 8);
    let mut processor: Processor<StdSyncHandler> = Processor::new();
    processor.advance(&mut b, &snapshot);
    assert_eq!(list(&b)[0].outcome, Outcome::Running);
    let _ = crate::blocks::advance(
        &mut processor,
        &mut b,
        &mut Tagger::new(),
        &mut MarkScanner::new(),
        b"rest\r\n\x1b]133;D;0\x07",
    );
    let blocks = list(&b);
    assert_eq!(blocks.len(), 1, "{blocks:?}");
    assert_eq!(blocks[0].outcome, Outcome::Ok);
    assert_eq!(blocks[0].cmd.as_deref(), Some("make"));
    assert_eq!(
        output_text(&b, &blocks[0].id).as_deref(),
        Some("half\nrest")
    );
}

/// Arch 2b pin: `encode`'s bytes (as hex) for a fixed screen with colours, a title and a
/// cursor position, so reattaching to a daemon session shows the same screen after the move.
#[test]
fn vt_snapshot_bytes_are_unchanged() {
    let mut t = term(20, 4);
    feed(
        &mut t,
        b"\x1b]2;pinned title\x07\x1b[1;31mred\x1b[0m \x1b[44mon blue\x1b[0m\r\n\x1b[38;5;208m256\x1b[0m \x1b[38;2;1;2;3mrgb\x1b[0m\x1b[3;5H",
    );
    let bytes = encode(&mut t);
    let out: Vec<String> = bytes
        .chunks(32)
        .map(|row| row.iter().map(|b| format!("{b:02x}")).collect::<String>())
        .collect();
    insta::with_settings!({ prepend_module_to_snapshot => false }, {
        insta::assert_snapshot!("vt_snapshot_bytes", out.join("\n"));
    });
}
