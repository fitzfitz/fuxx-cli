use super::{
    EditBuffer, atom_spans, code_spans, ghost_font, ghost_ink, hidden_ticks, shown_row, shown_rows,
};

/// Your words, 2026-12-03: "when I dbl click a word/character, it should block 1 word, triple
/// click will blocks all". Two clicks select the word under the click (a lone mark: itself),
/// three or more select everything.
#[test]
fn a_double_click_selects_the_word_and_a_triple_click_all() {
    let mut b = EditBuffer::new("fix the sidebar, please");
    b.select_by_clicks(9, 2); // inside "sidebar"
    assert_eq!(b.selection(), 8..15);
    b.select_by_clicks(15, 2); // on ","
    assert_eq!(b.selection(), 15..16);
    b.select_by_clicks(9, 3);
    assert_eq!(b.selection(), 0..23);
}

/// The commit box (the 2026-11-25 chores: "need to be textarea, max 2 lines"): five lines
/// in a box capped at 2 rows show 2; fewer than the cap show as many as there are, never 0.
#[test]
fn max_rows_caps_the_shown_rows() {
    let b = EditBuffer::new("a\nb\nc\nd\ne");
    assert_eq!(shown_rows(b.visual_row_count(), 2), 2);
    assert_eq!(shown_rows(1, 2), 1);
    assert_eq!(shown_rows(5, 8), 5);
    assert_eq!(shown_rows(0, 2), 1);
}

/// Your words, 2026-11-24: "for the suggested prompt on agent chat input, make it greyed out
/// and italic". On every theme the guess is italic and a grey quieter than the placeholder
/// (`text_dim`) on the box, so it never reads as something you typed.
#[test]
fn the_suggestion_is_italic_and_greyer_than_the_placeholder() {
    use fuxx_ui::theme::tokens::contrast;
    for (name, theme) in fuxx_ui::theme::every_theme() {
        let ui = theme.ui();
        let ghost = ghost_ink(&ui);
        let on = ui.composer_inner;
        assert!(
            contrast(ghost, on) < contrast(ui.text_dim, on),
            "{name}: the guess isn't quieter than the placeholder"
        );
        assert!(
            contrast(ghost, on) > 1.5,
            "{name}: the guess all but vanishes"
        );
    }
    let font = gpui::font("JetBrains Mono");
    assert_eq!(ghost_font(&font).style, gpui::FontStyle::Italic);
    assert_eq!(ghost_font(&font).family, font.family);
}

/// Chore 44: a closed pair of single backticks with text inside is a code pill; an empty
/// pair, an unclosed one, a fence (two or more backticks) or a pair across lines isn't.
#[test]
fn code_spans_are_closed_single_backtick_pairs_with_text() {
    assert_eq!(code_spans("run `npm test` now", &[]), vec![4..14]);
    assert_eq!(code_spans("a `x` b `yz` c", &[]), vec![2..5, 8..12]);
    assert!(code_spans("empty `` here", &[]).is_empty());
    assert!(code_spans("open `only", &[]).is_empty());
    assert!(code_spans("```fence```", &[]).is_empty());
    assert!(code_spans("``two``", &[]).is_empty());
    assert!(code_spans("`a\nb`", &[]).is_empty(), "not across lines");
    assert_eq!(code_spans("`a`\n`b`", &[]), vec![0..3, 4..7]);
    // An atom inside a pair: that pair is no pill (the atom keeps its own).
    let atom = 1..11;
    assert!(code_spans("`[Image #1]`", std::slice::from_ref(&atom)).is_empty());
}

/// Chore 44: a pill's backticks are hidden unless the caret is in it or at either end.
#[test]
fn ticks_hide_unless_the_caret_is_at_the_pill() {
    let spans = [4..14, 20..25];
    assert_eq!(hidden_ticks(&spans, 0), vec![4..14, 20..25]);
    assert_eq!(
        hidden_ticks(&spans, 4),
        vec![20..25],
        "before its opening tick"
    );
    assert_eq!(hidden_ticks(&spans, 9), vec![20..25], "inside");
    assert_eq!(
        hidden_ticks(&spans, 14),
        vec![20..25],
        "after its closing tick"
    );
    assert_eq!(hidden_ticks(&spans, 15), vec![4..14, 20..25]);
}

#[test]
fn atom_spans_are_the_atoms_on_a_row_row_relative() {
    // Rows 0..10 and 10..20; an atom 6..14 splits over both.
    let atom = 6..14;
    let atoms = std::slice::from_ref(&atom);
    assert_eq!(atom_spans(&(0..10), atoms), vec![6..10]);
    assert_eq!(atom_spans(&(10..20), atoms), vec![0..4]);
    // Atoms before, after or only touching the row's edges aren't on it.
    assert!(atom_spans(&(20..30), &[0..20, 30..40]).is_empty());
    // Two atoms on one row: both, in order.
    assert_eq!(atom_spans(&(10..30), &[12..15, 20..26]), vec![2..5, 10..16]);
}

/// Prompt history (a chore after M11ar): ↑ recalls only from the first visual row, ↓ only
/// from the last, so a wrapped or multi-line prompt walks its rows first.
#[test]
fn first_and_last_row_follow_wrapping() {
    let mut b = EditBuffer::new("");
    assert!(b.on_first_row() && b.on_last_row(), "an empty box is both");
    // "aaaa bbbb cccc" wraps in 3 at 5 columns: "aaaa ", "bbbb ", "cccc".
    b.set_text("aaaa bbbb cccc\nzz");
    b.set_wrap(Some(5));
    b.set_cursor(3);
    assert!(b.on_first_row());
    assert!(!b.on_last_row());
    b.set_cursor(7);
    assert!(!b.on_first_row(), "the second visual row of the first line");
    assert!(!b.on_last_row());
    b.set_cursor(12);
    assert!(
        !b.on_last_row(),
        "the first line's last row is not the text's"
    );
    b.set_cursor(16);
    assert!(b.on_last_row());
    // Unwrapped, the first line is one row.
    b.set_wrap(None);
    b.set_cursor(12);
    assert!(b.on_first_row());
    b.set_cursor(b.text().len());
    assert!(b.on_last_row());
}

#[test]
fn up_and_down_move_by_visual_row() {
    // "aaaa bbbb cccc" wraps in 3 at 5 columns: "aaaa ", "bbbb ", "cccc".
    let mut b = EditBuffer::new("aaaa bbbb cccc\nzz");
    b.set_wrap(Some(5));
    assert_eq!(b.visual_rows(), vec![0..5, 5..10, 10..14, 15..17]);
    b.set_cursor(1);
    b.down();
    assert_eq!(b.cursor(), 6, "the second visual row, same column");
    b.down();
    assert_eq!(b.cursor(), 11, "the third, still the first line");
    b.down();
    assert_eq!(b.cursor(), 16, "then the next line");
    b.up();
    b.up();
    assert_eq!(b.cursor(), 6);
    // Unwrapped, down goes straight to the next line.
    b.set_wrap(None);
    b.set_cursor(1);
    b.down();
    assert_eq!(b.cursor(), 16);
}

#[test]
fn a_word_longer_than_the_row_breaks_inside_it() {
    let mut b = EditBuffer::new("abcdefghij kl");
    b.set_wrap(Some(4));
    assert_eq!(b.visual_rows(), vec![0..4, 4..8, 8..11, 11..13]);
    assert_eq!(b.visual_rows().len(), b.visual_row_count());
    // A caret on a wrap boundary sits at the start of the next row.
    assert_eq!(b.visual_row_of(4), 1);
    assert_eq!(b.visual_row_of(13), 3, "the text's end, on the last row");
    // Down from the end of a wrapping row stays on the row below, before its wrap.
    b.set_cursor(3);
    b.down();
    assert_eq!(b.cursor(), 7);
    let empty = EditBuffer::new("");
    assert_eq!(empty.visual_rows(), vec![0..0]);
}

#[test]
fn command_arrows_with_a_selection_go_to_the_line_ends() {
    let mut b = EditBuffer::new("one two\nthree four");
    b.set_cursor(9);
    b.right(true);
    b.right(true);
    assert_eq!(b.selection(), 9..11);
    b.line_start(false);
    assert_eq!(b.cursor(), 8, "the line's start, not the selection's");
    b.set_cursor(1);
    b.right(true);
    b.line_end(false);
    assert_eq!(b.cursor(), 7, "the line's end, not the selection's");
}

#[test]
fn a_row_below_the_box_has_no_place() {
    assert_eq!(shown_row(3, 2, 8), Some(1));
    assert_eq!(shown_row(1, 2, 8), None, "above it");
    assert_eq!(shown_row(10, 2, 8), None, "below it");
    assert_eq!(shown_row(9, 2, 8), Some(7));
}

#[test]
fn newline_then_up_keeps_column() {
    let mut b = EditBuffer::new("abcd");
    b.newline();
    b.insert("xy");
    assert_eq!(b.text(), "abcd\nxy");
    b.up();
    assert_eq!(b.cursor(), 2, "column 2 of the first line");
    b.down();
    assert_eq!(b.cursor(), 7, "back to column 2 of the second");
}

#[test]
fn up_and_down_remember_the_wider_column_over_a_short_line() {
    let mut b = EditBuffer::new("abcd\nx\nefgh");
    b.up();
    assert_eq!(b.cursor(), 6, "the short line's end");
    b.up();
    assert_eq!(b.cursor(), 4, "column 4 again");
    b.down();
    b.down();
    assert_eq!(b.cursor(), 11);
}

#[test]
fn up_on_the_first_line_goes_to_the_start_and_down_on_the_last_to_the_end() {
    let mut b = EditBuffer::new("ab\ncd");
    b.up();
    b.up();
    assert_eq!(b.cursor(), 0);
    b.down();
    b.down();
    assert_eq!(b.cursor(), 5);
}

#[test]
fn an_atom_edits_as_one() {
    let mut b = EditBuffer::new("see [Image #1] here");
    b.set_atoms(vec!["[Image #1]".into()]);
    assert_eq!(b.atom_ranges(), vec![4..14]);
    // ← from after it jumps to its start; → from its start to its end.
    b.set_cursor(14);
    b.left(false);
    assert_eq!(b.cursor(), 4);
    b.right(false);
    assert_eq!(b.cursor(), 14);
    // A click inside lands on the nearer edge.
    b.move_to(6, false);
    assert_eq!(b.cursor(), 4);
    b.move_to(12, false);
    assert_eq!(b.cursor(), 14);
    // ⌫ after it takes it whole; ⌦ before it too.
    b.backspace();
    assert_eq!(b.text(), "see  here");
    let mut b = EditBuffer::new("[Image #2]!");
    b.set_atoms(vec!["[Image #2]".into()]);
    b.set_cursor(0);
    b.delete();
    assert_eq!(b.text(), "!");
    // Text that isn't an atom edits as before.
    let mut b = EditBuffer::new("[Image #3]");
    b.backspace();
    assert_eq!(b.text(), "[Image #3");
}

#[test]
fn an_atom_matches_only_on_word_edges() {
    // A path pill's text inside a longer path, or a folder's inside its file's: not it.
    let mut b = EditBuffer::new("see src/main.rs, not code/src/main.rs or src/main.rs.bak");
    b.set_atoms(vec!["src/main.rs".into()]);
    assert_eq!(b.atom_ranges(), vec![4..15]);
    let mut b = EditBuffer::new("src/ and src/main.rs");
    b.set_atoms(vec!["src/".into()]);
    assert_eq!(b.atom_ranges(), vec![0..4]);
    // At a sentence's end it still is; an image's marker beside a word too.
    let mut b = EditBuffer::new("open src/main.rs. x[Image #1]y");
    b.set_atoms(vec!["src/main.rs".into(), "[Image #1]".into()]);
    assert_eq!(b.atom_ranges(), vec![5..16, 19..29]);
    // Where two start together, the longer wins.
    let mut b = EditBuffer::new("a src/ b");
    b.set_atoms(vec!["src".into(), "src/".into()]);
    assert_eq!(b.atom_ranges(), vec![2..6]);
}

#[test]
fn only_a_bracketed_atom_hides_its_brackets() {
    // An image's marker draws as its name on the pill; a path pill (batch 3, chore 5) keeps
    // every character.
    let text = "see [Image #1] and src/main.rs";
    let atoms = [4..14, 19..30];
    assert_eq!(super::bracketed(text, &atoms), vec![4..14]);
}

#[test]
fn atoms_survive_set_text() {
    let mut b = EditBuffer::new("");
    b.set_atoms(vec!["[Image #1]".into()]);
    b.set_text("a [Image #1]");
    assert_eq!(b.atom_ranges(), vec![2..12]);
}

#[test]
fn backspace_joins_lines() {
    let mut b = EditBuffer::new("ab\ncd");
    b.set_cursor(3);
    b.backspace();
    assert_eq!(b.text(), "abcd");
    assert_eq!(b.cursor(), 2);
}

#[test]
fn rows_counts_newlines() {
    assert_eq!(EditBuffer::new("a\nb\nc").rows(), 3);
    assert_eq!(EditBuffer::new("").rows(), 1);
    assert_eq!(EditBuffer::new("a\n").rows(), 2);
}

#[test]
fn insert_replaces_selection() {
    let mut b = EditBuffer::new("hello world");
    b.set_cursor(0);
    b.right(true);
    b.right(true);
    b.right(true);
    b.right(true);
    b.right(true);
    assert_eq!(b.selection(), 0..5);
    b.insert("bye");
    assert_eq!(b.text(), "bye world");
    assert_eq!(b.cursor(), 3);
    assert!(b.selection().is_empty());
    b.select_all();
    b.insert("x");
    assert_eq!(b.text(), "x");
}

#[test]
fn multibyte_text_stays_on_char_boundaries() {
    let mut b = EditBuffer::new("");
    b.insert("é");
    b.insert("😀");
    b.newline();
    b.insert("é😀b");
    b.left(false);
    assert!(b.text().is_char_boundary(b.cursor()));
    b.up();
    assert!(b.text().is_char_boundary(b.cursor()));
    assert_eq!(b.cursor(), "é😀".len(), "column 2 chars into line 0");
    b.down();
    assert!(b.text().is_char_boundary(b.cursor()));
    b.backspace();
    assert!(b.text().is_char_boundary(b.cursor()));
    assert_eq!(b.text(), "é😀\néb");
    b.set_cursor(1);
    assert_eq!(b.cursor(), 0, "a byte inside é snaps back to a boundary");
}

#[test]
fn line_moves_and_selection_collapse() {
    let mut b = EditBuffer::new("ab\ncd");
    b.line_start(false);
    assert_eq!(b.cursor(), 3);
    b.up();
    b.line_end(false);
    assert_eq!(b.cursor(), 2);
    b.select_all();
    b.left(false);
    assert_eq!(b.cursor(), 0, "a selection collapses to its start");
    b.select_all();
    b.right(false);
    assert_eq!(b.cursor(), 5, "or its end");
}

#[test]
fn delete_to_line_start_and_forward_delete() {
    let mut b = EditBuffer::new("ab\ncd");
    b.delete_to_line_start();
    assert_eq!(b.text(), "ab\n");
    b.delete_to_line_start();
    assert_eq!(b.text(), "ab", "at a line start it takes the newline");
    b.set_cursor(0);
    b.delete();
    assert_eq!(b.text(), "b");
    let mut m = EditBuffer::new("é😀");
    m.set_cursor(0);
    m.delete();
    m.delete();
    assert_eq!(m.text(), "");
}

#[test]
fn delete_word_left_takes_the_word_before_the_caret() {
    let mut b = EditBuffer::new("git commit -m  ");
    b.delete_word_left();
    assert_eq!(
        b.text(),
        "git commit -",
        "the spaces and the word before them"
    );
    b.delete_word_left();
    assert_eq!(b.text(), "git ");
    let mut s = EditBuffer::new("one two");
    s.select_range(0, 3);
    s.delete_word_left();
    assert_eq!(s.text(), " two", "a selection goes first");
    let mut l = EditBuffer::new("a\nb");
    l.set_cursor(2);
    l.delete_word_left();
    assert_eq!(l.text(), "b", "across the line break, like zsh");
    let mut e = EditBuffer::new("é😀 x");
    e.set_cursor(6);
    e.delete_word_left();
    assert_eq!(e.text(), " x");
}

#[test]
fn delete_to_line_end_kills_the_rest_of_the_line() {
    let mut b = EditBuffer::new("ab\ncd");
    b.set_cursor(1);
    b.delete_to_line_end();
    assert_eq!(b.text(), "a\ncd");
    b.delete_to_line_end();
    assert_eq!(b.text(), "acd", "at a line end it takes the newline");
    b.set_cursor(b.text().len());
    b.delete_to_line_end();
    assert_eq!(b.text(), "acd", "nothing after the caret: nothing");
    let mut s = EditBuffer::new("abc");
    s.select_range(0, 1);
    s.delete_to_line_end();
    assert_eq!(s.text(), "bc", "a selection goes first");
}

#[test]
fn word_moves_cross_lines() {
    let mut b = EditBuffer::new("one two\nthree");
    b.word_left(false);
    assert_eq!(b.cursor(), 8);
    b.word_left(false);
    assert_eq!(b.cursor(), 4);
    b.word_right(true);
    assert_eq!(b.selection(), 4..7);
}

#[test]
fn at_word_start_only_after_whitespace_or_at_the_start() {
    let b = EditBuffer::new("@a x@y\n@z me@");
    assert!(b.at_word_start(0));
    assert!(!b.at_word_start(4 + 1), "mid-word x@y");
    assert!(b.at_word_start(7), "after a newline");
    assert!(!b.at_word_start(b.text().len() - 1), "me@");
    assert!(!b.at_word_start(1), "not an @");
}

#[test]
fn row_ranges_and_row_of() {
    let b = EditBuffer::new("é\n\nxy");
    assert_eq!(b.row_ranges(), vec![0..2, 3..3, 4..6]);
    assert_eq!(b.row_of(3), 1);
    assert_eq!(b.row_of(6), 2);
}

/// A pill's words changed elsewhere (a tab renamed): each one follows, the caret stays where it was in your text.
#[test]
fn a_pill_gets_new_words_and_the_caret_stays() {
    let mut b = EditBuffer::new("ask @tab:a, @tab:a-2 and @tab:a now");
    b.set_atoms(vec!["@tab:a".into(), "@tab:a-2".into()]);
    b.set_cursor(b.text().len() - 3);
    b.reword_atom("@tab:a", "@tab:codex-api");
    assert_eq!(
        b.text(),
        "ask @tab:codex-api, @tab:a-2 and @tab:codex-api now"
    );
    assert_eq!(&b.text()[b.cursor()..], "now");
    assert_eq!(b.atom_ranges().len(), 3, "still pills");
    b.set_cursor(2);
    b.reword_atom("@tab:codex-api", "@tab:x");
    assert_eq!(
        (b.text(), b.cursor()),
        ("ask @tab:x, @tab:a-2 and @tab:x now", 2)
    );
}
