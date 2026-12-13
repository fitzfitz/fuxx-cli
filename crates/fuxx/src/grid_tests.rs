use super::*;
use alacritty_terminal::grid::Scroll;
use alacritty_terminal::index::Side;
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::Config;

fn term_with(bytes: &[u8]) -> Term<VoidListener> {
    let mut term = Term::new(
        Config::default(),
        &TermDims { cols: 10, rows: 3 },
        VoidListener,
    );
    let mut processor: Processor<StdSyncHandler> = Processor::new();
    processor.advance(&mut term, bytes);
    term
}

fn term(cols: usize, rows: usize) -> Term<VoidListener> {
    Term::new(Config::default(), &TermDims { cols, rows }, VoidListener)
}

fn feed(term: &mut Term<VoidListener>, text: &str) {
    let mut processor: Processor<StdSyncHandler> = Processor::new();
    processor.advance(term, text.as_bytes());
}

/// M11ab: any range of grid lines reads as the screen's snapshot reads it (colours, bold,
/// inverse, wide characters).
#[test]
fn lines_snapshot_matches_the_viewport() {
    let theme = TermColors::default();
    let t = term_with("\x1b[1;31mred\x1b[0m 中\r\n\x1b[7minv\x1b[0m".as_bytes());
    let snap = snapshot(&t, &theme);
    assert_eq!(lines_snapshot(&t, &theme, Line(0), Line(2)), snap.lines);
}

#[test]
fn lines_snapshot_reads_scrollback() {
    let theme = TermColors::default();
    let mut t = term(10, 3);
    feed(&mut t, "\x1b[32mfirst\x1b[0m\r\n");
    for i in 0..30 {
        feed(&mut t, &format!("{i}\r\n"));
    }
    let top = t.grid().topmost_line();
    assert!(top.0 <= -28, "first is in the history: {top:?}");
    let line = &lines_snapshot(&t, &theme, top, top)[0];
    let text: String = line.iter().map(|c| c.ch).collect();
    assert_eq!(text.trim_end(), "first");
    assert_eq!(line[0].fg, theme.palette[2]);
}

#[test]
fn lines_snapshot_clamps_past_the_grid() {
    let theme = TermColors::default();
    let t = term_with(b"a");
    let lines = lines_snapshot(&t, &theme, Line(-50), Line(50));
    assert_eq!(lines.len(), 3, "the screen only: no history yet");
    assert_eq!(lines[0][0].ch, 'a');
}

#[test]
fn fixed_screen_cuts_long_lines_and_uses_the_theme() {
    let theme = TermColors::default();
    let text = "\x1b[31mred\x1b[0m and a line far too long\r\nnext";
    let snap = fixed_screen(text, TermDims { cols: 8, rows: 3 }, &theme);
    let row = |r: usize| snap.lines[r].iter().map(|c| c.ch).collect::<String>();
    // Cut at the edge, not wrapped onto the next row.
    assert_eq!(row(0), "red and ");
    assert_eq!(row(1), "next    ");
    // Colours are the theme's: SGR 31 is palette 1.
    assert_eq!(snap.lines[0][0].fg, theme.palette[1]);
    assert_eq!(snap.lines[0][4].fg, theme.foreground);
}

#[test]
fn text_lines_screen_last_and_all() {
    let mut t = term(20, 3);
    feed(&mut t, "one\r\ntwo\r\nthree\r\nfour");
    assert_eq!(text_lines(&t, TextScope::Screen), "two\nthree\nfour");
    assert_eq!(text_lines(&t, TextScope::Last(2)), "three\nfour");
    assert_eq!(text_lines(&t, TextScope::All), "one\ntwo\nthree\nfour");
}

#[test]
fn text_lines_joins_wrapped_rows() {
    let mut t = term(5, 3);
    feed(&mut t, "abcdefgh");
    assert_eq!(text_lines(&t, TextScope::Screen), "abcdefgh");
}

#[test]
fn text_lines_joins_a_wrap_across_history_and_screen() {
    let mut t = term(5, 2);
    feed(&mut t, "abcdefgh\r\nx\r\ny");
    assert_eq!(text_lines(&t, TextScope::All), "abcdefgh\nx\ny");
    feed(&mut t, "\r\nz");
    assert_eq!(
        text_lines(&t, TextScope::Last(3)),
        "x
y
z"
    );
}

#[test]
fn text_lines_wide_chars_have_no_padding() {
    let mut t = term(5, 2);
    feed(&mut t, "あいう");
    assert_eq!(text_lines(&t, TextScope::Screen), "あいう");
    // The third wide char doesn't fit in column 5: it wraps, leaving a leading spacer.
    assert_eq!(text_lines(&t, TextScope::All), "あいう");
}

#[test]
fn text_lines_blank_handling() {
    let mut t = term(10, 6);
    feed(&mut t, "\r\n\r\nhi\r\n\r\n");
    assert_eq!(text_lines(&t, TextScope::Screen), "hi");
    assert_eq!(text_lines(&t, TextScope::Last(5)), "hi");
    assert_eq!(text_lines(&term(10, 3), TextScope::All), "");
    assert_eq!(text_lines(&term(10, 3), TextScope::Last(3)), "");
}

#[test]
fn text_lines_last_n_edge_cases() {
    let mut t = term(5, 4);
    feed(&mut t, "a\r\n\r\nb\r\nabcdefg");
    // n larger than the line count; blank gaps are skipped, not counted.
    assert_eq!(text_lines(&t, TextScope::Last(50)), "a\nb\nabcdefg");
    assert_eq!(text_lines(&t, TextScope::Last(2)), "b\nabcdefg");
    assert_eq!(text_lines(&t, TextScope::Last(0)), "");
    assert_eq!(text_lines(&t, TextScope::Last(3)), "a\nb\nabcdefg");
}

#[test]
fn text_lines_last_with_long_history() {
    let mut t = term(10, 3);
    let text: String = (1..=500).map(|i| format!("l{i}\r\n")).collect();
    feed(&mut t, &text);
    assert_eq!(text_lines(&t, TextScope::Last(2)), "l499\nl500");
}

#[test]
fn text_lines_screen_ignores_scroll_position() {
    let mut t = term(10, 3);
    let text: String = (1..=10).map(|i| format!("l{i}\r\n")).collect();
    feed(&mut t, &text);
    let before = text_lines(&t, TextScope::Screen);
    t.scroll_display(Scroll::Delta(1));
    assert_eq!(text_lines(&t, TextScope::Screen), before);
}

#[test]
fn text_lines_keeps_combining_marks() {
    let mut t = term(10, 2);
    feed(&mut t, "e\u{301}x");
    assert_eq!(text_lines(&t, TextScope::Screen), "e\u{301}x");
}

fn cell(ch: char, fg: Rgb, bg: Rgb) -> CellView {
    CellView {
        ch,
        fg,
        bg,
        ..CellView::blank(&TermColors::default())
    }
}

const RED: Rgb = Rgb {
    r: 0xcc,
    g: 0x66,
    b: 0x66,
};

#[test]
fn snapshot_copies_text_colors_and_cursor() {
    let snap = snapshot(&term_with(b"hi\x1b[31mR"), &TermColors::default());
    assert_eq!((snap.cols, snap.rows), (10, 3));
    assert_eq!(snap.lines[0][0].ch, 'h');
    assert_eq!(snap.lines[0][1].ch, 'i');
    assert_eq!(snap.lines[0][2].ch, 'R');
    assert_eq!(snap.lines[0][2].fg, RED);
    assert_eq!(snap.lines[0][0].fg, TermColors::default().foreground);
    assert_eq!(snap.cursor.map(|c| (c.row, c.col)), Some((0, 3)));
}

#[test]
fn snapshot_draws_a_tab_cell_as_a_blank() {
    // HT stores '\t' in the blank cell it starts from; shaped as text, CoreText gives it a
    // tab-stop advance and knocks what follows off the grid (`ls -C` columns drift).
    let snap = snapshot(&term_with(b"ab\tc"), &TermColors::default());
    let row: String = snap.lines[0].iter().map(|c| c.ch).collect();
    assert_eq!(row, "ab      c ");
    let spans = text_spans(&snap.lines[0]);
    assert!(spans.iter().all(|s| !s.text.contains('\t')), "{spans:?}");
    assert_eq!(spans[0].col + spans[0].text.find('c').unwrap(), 8);
}

#[test]
fn snapshot_applies_inverse_and_hidden_cursor() {
    let snap = snapshot(&term_with(b"\x1b[7mX\x1b[?25l"), &TermColors::default());
    assert_eq!(snap.lines[0][0].fg, TermColors::default().background);
    assert_eq!(snap.lines[0][0].bg, TermColors::default().foreground);
    assert_eq!(snap.cursor, None);
}

#[test]
fn bg_rects_merge_adjacent_same_color() {
    let d = TermColors::default().background;
    let line = [
        cell('a', RED, RED),
        cell('b', RED, RED),
        cell('c', RED, d),
        cell('d', RED, RED),
    ];
    assert_eq!(
        bg_rects(&line, d),
        vec![
            BgRect {
                col: 0,
                cells: 2,
                color: RED
            },
            BgRect {
                col: 3,
                cells: 1,
                color: RED
            }
        ]
    );
}

#[test]
fn text_spans_split_on_style_and_skip_leading_blanks() {
    let d = TermColors::default().background;
    let f = TermColors::default().foreground;
    let line = [
        cell(' ', f, d),
        cell('l', f, d),
        cell(' ', f, d),
        cell('s', f, d),
        cell(' ', f, d),
        cell('x', RED, d),
    ];
    let spans = text_spans(&line);
    assert_eq!(spans.len(), 2);
    // inner space kept, trailing space trimmed
    assert_eq!(
        (spans[0].col, spans[0].text.as_str(), spans[0].cells),
        (1, "l s", 3)
    );
    assert_eq!(
        (spans[1].col, spans[1].text.as_str(), spans[1].fg),
        (5, "x", RED)
    );
}

#[test]
fn blank_line_has_no_spans_or_rects() {
    let line = vec![CellView::blank(&TermColors::default()); 10];
    assert!(text_spans(&line).is_empty());
    assert!(bg_rects(&line, TermColors::default().background).is_empty());
}

#[test]
fn tail_text_returns_last_non_blank_lines() {
    let term = term_with(b"one\r\n\r\ntwo  ");
    assert_eq!(screen_tail_text(&term, 8), "one\ntwo");
    assert_eq!(screen_tail_text(&term, 1), "two");
}

#[test]
fn screen_tail_ignores_scrollback() {
    let text: String = (1..=30).map(|i| format!("l{i}\r\n")).collect();
    let mut term = Term::new(
        Config::default(),
        &TermDims { cols: 10, rows: 5 },
        VoidListener,
    );
    let mut p: Processor<StdSyncHandler> = Processor::new();
    p.advance(&mut term, text.as_bytes());
    term.scroll_display(Scroll::Delta(3));
    // The view shows history (l24 at the top)...
    assert_eq!(
        snapshot(&term, &TermColors::default()).lines[0]
            .iter()
            .map(|c| c.ch)
            .collect::<String>()
            .trim_end(),
        "l24"
    );
    // ...but the status tail still reads the live bottom.
    assert_eq!(screen_tail_text(&term, 1), "l30");
}

#[test]
fn wide_glyph_spacer_is_skipped() {
    let snap = snapshot(&term_with("界a".as_bytes()), &TermColors::default());
    assert_eq!(snap.lines[0][0].ch, '界');
    assert!(snap.lines[0][1].spacer);
    let spans = text_spans(&snap.lines[0]);
    assert_eq!(spans[0].text, "界");
    assert_eq!((spans[1].col, spans[1].text.as_str()), (2, "a"));
}

#[test]
fn selected_cells_get_the_selection_background() {
    let mut term = term_with(b"hello");
    let mut sel = Selection::new(
        SelectionType::Simple,
        Point::new(Line(0), Column(0)),
        Side::Left,
    );
    sel.update(Point::new(Line(0), Column(1)), Side::Right);
    term.selection = Some(sel);
    let snap = snapshot(&term, &TermColors::default());
    let t = TermColors::default();
    // No selection color set: the window's colors swap, so gray text stays readable.
    assert_eq!(snap.lines[0][0].bg, t.foreground);
    assert_eq!(snap.lines[0][0].fg, t.background);
    assert_eq!(snap.lines[0][1].bg, t.foreground);
    assert_eq!(snap.lines[0][2].bg, TermColors::default().background);
}

/// Batch 3, chore 3: a settled theme's selection is the chrome's wash; selected text keeps
/// its colour where it reads on it, else it takes the chrome's text colour.
#[test]
fn selected_glyphs_keep_their_colour_only_where_it_reads() {
    let theme = crate::theme::resolve(&[], true, &|_| None);
    let ui = theme.ui();
    // White text (reads) then a dim palette colour (palette 8, #666666: it doesn't).
    let mut term = term_with(b"a\x1b[90mb");
    let mut sel = Selection::new(
        SelectionType::Simple,
        Point::new(Line(0), Column(0)),
        Side::Left,
    );
    sel.update(Point::new(Line(0), Column(1)), Side::Right);
    term.selection = Some(sel);
    let snap = snapshot(&term, &theme.term_colors());
    let (a, b) = (&snap.lines[0][0], &snap.lines[0][1]);
    assert_eq!((a.bg, b.bg), (ui.selection, ui.selection));
    assert_eq!(a.fg, theme.foreground, "white reads on the wash: kept");
    assert_eq!(b.fg, ui.text, "grey doesn't: the chrome's text");
}

#[test]
fn explicit_selection_colors_apply() {
    let selected = |theme: &TermColors| {
        let mut term = term_with(b"hello");
        let mut sel = Selection::new(
            SelectionType::Simple,
            Point::new(Line(0), Column(0)),
            Side::Left,
        );
        sel.update(Point::new(Line(0), Column(1)), Side::Right);
        term.selection = Some(sel);
        let cell = snapshot(&term, theme).lines[0][0].clone();
        (cell.bg, cell.fg)
    };
    let x = Rgb { r: 1, g: 2, b: 3 };
    let y = Rgb { r: 4, g: 5, b: 6 };
    let mut t = TermColors::default();
    t.selection_background = Some(x);
    t.selection_foreground = Some(y);
    assert_eq!(selected(&t), (x, y));
    t.selection_background = None;
    assert_eq!(selected(&t), (t.foreground, y));
}

#[test]
fn underline_cells_marks_the_link() {
    let mut snap = snapshot(&term_with(b"ab https"), &TermColors::default());
    underline_cells(
        &mut snap,
        Point::new(Line(0), Column(3)),
        Point::new(Line(0), Column(7)),
        0,
    );
    assert!(
        !snap.lines[0][2].underline && snap.lines[0][3].underline && snap.lines[0][7].underline
    );
}

/// Arch 2b pin: every cell's colours (foreground/background, as hex) of a small screen — plain
/// text, the 16 ANSI colours, bold, inverse, dim, a coloured background and a selection over
/// several of them — under the bare default theme, the default theme as fuxx resolves it and
/// one built-in light theme. The engine stops taking `Theme`; this must not move.
#[test]
fn terminal_cell_colours_are_unchanged() {
    let hex = |c: Rgb| format!("{:02x}{:02x}{:02x}", c.r, c.g, c.b);
    let mut screen = String::from("plain ");
    for code in 30..=37 {
        screen += &format!("\x1b[{code}mX");
    }
    screen += "\x1b[0m\r\n";
    for code in 90..=97 {
        screen += &format!("\x1b[{code}mX");
    }
    screen += "\x1b[0m\r\n\x1b[1mB\x1b[0m\x1b[7mI\x1b[0m\x1b[2mD\x1b[0m\x1b[41mr\x1b[0m\r\nend";
    let mut themes = vec![(
        "Theme::default",
        crate::theme::Theme::default().term_colors(),
    )];
    themes.extend(
        crate::theme::every_theme()
            .into_iter()
            .filter(|(name, _)| matches!(*name, "default" | "Catppuccin Latte"))
            .map(|(name, theme)| (name, theme.term_colors())),
    );
    let mut out = Vec::new();
    for (name, theme) in &themes {
        let mut t = term(16, 4);
        feed(&mut t, &screen);
        let mut sel = Selection::new(
            SelectionType::Simple,
            Point::new(Line(1), Column(0)),
            Side::Left,
        );
        sel.update(Point::new(Line(2), Column(4)), Side::Right);
        t.selection = Some(sel);
        out.push(format!("# {name}"));
        for line in &snapshot(&t, theme).lines {
            let cells: Vec<String> = line
                .iter()
                .map(|c| format!("{}:{}/{}", c.ch, hex(c.fg), hex(c.bg)))
                .collect();
            out.push(cells.join(" "));
        }
    }
    insta::with_settings!({ prepend_module_to_snapshot => false }, {
        insta::assert_snapshot!("terminal_cell_colours", out.join("\n"));
    });
}
