use super::*;
use crate::edit_notes::{Light, LightKind};

/// Batch 3, chore 3: a selected stretch's colours as drawn: each kept where `ink` keeps it,
/// the plain foreground between spans too; outside the selection, nothing changes.
#[test]
fn selected_text_takes_its_ink_only_inside_the_selection() {
    let rgb = |v: u8| Rgb { r: v, g: v, b: v };
    let (fg, kw, text) = (rgb(200), rgb(60), rgb(255));
    // "let x = 1": `let` a keyword (0..3), the rest plain.
    let spans: Vec<Span> = vec![(0..3, kw)];
    // Dark colours don't read on the selection: they take the text colour.
    let ink = |c: Rgb| if c.r < 100 { text } else { c };
    assert_eq!(
        selected_spans(&spans, fg, 9, 1..6, ink),
        vec![(0..1, kw), (1..3, text), (3..6, fg)]
    );
    // Nothing selected on the line: as it was.
    assert_eq!(selected_spans(&spans, fg, 9, 4..4, ink), spans);
    // The whole line.
    assert_eq!(
        selected_spans(&spans, fg, 9, 0..9, ink),
        vec![(0..3, text), (3..9, fg)]
    );
}

/// M11ae: the view switch offers File always, Diff in a repo (or in Diff mode), Preview for
/// Markdown (in either mode); it shows with two segments or more.
#[test]
fn the_view_switch_offers_file_diff_and_preview_where_they_apply() {
    use View::{Diff, File, Preview};
    assert_eq!(
        view_segments(true, FileMode::Plain, true),
        [File, Diff, Preview]
    );
    assert_eq!(view_segments(false, FileMode::Plain, true), [File, Preview]);
    // A file outside a repo that isn't Markdown: one segment, no switch.
    assert_eq!(view_segments(false, FileMode::Plain, false), [File]);
    assert_eq!(view_segments(false, FileMode::Diff, false), [File, Diff]);
    assert_eq!(
        view_segments(false, FileMode::Diff, true),
        [File, Diff, Preview]
    );
}

/// M11ae: the current segment is Diff in Diff mode, Preview in File mode with Preview on
/// (and fitting), else File.
#[test]
fn the_current_view_is_diff_then_preview_then_file() {
    assert_eq!(current_view(FileMode::Diff, true), View::Diff);
    assert_eq!(current_view(FileMode::Diff, false), View::Diff);
    assert_eq!(current_view(FileMode::Plain, true), View::Preview);
    assert_eq!(current_view(FileMode::Plain, false), View::File);
}

/// M11ac review fix: Preview draws only a coloured text up to 1 MB; a bigger one (or one
/// too large to colour, 2–20 MB) keeps its source, its button off ("Too large to preview").
#[test]
fn preview_fits_a_text_up_to_a_megabyte() {
    let text = |len: usize| State::Text(Doc::new("a".repeat(len), 0));
    assert!(preview_fits(&text(10)));
    assert!(preview_fits(&text(PREVIEW_MAX)));
    assert!(!preview_fits(&text(PREVIEW_MAX + 1)));
    let big = State::PlainTooLarge(Doc::new("a".repeat(10), 0));
    assert!(!preview_fits(&big));
    assert!(!preview_fits(&State::Loading));
    assert!(!preview_fits(&State::Missing));
}

/// M11x part 2: each line's width in cells is kept from reading the file (a rewrap on a
/// resize then costs a pass over the lines, not over the text).
#[test]
fn a_doc_keeps_each_line_s_width() {
    let doc = Doc::new("ab\n\tx\n\nhé".to_string(), 0);
    assert_eq!(*doc.widths, [2, 5, 0, 2]);
}

/// Review fixes (M11x part 2): a row's span is where its first character starts (a tab that
/// crosses the row's end moves whole to the next row), and a click lands in its own row.
#[test]
fn a_wrapped_row_is_drawn_and_hit_from_the_same_start() {
    let doc = Doc::new("abc\tdef".to_string(), 0);
    // Cells: a b c, the tab 3-6, d e f 7-9; five columns.
    assert_eq!(wrapped_row(&doc, 0, 0, 5), (0, 3, 0));
    assert_eq!(wrapped_row(&doc, 0, 5, 5), (3, 7, 3));
    // On the second row, x is from the tab's cell: its left edge is the tab, 4 cells on is d.
    assert_eq!(row_hit(&doc, 0, (3, 7, 3), true, 0.2), 3);
    assert_eq!(row_hit(&doc, 0, (3, 7, 3), true, 4.4), 4);
    // Right of a middle row's last character: that row's end, not into the next row.
    let long = Doc::new("abcdefghij".to_string(), 0);
    assert_eq!(row_hit(&long, 0, (0, 4, 0), false, 9.0), 4);
    assert_eq!(row_hit(&long, 0, (8, 10, 8), true, 9.0), 10);
}

/// Review fix (M11x part 2): switching Wrap keeps the same line at the top.
#[test]
#[allow(clippy::single_range_in_vec_init)] // `hidden`: one hidden run
fn switching_wrap_keeps_the_top_line() {
    let doc = Doc::new("a\nbbbbbbbbbb\nc".to_string(), 0);
    let w = RowMap::file(&doc.widths, Some(4), &[], &[], 10.0);
    let plain = RowMap::file(&doc.widths, None, &[], &[], 10.0);
    // Rows: a | bbbb bbbb bb | c.
    assert_eq!(rescroll_row(4, Some(&w), &plain), 2);
    assert_eq!(rescroll_row(2, Some(&plain), &w), 4);
    assert_eq!(rescroll_row(2, None, &w), 4);
    // Inside line 1's rows: line 1's first row.
    assert_eq!(rescroll_row(2, Some(&w), &plain), 1);
    assert_eq!(rescroll_row(1, None, &w), 1);
    // M11ah: a line hidden in the rows made: the shown line above it.
    let hidden = RowMap::file(&doc.widths, Some(4), &[1..2], &[], 10.0);
    assert_eq!(rescroll_row(1, Some(&plain), &hidden), 0);
    assert_eq!(rescroll_row(2, Some(&plain), &hidden), 1);
}

/// M11ag: a note row at the top when the rows are made again: the same row of that note
/// (as far down it as it has rows), else (no rows for it now) its line's row.
#[test]
fn rescroll_keeps_the_line_when_a_note_row_was_on_top() {
    use fuxx_text::row_map::NoteSpan;
    let widths = [1, 9, 1, 1, 1, 1];
    let span = |rows| NoteSpan {
        under: 3,
        rows,
        note: 0,
    };
    // 0 | 1 | 2 | 3 | note | note | 4 | 5.
    let from = RowMap::file(&widths, None, &[], &[span(2)], 10.0);
    assert_eq!(from.row(5), Some(Row::Note { note: 0, k: 1 }));
    // Wrapped: 0 | 1 1 1 | 2 | 3 | note | note | 4 | 5.
    let wrapped = RowMap::file(&widths, Some(4), &[], &[span(2)], 10.0);
    assert_eq!(rescroll_row(5, Some(&from), &wrapped), 7);
    assert_eq!(rescroll_row(4, Some(&from), &wrapped), 6);
    // Fewer rows for it now: its last.
    let shorter = RowMap::file(&widths, Some(4), &[], &[span(1)], 10.0);
    assert_eq!(rescroll_row(5, Some(&from), &shorter), 6);
    // Not there now: its line's row.
    let none = RowMap::file(&widths, Some(4), &[], &[], 10.0);
    assert_eq!(rescroll_row(5, Some(&from), &none), 5);
}

/// M11ag (final fixes, F5): rows made again for the notes alone keep the view as far into
/// its top row as it was when that row is the same one; a row that is another now (a note
/// with fewer rows, a note gone) is shown from its top.
#[test]
fn a_notes_reflow_keeps_the_offset_into_the_top_row() {
    use fuxx_text::row_map::NoteSpan;
    let widths = [1, 1, 1, 1, 1, 1];
    let span = |under, rows, note| NoteSpan { under, rows, note };
    // 0 | 1 | 2 | 3 | 4 | 5, then a note placed under line 1 (two rows).
    let from = RowMap::file(&widths, None, &[], &[], 10.0);
    let to = RowMap::file(&widths, None, &[], &[span(1, 2, 0)], 10.0);
    // The view's top 4 pt into line 3 (row 3, now row 5): still 4 pt into it.
    let row = rescroll_row(3, Some(&from), &to);
    assert_eq!(row, 5);
    assert_eq!(rescroll_into(34.0, 3, &from, &to, row), 4.0);
    // A note opened (2 rows to 4) with the top 7 pt into its second row: the same row.
    let open = RowMap::file(&widths, None, &[], &[span(1, 4, 0)], 10.0);
    let row = rescroll_row(3, Some(&to), &open);
    assert_eq!(open.row(row), Some(Row::Note { note: 0, k: 1 }));
    assert_eq!(rescroll_into(37.0, 3, &to, &open, row), 7.0);
    // Folded again with the top in its fourth row: its last row now, from its top.
    let row = rescroll_row(5, Some(&open), &to);
    assert_eq!(to.row(row), Some(Row::Note { note: 0, k: 1 }));
    assert_eq!(rescroll_into(57.0, 5, &open, &to, row), 0.0);
    // The note gone: its line's row, from its top.
    let row = rescroll_row(3, Some(&to), &from);
    assert_eq!(rescroll_into(37.0, 3, &to, &from, row), 0.0);
}

/// M11ag: a press (or a drag) on a note row is at the end of its line; side by side, at
/// the end of the pressed half's nearest line above (its own line on the new half).
#[test]
fn a_press_on_a_note_row_is_its_line_s_end() {
    use fuxx_text::diff::rows::{DiffRow, RowKind};
    use fuxx_text::row_map::{CardPairs, NoteSpan};
    let span = |under| NoteSpan {
        under,
        rows: 2,
        note: 0,
    };
    let doc = Doc::new("ab\ncdef\ng".to_string(), 0);
    // 0 | 1 | note | note | 2.
    let map = RowMap::file(&doc.widths, None, &[], &[span(1)], 10.0);
    for r in [2, 3] {
        assert_eq!(
            note_press(&map, r, None, &doc),
            Some(Pos { line: 1, col: 4 })
        );
    }
    assert_eq!(note_press(&map, 1, None, &doc), None, "a line's row");
    assert_eq!(note_press(&map, 4, None, &doc), None);
    // Side by side: s s - + + s, the note under the first added line.
    let row = |kind, old, new| DiffRow { kind, old, new };
    let rows = vec![
        row(RowKind::Same, Some(1), Some(1)),
        row(RowKind::Same, Some(2), Some(2)),
        row(RowKind::Removed, Some(3), None),
        row(RowKind::Added, None, Some(3)),
        row(RowKind::Added, None, Some(4)),
        row(RowKind::Same, Some(4), Some(5)),
    ];
    let g = diff_cards::group(&rows);
    let pairs: Vec<CardPairs> = (g.cards.iter())
        .map(|c| diff_cards::pair(&rows, c.rows.clone()))
        .collect();
    let layout = DiffLayout {
        grouped: &g,
        shown: &[],
        closed: &[false],
        pairs: Some(&pairs),
    };
    let doc = Doc::new("s0\ns1\nremoved!!\nad\nadded\ns5".to_string(), 0);
    // title | 0 | 1 | 2·3 | 2·_ | 2·_ | note | note | _·4 | _·4 | 5.
    let map = RowMap::diff(&doc.widths, Some(4), &layout, &[span(3)], 10.0);
    assert_eq!(map.note_rows(0), Some(6..8));
    let new = note_press(&map, 7, Some(Half::New), &doc);
    assert_eq!(new, Some(Pos { line: 3, col: 2 }));
    let old = note_press(&map, 6, Some(Half::Old), &doc);
    assert_eq!(old, Some(Pos { line: 2, col: 9 }));
}

/// M11ag: change bars give note rows nothing: a bar's run stops at its line's rows, a
/// press on a note row's upper half finds no bar.
#[test]
fn change_bars_give_note_rows_nothing() {
    use fuxx_text::row_map::NoteSpan;
    let ink = BarColours {
        added: Rgb { r: 1, g: 0, b: 0 },
        changed: Rgb { r: 2, g: 0, b: 0 },
        deleted: Rgb { r: 3, g: 0, b: 0 },
    };
    let mut changes = Changes::default();
    changes.by_line.insert(1, LineChange::Added);
    changes.by_line.insert(2, LineChange::Added);
    let note = NoteSpan {
        under: 1,
        rows: 2,
        note: 0,
    };
    // 0 | 1 | note | note | 2 | 3.
    let map = RowMap::file(&[1; 4], None, &[], &[note], 10.0);
    assert_eq!(
        file_change_items(&changes, &map, &ink),
        [(10.0, 10.0, ink.added), (40.0, 10.0, ink.added)]
    );
    assert_eq!(bar_at_rows(22.0, &map, &changes), None);
    assert_eq!(bar_at_rows(32.0, &map, &changes), None);
    assert_eq!(
        bar_at_rows(42.0, &map, &changes),
        Some((3, LineChange::Added))
    );
}

/// Review fix (M11x part 2): with Wrap on, a press finds a change bar by its rows, and a
/// deleted-lines ▸ within half a row of its edge.
#[test]
fn bars_are_hit_by_their_rows_when_wrapped() {
    let doc = Doc::new("a\nbbbbbbbbbb\nc".to_string(), 0);
    let w = RowMap::file(&doc.widths, Some(4), &[], &[], 10.0);
    let mut changes = Changes::default();
    changes.by_line.insert(1, LineChange::Changed);
    // Any of line 1's three rows (rows 1-3): line 2 (1-based), changed.
    for y in [12.0, 25.0, 39.0] {
        assert_eq!(bar_at_rows(y, &w, &changes), Some((2, LineChange::Changed)));
    }
    assert_eq!(bar_at_rows(5.0, &w, &changes), None);
    // Lines deleted after line 1 (the edge at row 4): within half a row of it, either side.
    let mut deleted = Changes::default();
    deleted.deleted.push(2);
    for y in [36.0, 44.0] {
        assert_eq!(
            bar_at_rows(y, &w, &deleted),
            Some((2, LineChange::DeletedAfter))
        );
    }
    assert_eq!(bar_at_rows(30.0, &w, &deleted), None);
    assert_eq!(bar_at_rows(-3.0, &w, &deleted), None);
}
use alacritty_terminal::vte::ansi::Rgb;

#[test]
fn open_in_editor_never_runs_the_file() {
    let path = Path::new("/repo/gradlew");
    let editor = Some(vec![OsString::from("-t"), OsString::from("/repo/gradlew")]);
    let doc = || Doc::new("x\n".into(), 1);
    // Shown (or being read): the default text editor, never the file's own app.
    assert_eq!(open_argv(&State::Loading, path), editor);
    assert_eq!(open_argv(&State::Text(doc()), path), editor);
    assert_eq!(open_argv(&State::PlainTooLarge(doc()), path), editor);
    assert_eq!(open_label(&State::Text(doc())), Some(OPEN_IN_EDITOR));
    // Refused (binary or huge, maybe a program): only shown in the Finder.
    let finder = Some(vec![OsString::from("-R"), OsString::from("/repo/gradlew")]);
    assert_eq!(open_argv(&State::Refuse, path), finder);
    assert_eq!(open_label(&State::Refuse), Some(SHOW_IN_FINDER));
    assert_eq!(SHOW_IN_FINDER, "Show in Finder");
    // Gone: nothing to open.
    assert_eq!(open_argv(&State::Missing, path), None);
    assert_eq!(open_label(&State::Missing), None);
}

#[test]
fn a_failed_git_place_lookup_is_tried_again() {
    let place = GitPlace {
        git: "/usr/bin/git".into(),
        root: "/repo".into(),
        rel: "a.rs".into(),
    };
    let asked = Cell::new(0);
    // No answer (git slow or failing): nothing kept, asked again next time.
    let failed = lookup_place(None, || {
        asked.set(asked.get() + 1);
        None
    });
    assert_eq!(failed, None);
    // Not a repo (git said so): an answer, nothing kept either.
    let no_repo = lookup_place(None, || {
        asked.set(asked.get() + 1);
        Some(None)
    });
    assert_eq!(no_repo, Some(None));
    let found = lookup_place(None, || {
        asked.set(asked.get() + 1);
        Some(Some(place.clone()))
    });
    assert_eq!(found, Some(Some(place.clone())));
    assert_eq!(asked.get(), 3);
    // Found once: kept for the tab's life, git isn't asked where it is again.
    let kept = lookup_place(found.flatten(), || unreachable!("asked again"));
    assert_eq!(kept, Some(Some(place)));
}

#[test]
fn lines_drop_their_endings_and_a_last_newline_ends_the_last_line() {
    let text = "a\nbb\r\n\nc";
    let lines = line_ranges(text);
    let got: Vec<&str> = lines.iter().map(|r| &text[r.clone()]).collect();
    assert_eq!(got, ["a", "bb", "", "c"]);
    assert_eq!(line_ranges("a\n").len(), 1);
    let empty = line_ranges("");
    assert_eq!((empty.len(), empty[0].clone()), (1, 0..0));
}

#[test]
fn a_tab_shows_as_four_spaces_and_columns_map_both_ways() {
    assert_eq!(expand_tabs("\tx\ty"), "    x    y");
    assert_eq!(expand_tabs("plain"), "plain");
    let line = "\tx\ty";
    // Source byte → shown byte: each tab before it adds three.
    assert_eq!(display_col(line, 0), 0);
    assert_eq!(display_col(line, 1), 4);
    assert_eq!(display_col(line, 2), 5);
    assert_eq!(display_col(line, 3), 9);
    assert_eq!(display_col(line, 4), 10);
    // Shown byte → source byte: inside a tab, the nearer of its two edges.
    assert_eq!(source_col(line, 0), 0);
    assert_eq!(source_col(line, 1), 0);
    assert_eq!(source_col(line, 2), 1);
    assert_eq!(source_col(line, 3), 1);
    assert_eq!(source_col(line, 4), 1);
    assert_eq!(source_col(line, 5), 2);
    assert_eq!(source_col(line, 9), 3);
    assert_eq!(source_col(line, 10), 4);
    assert_eq!(source_col(line, 99), 4);
    assert_eq!(source_col("ab", 1), 1);
}

#[test]
fn a_column_past_the_end_of_a_tabbed_line_maps_to_its_end() {
    // A selection kept over a reload can point past a line's end.
    assert_eq!(display_col("\tx", usize::MAX), 5);
    assert_eq!(display_col("", usize::MAX), 0);
}

#[test]
fn find_matches_every_line_ignoring_case_and_steps_around() {
    let text = "fn main() {\n    FN x; fn y\n}\nnothing\n";
    let lines = line_ranges(text);
    let (found, _) = find_matches(text, &lines, "fn", FIND_CAP);
    assert_eq!(
        found,
        [
            Match {
                line: 0,
                cols: 0..2
            },
            Match {
                line: 1,
                cols: 4..6
            },
            Match {
                line: 1,
                cols: 10..12
            },
        ]
    );
    assert!(find_matches(text, &lines, "", FIND_CAP).0.is_empty());
    assert!(find_matches(text, &lines, "zzz", FIND_CAP).0.is_empty());
    // Not across a line's end.
    assert!(find_matches(text, &lines, "{\n", FIND_CAP).0.is_empty());
    // A non-ASCII query, any case.
    let text = "Ärger ärger\n";
    let lines = line_ranges(text);
    assert_eq!(find_matches(text, &lines, "äR", FIND_CAP).0.len(), 2);
    // Next and previous go round.
    assert_eq!(step(None, 3, true), Some(0));
    assert_eq!(step(None, 3, false), Some(2));
    assert_eq!(step(Some(2), 3, true), Some(0));
    assert_eq!(step(Some(0), 3, false), Some(2));
    assert_eq!(step(Some(1), 3, true), Some(2));
    assert_eq!(step(Some(0), 0, true), None);
    // The first at or after a line, else the first of all.
    let text = "fn a\nb\nfn c\n";
    let lines = line_ranges(text);
    let (found, _) = find_matches(text, &lines, "fn", FIND_CAP);
    assert_eq!(first_from(&found, 1), Some(1));
    assert_eq!(first_from(&found, 3), Some(0));
    assert_eq!(first_from(&[], 0), None);
    assert_eq!(find_label("fn", Some(0), 3, false), "1 of 3");
    assert_eq!(find_label("fn", None, 0, false), "No results");
    assert_eq!(find_label("", None, 0, false), "");
}

#[test]
fn a_selection_over_lines_copies_the_ends_partly() {
    let text = "alpha\nbeta\ngamma\n";
    let lines = line_ranges(text);
    let a = Pos { line: 0, col: 2 };
    let b = Pos { line: 2, col: 3 };
    assert_eq!(selection_text(text, &lines, a, b), "pha\nbeta\ngam");
    // Either way round; on one line; empty.
    assert_eq!(selection_text(text, &lines, b, a), "pha\nbeta\ngam");
    let c = Pos { line: 1, col: 1 };
    let d = Pos { line: 1, col: 3 };
    assert_eq!(selection_text(text, &lines, c, d), "et");
    assert_eq!(selection_text(text, &lines, c, c), "");
    // Past a line's end: the line's end (CRLF endings are not copied).
    let text = "ab\r\ncd\r\n";
    let lines = line_ranges(text);
    let e = Pos { line: 0, col: 99 };
    let f = Pos { line: 1, col: 1 };
    assert_eq!(selection_text(text, &lines, e, f), "\nc");
}

#[test]
fn the_chip_says_modified_or_added_with_its_counts() {
    assert_eq!(
        chip_label(Some((3, 1, false))).as_deref(),
        Some("M +3 \u{2212}1")
    );
    assert_eq!(chip_label(Some((3, 0, false))).as_deref(), Some("M +3"));
    assert_eq!(
        chip_label(Some((0, 2, false))).as_deref(),
        Some("M \u{2212}2")
    );
    assert_eq!(chip_label(Some((12, 0, true))).as_deref(), Some("A +12"));
    assert_eq!(chip_label(Some((0, 0, false))), None);
    // Chore 54: each part in its own colour.
    let words = chip_label(Some((3, 1, false))).unwrap();
    let parts: Vec<(&str, LineChange)> = chip_spans(&words)
        .into_iter()
        .map(|(r, c)| (&words[r], c))
        .collect();
    assert_eq!(
        parts,
        [
            ("M", LineChange::Changed),
            ("+3", LineChange::Added),
            ("\u{2212}1", LineChange::DeletedAfter)
        ]
    );
    let words = chip_label(Some((12, 0, true))).unwrap();
    let parts: Vec<(&str, LineChange)> = chip_spans(&words)
        .into_iter()
        .map(|(r, c)| (&words[r], c))
        .collect();
    assert_eq!(
        parts,
        [("A", LineChange::Added), ("+12", LineChange::Added)]
    );
    assert_eq!(chip_label(None), None);
}

#[test]
fn where_starts_at_the_repo_or_home() {
    let (root, home) = (Path::new("/w/fuxx-cli"), Path::new("/Users/me"));
    assert_eq!(
        where_label(
            Path::new("/w/fuxx-cli/src/ui_shots/README.md"),
            Some((root, Path::new("src/ui_shots/README.md"))),
            Some(home)
        ),
        "fuxx-cli / src / ui_shots"
    );
    assert_eq!(
        where_label(
            Path::new("/w/fuxx-cli/a.rs"),
            Some((root, Path::new("a.rs"))),
            Some(home)
        ),
        "fuxx-cli"
    );
    assert_eq!(
        where_label(Path::new("/Users/me/Downloads/x.txt"), None, Some(home)),
        "~/Downloads"
    );
    assert_eq!(
        where_label(Path::new("/Users/me/x.txt"), None, Some(home)),
        "~"
    );
    assert_eq!(
        where_label(Path::new("/etc/hosts"), None, Some(home)),
        "/etc"
    );
}

#[test]
fn lines_and_ages_read_as_note_80_says() {
    assert_eq!(lines_label(1), "1 line");
    assert_eq!(lines_label(42), "42 lines");
    assert_eq!(lines_label(12345), "12,345 lines");
    let t = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    let ago = |s| age_label(t - Duration::from_secs(s), t);
    assert_eq!(ago(59), "edited just now");
    assert_eq!(ago(60), "edited 1 min ago");
    assert_eq!(ago(3_599), "edited 59 min ago");
    assert_eq!(ago(3_600), "edited 1 h ago");
    assert_eq!(ago(86_400), "edited 1 d ago");
    assert_eq!(ago(29 * 86_400), "edited 29 d ago");
    assert_eq!(ago(30 * 86_400), "edited 1 mo ago");
    assert_eq!(ago(365 * 86_400), "edited 1 y ago");
    assert_eq!(age_label(t + Duration::from_secs(5), t), "edited just now");
}

#[test]
fn counts_for_an_older_version_are_dropped() {
    let lines = [(1, LineChange::Added)];
    // Version 4 is shown; counts asked for version 3 arrive after version 4's are taken.
    let mut doc = Doc::new("a\n".into(), 4);
    assert!(doc.accept_changes(4, &lines, Some((1, 0, false))));
    assert!(!doc.accept_changes(3, &lines, Some((9, 9, true))));
    assert_eq!(doc.counts, Some((1, 0, false)));
    // For the shown version, a new answer is taken and says it changed (counts only).
    assert!(doc.accept_changes(4, &lines, Some((2, 1, false))));
    assert_eq!(doc.counts, Some((2, 1, false)));
}

#[test]
fn counts_from_the_diff_replace_the_held_ones_and_clear_the_chip_when_unchanged() {
    let mut doc = Doc::new("a\n".into(), 4);
    assert!(doc.set_counts(Some((3, 1, false))));
    assert!(!doc.set_counts(Some((3, 1, false))), "the same again");
    assert_eq!(chip_label(doc.counts).as_deref(), Some("M +3 \u{2212}1"));
    // The file reverted: the diff says unchanged, so no chip.
    assert!(doc.set_counts(Some((0, 0, false))));
    assert_eq!(chip_label(doc.counts), None);
    // Carried over a reload until the next answer.
    doc.set_counts(Some((1, 0, true)));
    let mut fresh = Doc::new("a\nb\n".into(), 5);
    fresh.carry_over(&doc, false);
    assert_eq!(chip_label(fresh.counts).as_deref(), Some("A +1"));
}

#[test]
fn a_reload_keeps_the_counts_and_the_type_until_new_ones_land() {
    let mut old = Doc::new("a\n".into(), 1);
    old.accept_changes(1, &[(1, LineChange::Added)], Some((1, 0, false)));
    old.syntax = Some("Rust".into());
    let mut fresh = Doc::new("a\nb\n".into(), 2);
    fresh.carry_over(&old, false);
    assert_eq!(fresh.counts, Some((1, 0, false)));
    assert_eq!(fresh.syntax.as_deref(), Some("Rust"));
    // A text too large to colour has no type, but keeps its counts.
    let mut plain = Doc::new("a\nb\n".into(), 2);
    plain.carry_over(&old, true);
    assert_eq!(plain.counts, Some((1, 0, false)));
    assert_eq!(plain.syntax, None);
}

#[test]
fn a_highlight_for_an_older_version_is_dropped() {
    let spans = || vec![vec![(0..10, Rgb { r: 1, g: 2, b: 3 })]];
    // Version 3 was asked to be coloured; the text changed on disk, version 4 is loaded and
    // coloured before version 3's colours arrive: those are dropped.
    let asked = Doc::new("fn a() {}\n".into(), 3).version;
    let mut doc = Doc::new("fn b() {}\n".into(), 4);
    assert!(doc.accept_spans(4, spans(), &[]));
    assert!(!doc.accept_spans(asked, vec![], &[]));
    assert_eq!(doc.spans_version, Some(4));
    assert_eq!(doc.spans.as_deref().map(Vec::len), Some(1));
}

#[test]
fn asks_while_one_runs_become_one_more_run() {
    let mut work = OneAtATime::default();
    assert!(work.start(), "nothing running: go");
    // Three reloads while it runs: queued, not started.
    assert!(!work.start());
    assert!(!work.start());
    assert!(!work.start());
    // It ends: one more run (for the latest), which starts as usual.
    assert!(work.finish());
    assert!(work.start());
    // That one ends with nothing asked meanwhile: done, and idle again.
    assert!(!work.finish());
    assert!(work.start());
}

#[test]
fn find_stops_at_ten_thousand_and_says_so() {
    let text = "e".repeat(FIND_CAP + 500);
    let lines = line_ranges(&text);
    let (found, capped) = find_matches(&text, &lines, "e", FIND_CAP);
    assert_eq!(found.len(), FIND_CAP);
    assert!(capped);
    assert_eq!(
        find_label("e", Some(0), found.len(), capped),
        "1 of 10,000+"
    );
    let (found, capped) = find_matches("e e e\n", &line_ranges("e e e\n"), "e", FIND_CAP);
    assert_eq!((found.len(), capped), (3, false));
    // Exactly the cap is not "more".
    let text = "e".repeat(FIND_CAP);
    let (found, capped) = find_matches(&text, &line_ranges(&text), "e", FIND_CAP);
    assert_eq!((found.len(), capped), (FIND_CAP, false));
    assert_eq!(find_label("e", Some(9), 1234, false), "10 of 1,234");
}

#[test]
fn a_search_for_an_older_query_is_dropped() {
    let text = "fn a\nfx b\nfn c\n";
    let lines = line_ranges(text);
    let mut finds = Finds::default();
    finds.ask(1, Some("fn".into()));
    // Typed on before "fn"'s search came back.
    finds.ask(2, Some("fx".into()));
    let (old, _) = find_matches(text, &lines, "fn", FIND_CAP);
    assert_eq!(finds.accept(1, old, false, 0), None);
    assert!(finds.matches.is_empty());
    let (new, _) = find_matches(text, &lines, "fx", FIND_CAP);
    // A new query's answer: shown (scrolled to its current match).
    assert_eq!(finds.accept(2, new, false, 0), Some(true));
    assert_eq!(finds.matches.len(), 1);
    assert_eq!(finds.current, Some(0));
    // The text reloads (same query): the current match is kept by number.
    finds.ask(3, None);
    let (again, _) = find_matches("fx\nfx\n", &line_ranges("fx\nfx\n"), "fx", FIND_CAP);
    finds.current = Some(0);
    // A reload's: taken, but not scrolled to.
    assert_eq!(finds.accept(3, again, false, 1), Some(false));
    assert_eq!(finds.current, Some(0));
}

#[test]
fn a_long_line_s_cells_map_like_a_full_scan() {
    // Tabs, two-byte and three-byte characters, long enough for checkpoints.
    let unit = "ab\tcé€d";
    let line = unit.repeat(400);
    let doc = Doc::new(format!("short\n{line}\n"), 1);
    let full = |col: usize| -> usize {
        line[..col]
            .chars()
            .map(|c| if c == '\t' { TAB_WIDTH } else { 1 })
            .sum()
    };
    let cells = full(line.len());
    assert!(cells > LONG_LINE);
    for (col, _) in line.char_indices().chain([(line.len(), ' ')]) {
        assert_eq!(doc.cell_of(1, col), full(col), "byte {col}");
    }
    for cell in 0..=cells + 3 {
        let (b, at) = doc.byte_at_cell(1, cell);
        assert!(line.is_char_boundary(b), "cell {cell}");
        assert_eq!(at, full(b), "cell {cell}");
        assert!(at <= cell.min(cells), "cell {cell}");
        // The next character would start past it.
        let next = line[b..]
            .chars()
            .next()
            .map_or(usize::MAX, |c| at + if c == '\t' { TAB_WIDTH } else { 1 });
        assert!(next > cell || b == line.len(), "cell {cell}");
    }
    // A short line maps the same way, without checkpoints.
    assert_eq!(doc.cell_of(0, 3), 3);
    assert_eq!(doc.byte_at_cell(0, 99), (5, 5));
}

#[test]
fn colours_newer_than_the_ones_held_are_taken() {
    let spans = || vec![vec![(0..1, Rgb { r: 1, g: 2, b: 3 })]];
    // Version 5 is shown with version 1's colours carried over (a fast-growing file).
    let mut doc5 = Doc::new("x\n".into(), 5);
    doc5.spans = Some(Arc::new(spans()));
    doc5.spans_version = Some(1);
    // Version 3's colours: newer than those held, so taken.
    assert!(doc5.accept_spans(3, spans(), &[]));
    assert_eq!(doc5.spans_version, Some(3));
    // Version 2's: older than those held now.
    assert!(!doc5.accept_spans(2, spans(), &[]));
    // Newer than the text shown can't happen, and is dropped.
    assert!(!doc5.accept_spans(6, spans(), &[]));
    assert!(doc5.accept_spans(5, spans(), &[]));
    assert_eq!(doc5.spans_version, Some(5));
    // Nothing held yet (it changed faster than its first colouring): any older version's
    // colours are taken, none newer than the text.
    let mut fresh = Doc::new("x\n".into(), 7);
    assert!(!fresh.accept_spans(8, spans(), &[]));
    assert!(fresh.accept_spans(2, spans(), &[]));
    assert_eq!(fresh.spans_version, Some(2));
    let mut bars = Doc::new("x\n".into(), 7);
    assert!(bars.accept_changes(2, &[(1, LineChange::Added)], None));
}

#[test]
fn bar_runs_join_rows_of_one_kind() {
    let changes = [
        (2, LineChange::Added),
        (3, LineChange::Added),
        (4, LineChange::Added),
        (5, LineChange::Changed),
        (9, LineChange::Added),
    ];
    assert_eq!(
        bar_runs(&changes),
        vec![
            (2..5, LineChange::Added),
            (5..6, LineChange::Changed),
            (9..10, LineChange::Added),
        ]
    );
    assert!(bar_runs(&[]).is_empty());
}

#[test]
fn bar_span_leaves_a_gap_only_between_kinds() {
    let gap = code::BAR_RUN_GAP;
    assert_eq!(bar_span(10.0, 40.0, false, false), (10.0, 40.0));
    // Two runs touching at y = 40: each gives up half the gap, so 2 pt shows between them.
    let (_, above_end) = bar_span(10.0, 40.0, false, true);
    let (below_start, _) = bar_span(40.0, 70.0, true, false);
    assert!((below_start - above_end - gap).abs() < f32::EPSILON);
    assert_eq!(
        bar_span(10.0, 40.0, true, true),
        (10.0 + gap / 2.0, 40.0 - gap / 2.0)
    );
}

#[test]
fn the_read_makes_the_outline_and_the_colours_name_it() {
    let dir = fuxx_base::test_temp::dir("fuxx-outline");
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join("session.rs");
    std::fs::write(&file, "impl S {\n    fn r() {\n        x();\n    }\n}\n").unwrap();
    let Loaded::Text { doc, .. } = read_file(&file, None, None) else {
        panic!("a text");
    };
    let mut doc = *doc;
    let outline = doc.outline.clone().expect("an outline");
    assert_eq!(outline.blocks.len(), 2);
    assert!(!outline.blocks[0].named, "named once the colours land");
    // The colours' named lines name the blocks that start on them.
    assert!(doc.accept_spans(doc.version, vec![], &[0, 1]));
    let named = doc.outline.as_ref().unwrap();
    assert!(named.blocks.iter().all(|b| b.named));
    assert!(!outline.blocks[0].named, "the Arc made before is untouched");
    // A file with no structure has an outline without blocks; a markdown one has headings.
    std::fs::write(&file, "one\ntwo\n").unwrap();
    let Loaded::Text { doc, .. } = read_file(&file, None, None) else {
        panic!("a text");
    };
    assert!(!doc.outline.as_ref().unwrap().has_structure());
    let md = dir.join("notes.md");
    std::fs::write(&md, "# A\n```\n# no\n```\n## B\n").unwrap();
    let Loaded::Text { doc, .. } = read_file(&md, None, None) else {
        panic!("a text");
    };
    assert_eq!(doc.outline.as_ref().unwrap().blocks.len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_reload_carries_the_named_lines_onto_its_new_outline() {
    let lines = ["fn a() {", "    x();", "}"];
    let mut old = Doc::new("fn a() {\n    x();\n}\n".into(), 1);
    old.outline = code_outline::outline(&lines, false, code_outline::LIMIT).map(Arc::new);
    assert!(old.accept_spans(1, vec![vec![]], &[0]));
    let mut fresh = Doc::new("fn a() {\n    x();\n    y();\n}\n".into(), 2);
    let more = ["fn a() {", "    x();", "    y();", "}"];
    fresh.outline = code_outline::outline(&more, false, code_outline::LIMIT).map(Arc::new);
    fresh.carry_over(&old, false);
    assert_eq!(fresh.outline.as_ref().unwrap().named_lines(), [0]);
    assert!(fresh.outline.as_ref().unwrap().blocks[0].named);
    // A text too large to colour has no names.
    let mut plain = Doc::new("fn a() {\n    x();\n    y();\n}\n".into(), 2);
    plain.outline = code_outline::outline(&more, false, code_outline::LIMIT).map(Arc::new);
    plain.carry_over(&old, true);
    assert!(plain.outline.as_ref().unwrap().named_lines().is_empty());
    assert!(!plain.outline.as_ref().unwrap().blocks[0].named);
}

#[test]
fn a_fifo_is_refused_without_blocking() {
    let dir = fuxx_base::test_temp::dir("fuxx-fifo");
    let _ = std::fs::create_dir_all(&dir);
    let fifo = dir.join("pipe");
    let _ = std::fs::remove_file(&fifo);
    let made = std::process::Command::new("mkfifo").arg(&fifo).status();
    if !made.is_ok_and(|s| s.success()) {
        eprintln!("mkfifo unavailable: skipped");
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let path = fifo.clone();
    std::thread::spawn(move || {
        let refused = matches!(read_file(&path, None, None), Loaded::Refuse(_));
        let _ = tx.send(refused);
    });
    let got = rx.recv_timeout(Duration::from_secs(3));
    let _ = std::fs::remove_file(&fifo);
    assert_eq!(got, Ok(true), "the FIFO is refused at once");
}

#[test]
fn git_look_ups_are_at_most_one_per_two_seconds() {
    let now = Instant::now();
    assert_eq!(lookup_wait(None, now), None);
    assert_eq!(lookup_wait(Some(now - Duration::from_secs(3)), now), None);
    assert_eq!(lookup_wait(Some(now - Duration::from_secs(2)), now), None);
    assert_eq!(
        lookup_wait(Some(now - Duration::from_millis(500)), now),
        Some(Duration::from_millis(1500))
    );
}

#[test]
fn change_lists_become_bars_by_line_and_deletion_marks_between_lines() {
    let (by_line, deleted) = bars(&[
        (1, LineChange::Added),
        (3, LineChange::Changed),
        (5, LineChange::DeletedAfter),
        (0, LineChange::DeletedAfter),
    ]);
    // 0-based lines.
    assert_eq!(by_line.get(&0), Some(&LineChange::Added));
    assert_eq!(by_line.get(&2), Some(&LineChange::Changed));
    assert_eq!(by_line.len(), 2);
    // Deleted after (1-based) line 5: the edge above 0-based line 5; after 0: the top.
    assert_eq!(deleted, [0, 5]);
}

/// Fix round 1: a folded stretch at the top stays at the top when the rows are made again
/// (Wrap switched): its row in the new map, not the old row's index.
#[test]
fn rescroll_keeps_a_folded_stretch_at_the_top() {
    let mut u = String::from("@@ -1,40 +1,41 @@\n");
    for k in 0..41 {
        u.push_str(&if k == 20 {
            "+new\n".to_string()
        } else {
            format!(" line {k}\n")
        });
    }
    let rows = fuxx_text::diff::rows::parse_diff(&u).rows;
    let grouped = diff_cards::group(&rows);
    assert_eq!(grouped.stretches.len(), 2);
    let parts: DiffParts = (
        Arc::new(grouped),
        vec![false, false],
        vec![false],
        Arc::default(),
    );
    let layout = DiffLayout {
        grouped: &parts.0,
        shown: &parts.1,
        closed: &parts.2,
        pairs: None,
    };
    let widths = vec![9; 41];
    let from = RowMap::diff(&widths, None, &layout, &[], 10.0);
    let to = RowMap::diff(&widths, Some(4), &layout, &[], 10.0);
    let top = (0..from.len())
        .find(|&r| from.row(r) == Some(Row::Unchanged { stretch: 1 }))
        .expect("the second stretch's row");
    let row = rescroll_row(top, Some(&from), &to);
    assert_eq!(to.row(row), Some(Row::Unchanged { stretch: 1 }));
}

#[test]
fn fits_needs_sixty_cells_a_half() {
    let gutter = Gutter::Diff {
        old_digits: 2,
        new_digits: 2,
    };
    // Each half: its numbers (16 + 2 cells), 10, the sign (a cell), 14, then the text and
    // `RIGHT_PAD`; the halves inside the cards' insets. 60 cells of 8: 1160 points in all.
    assert!(fits_side_by_side(1160.0, 8.0, gutter));
    assert!(!fits_side_by_side(1159.0, 8.0, gutter));
    assert_eq!(side_cells(1160.0, 8.0, gutter), SIDE_MIN_CELLS);
    // The wider number column counts for both halves.
    let wide = Gutter::Diff {
        old_digits: 2,
        new_digits: 4,
    };
    assert!(!fits_side_by_side(1160.0, 8.0, wide));
    assert!(fits_side_by_side(1192.0, 8.0, wide));
    // A file is never side by side.
    let plain = Gutter::Plain {
        digits: 2,
        marks: false,
        folds: false,
    };
    assert!(!fits_side_by_side(4000.0, 8.0, plain));
}

/// M11ah Task 11: side by side, a find step goes row by row, left before right: a removed
/// line, then the added line level with it, then the next pair.
#[test]
fn side_steps_go_row_by_row_left_before_right() {
    use fuxx_text::diff::rows::{DiffRow, RowKind};
    use fuxx_text::row_map::CardPairs;
    let row = |kind, old, new| DiffRow { kind, old, new };
    let rows = vec![
        row(RowKind::Same, Some(1), Some(1)),
        row(RowKind::Removed, Some(2), None),
        row(RowKind::Removed, Some(3), None),
        row(RowKind::Added, None, Some(2)),
        row(RowKind::Added, None, Some(3)),
        row(RowKind::Same, Some(4), Some(4)),
    ];
    let g = diff_cards::group(&rows);
    let pairs: Vec<CardPairs> = (g.cards.iter())
        .map(|c| diff_cards::pair(&rows, c.rows.clone()))
        .collect();
    let layout = DiffLayout {
        grouped: &g,
        shown: &[],
        closed: &[false],
        pairs: Some(&pairs),
    };
    let map = RowMap::diff(&[6; 6], None, &layout, &[], 10.0);
    let hit = |line, at: usize| Match {
        line,
        cols: at..at + 1,
    };
    let matches = [
        hit(0, 0),
        hit(1, 0),
        hit(2, 0),
        hit(3, 0),
        hit(3, 4),
        hit(4, 0),
    ];
    let order = side_order(&matches, &rows, |m| map.first_row(m.line));
    assert_eq!(order, [0, 1, 3, 4, 2, 5]);
    assert_eq!(half_of(&rows, 3), Half::New);
    assert_eq!(half_of(&rows, 1), Half::Old);
    assert_eq!(half_of(&rows, 0), Half::Old);
}

/// M11ah Task 11: switching side by side (or the fit changing) keeps the line at the top:
/// a pair's row maps to its line's row unified, and back.
#[test]
fn rescroll_keeps_the_line_between_unified_and_side_by_side() {
    use fuxx_text::diff::rows::{DiffRow, RowKind};
    use fuxx_text::row_map::CardPairs;
    let row = |kind, old, new| DiffRow { kind, old, new };
    let rows = vec![
        row(RowKind::Same, Some(1), Some(1)),
        row(RowKind::Same, Some(2), Some(2)),
        row(RowKind::Removed, Some(3), None),
        row(RowKind::Added, None, Some(3)),
        row(RowKind::Added, None, Some(4)),
        row(RowKind::Same, Some(4), Some(5)),
    ];
    let g = diff_cards::group(&rows);
    let pairs: Vec<CardPairs> = (g.cards.iter())
        .map(|c| diff_cards::pair(&rows, c.rows.clone()))
        .collect();
    let widths = [1, 1, 9, 2, 5, 1];
    let layout = |pairs| DiffLayout {
        grouped: &g,
        shown: &[],
        closed: &[false],
        pairs,
    };
    let side = RowMap::diff(&widths, Some(4), &layout(Some(&pairs)), &[], 10.0);
    let unified = RowMap::diff(&widths, Some(4), &layout(None), &[], 10.0);
    // Side: title | 0 | 1 | 2·3 | 2·_ | 2·_ | _·4 | _·4 | 5. Unified: title | 0 | 1 | 2 2 2
    // | 3 | 4 4 | 5.
    assert_eq!(rescroll_row(6, Some(&side), &unified), 7, "line 4");
    assert_eq!(rescroll_row(4, Some(&side), &unified), 3, "line 2");
    assert_eq!(rescroll_row(7, Some(&unified), &side), 6, "back");
    assert_eq!(rescroll_row(0, Some(&unified), &side), 0, "a title");
}

/// M11ah Task 11: Wrap's cells: a diff's inside its cards; side by side a half's.
#[test]
fn wrap_cells_side_by_side_are_a_halfs() {
    let gutter = Gutter::Diff {
        old_digits: 2,
        new_digits: 2,
    };
    let unified = (1160.0 - columns(8.0, gutter).text_left - RIGHT_PAD - code::CARD_INSET) / 8.0;
    assert_eq!(wrap_cells(1160.0, 8.0, gutter, false), unified as usize);
    assert_eq!(wrap_cells(1160.0, 8.0, gutter, true), SIDE_MIN_CELLS);
    assert_eq!(wrap_cells(10.0, 8.0, gutter, true), 1, "at least one");
    let plain = Gutter::Plain {
        digits: 2,
        marks: false,
        folds: false,
    };
    let room = 400.0 - columns(8.0, plain).text_left - RIGHT_PAD;
    assert_eq!(wrap_cells(400.0, 8.0, plain, false), (room / 8.0) as usize);
}

#[test]
fn half_text_copies_one_side() {
    use fuxx_text::diff::rows::{DiffRow, RowKind};
    let row = |kind, old, new| DiffRow { kind, old, new };
    let rows = [
        row(RowKind::Same, Some(1), Some(1)),
        row(RowKind::Removed, Some(2), None),
        row(RowKind::Added, None, Some(2)),
        row(RowKind::Same, Some(3), Some(3)),
    ];
    let doc = Doc::new("alpha\nold line\nnew line\nomega\n".into(), 1);
    let pos = |line, col| Pos { line, col };
    let (a, b) = (pos(0, 0), pos(3, 5));
    assert_eq!(
        half_text(&doc, &rows, a, b, Half::Old),
        "alpha\nold line\nomega"
    );
    assert_eq!(
        half_text(&doc, &rows, a, b, Half::New),
        "alpha\nnew line\nomega"
    );
    // Either way round; the ends in part.
    assert_eq!(
        half_text(&doc, &rows, pos(3, 2), pos(0, 3), Half::New),
        "ha\nnew line\nom"
    );
    assert_eq!(
        half_text(&doc, &rows, pos(1, 4), pos(2, 3), Half::Old),
        "line"
    );
    assert_eq!(
        half_text(&doc, &rows, pos(1, 4), pos(2, 3), Half::New),
        "new"
    );
}

#[test]
fn columns_lay_out_one_or_two_number_columns() {
    let plain = columns(
        8.0,
        Gutter::Plain {
            digits: 2,
            marks: false,
            folds: false,
        },
    );
    assert_eq!(plain.old_right, None);
    assert_eq!(plain.new_right, 32.0);
    assert_eq!(plain.bar_left, 42.0);
    assert_eq!(plain.text_left, 59.0);
    let diff = columns(
        8.0,
        Gutter::Diff {
            old_digits: 3,
            new_digits: 2,
        },
    );
    // M11ah: inside the cards, `CARD_INSET` (12) further right.
    assert_eq!(diff.old_right, Some(52.0));
    assert_eq!(diff.new_right, 78.0);
    // The sign column's left, one cell wide, then the text.
    assert_eq!(diff.bar_left, 88.0);
    assert_eq!(diff.text_left, 110.0);
}

#[test]
fn a_press_on_a_bar_or_a_mark_finds_its_change() {
    let (by_line, deleted) = bars(&[(3, LineChange::Changed), (6, LineChange::DeletedAfter)]);
    let changes = Changes { by_line, deleted };
    // A row a line (the identity map), 10 pt each.
    let map = RowMap::file(&[1; 10], None, &[], &[], 10.0);
    // 0-based line 2 is (1-based) line 3.
    assert_eq!(
        bar_at_rows(25.0, &map, &changes),
        Some((3, LineChange::Changed))
    );
    assert_eq!(
        bar_at_rows(20.0, &map, &changes),
        Some((3, LineChange::Changed))
    );
    // The ▸ on the edge above 0-based line 6, from either side.
    assert_eq!(
        bar_at_rows(57.0, &map, &changes),
        Some((6, LineChange::DeletedAfter))
    );
    assert_eq!(
        bar_at_rows(63.0, &map, &changes),
        Some((6, LineChange::DeletedAfter))
    );
    // A line without a change, away from the mark.
    assert_eq!(bar_at_rows(5.0, &map, &changes), None);
    assert_eq!(bar_at_rows(45.0, &map, &changes), None);
    assert_eq!(bar_at_rows(-3.0, &map, &changes), None);
}

#[test]
fn rows_are_the_line_height_times_1_2() {
    assert_eq!(row_height(px(15.0)), px(18.0));
}

#[test]
fn columns_use_the_code_sizes() {
    let c = columns(
        8.0,
        Gutter::Plain {
            digits: 2,
            marks: false,
            folds: false,
        },
    );
    assert_eq!(c.new_right, 16.0 + 16.0);
    assert_eq!(c.bar_left, 32.0 + 10.0);
    assert_eq!(c.text_left, 42.0 + 3.0 + 14.0);
    let m = columns(
        8.0,
        Gutter::Plain {
            digits: 2,
            marks: true,
            folds: false,
        },
    );
    assert_eq!(
        m.text_left,
        c.text_left + 16.0,
        "the marks' column is 16 more"
    );
}

#[test]
fn quiet_numbers_stay_readable() {
    for (name, theme) in fuxx_ui::theme::every_theme() {
        let ui = theme.ui();
        let quiet = number_ink(&ui, theme.background, false);
        assert!(
            contrast(quiet, theme.background) >= MARK_MIN,
            "{name}: quiet numbers {:.2}",
            contrast(quiet, theme.background)
        );
        assert_ne!(quiet, ui.text, "{name}: quieter than the current number");
        assert_eq!(number_ink(&ui, theme.background, true), ui.text, "{name}");
    }
}

#[test]
fn the_current_line_follows_its_line_or_clears() {
    let map = [Some(2), None, Some(3)];
    assert_eq!(carry_line(Some(&map), 0, |_| false), Some(2));
    assert_eq!(carry_line(Some(&map), 1, |_| true), None);
    assert_eq!(
        carry_line(Some(&map), 9, |_| true),
        None,
        "past the old text"
    );
    assert_eq!(carry_line(None, 4, |l| l == 4), Some(4));
    assert_eq!(carry_line(None, 4, |_| false), None);
}

#[test]
fn a_find_step_sets_the_current_line_and_a_miss_keeps_it() {
    let hit = |line| Match { line, cols: 0..1 };
    let matches = [hit(3), hit(7)];
    assert_eq!(step_line(&matches, Some(1), Some(5)), Some(7));
    assert_eq!(step_line(&matches, None, Some(5)), Some(5), "no matches");
    assert_eq!(step_line(&[], None, None), None);
}

#[test]
fn a_diff_doc_has_a_line_per_row() {
    // A blank last row is still a line of its own.
    let state = diff_state(
        FileDiff::Unified("@@ -1,2 +1,3 @@\n a\n+b\n \n".into()),
        None,
        4,
        false,
        None,
        None,
    );
    let DiffState::Rows(d) = state else {
        panic!("rows");
    };
    assert_eq!(d.rows.len(), 3);
    assert_eq!(d.doc.lines.len(), 3);
    assert_eq!(d.doc.line(2), "");
    assert_eq!(d.doc.version, 4);
    assert!(d.doc.spans.is_none(), "no highlighter: uncoloured");
    assert_eq!(d.counts(), (1, 0, false), "one row added");
    // Its gutter, worked out once: the largest old number is 2, the largest new 3, so each
    // column is the 2-digit minimum.
    assert_eq!(
        d.gutter,
        Gutter::Diff {
            old_digits: 2,
            new_digits: 2
        }
    );
    let all = diff_state(FileDiff::AllAdded, Some("x\n\n"), 1, false, None, None);
    let DiffState::Rows(d) = all else {
        panic!("rows");
    };
    assert_eq!((d.rows.len(), d.doc.lines.len()), (2, 2));
    assert_eq!(d.counts(), (2, 0, true), "every line added, new to git");
    assert!(matches!(
        diff_state(FileDiff::Unified(String::new()), None, 1, false, None, None),
        DiffState::Same
    ));
    assert!(matches!(
        diff_state(FileDiff::Binary, Some("x"), 1, false, None, None),
        DiffState::Binary
    ));
}

#[test]
fn diff_counts_are_the_added_and_removed_rows_not_the_hunk_headers() {
    // `-U<n>`: the header counts context lines (4 old, 5 new); the rows say +2 −1.
    let unified = "@@ -1,4 +1,5 @@\n a\n-b\n+bee\n c\n d\n+e\n";
    let state = diff_state(
        FileDiff::Unified(unified.into()),
        None,
        1,
        false,
        None,
        None,
    );
    let DiffState::Rows(d) = state else {
        panic!("rows");
    };
    assert_eq!(d.counts(), (2, 1, false));
    // Two hunks with a gap between them.
    let unified = "@@ -1,2 +1,2 @@\n-a\n+A\n b\n@@ -9,2 +9,1 @@\n i\n-j\n";
    let state = diff_state(
        FileDiff::Unified(unified.into()),
        None,
        1,
        false,
        None,
        None,
    );
    let DiffState::Rows(d) = state else {
        panic!("rows");
    };
    assert_eq!(d.counts(), (1, 2, false));
}

#[test]
fn a_diff_answer_for_an_older_disk_version_is_dropped() {
    let rows = |v: u64| diff_state(FileDiff::AllAdded, Some("x\n"), v, false, None, None);
    let mut held = HeldDiff::default();
    assert!(matches!(held.state, DiffState::Waiting));
    // Asked at version 2; version 3 was read and answered first: 2's answer is dropped.
    assert!(held.accept(3, 3, rows(3)));
    assert!(!held.accept(2, 3, rows(2)));
    assert_eq!(held.version, Some(3));
    // The same version again (a refresh after a commit): taken.
    assert!(held.accept(3, 3, DiffState::Same));
    assert!(matches!(held.state, DiffState::Same));
    // Newer than the text read can't be, and is dropped.
    assert!(!held.accept(4, 3, rows(4)));
}

#[test]
fn a_deleted_file_still_has_a_git_place() {
    let Some(git) = find_git() else {
        return eprintln!("skipped: no git");
    };
    let dir = fuxx_base::test_temp::dir("fuxx-git-place");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    let ok = std::process::Command::new(&git)
        .arg("-C")
        .arg(&dir)
        .args(["init", "-q"])
        .status()
        .is_ok_and(|s| s.success());
    assert!(ok, "git init");
    let file = dir.join("src/gone.rs");
    std::fs::write(&file, "x\n").unwrap();
    let found = git_place(&file)
        .expect("an answer")
        .expect("a file in a repo");
    assert_eq!(found.rel, PathBuf::from("src/gone.rs"));
    // Deleted (git still has its old lines): the same place, so its diff can show them.
    std::fs::remove_file(&file).unwrap();
    assert_eq!(git_place(&file), Some(Some(found.clone())));
    // Its folder gone too (`rm -rf src`): still its place, found from the nearest folder
    // left.
    std::fs::remove_dir_all(dir.join("src")).unwrap();
    assert_eq!(git_place(&file), Some(Some(found)));
    let deep = git_place(&dir.join("nowhere/deeper/x.rs"))
        .expect("an answer")
        .expect("a gone folder in a repo");
    assert_eq!(deep.rel, PathBuf::from("nowhere/deeper/x.rs"));
    // Outside any repo: git says so, for a gone folder too.
    let plain = fuxx_base::test_temp::dir("fuxx-no-repo");
    std::fs::create_dir_all(&plain).unwrap();
    assert_eq!(git_place(&plain.join("x.rs")), Some(None));
    assert_eq!(git_place(&plain.join("gone/x.rs")), Some(None));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&plain);
}

/// `git` in `root` with a throwaway identity; true when it succeeded.
fn git_ok(git: &Path, root: &Path, args: &[&str]) -> bool {
    std::process::Command::new(git)
        .arg("-C")
        .arg(root)
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .status()
        .is_ok_and(|s| s.success())
}

#[test]
fn a_moved_folders_old_files_keep_their_place_and_old_lines() {
    let Some(git) = find_git() else {
        return eprintln!("skipped: no git");
    };
    let dir = fuxx_base::test_temp::dir("fuxx-git-mv");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("old/inner")).unwrap();
    assert!(git_ok(&git, &dir, &["init", "-q"]));
    std::fs::write(dir.join("old/a.rs"), "one\ntwo\n").unwrap();
    std::fs::write(dir.join("old/inner/b.rs"), "three\n").unwrap();
    assert!(git_ok(&git, &dir, &["add", "-A"]));
    assert!(git_ok(&git, &dir, &["commit", "-q", "-m", "first"]));
    assert!(git_ok(&git, &dir, &["mv", "old", "new"]));
    assert!(!dir.join("old").exists());
    for (rel, lines) in [("old/a.rs", 2), ("old/inner/b.rs", 1)] {
        let place = git_place(&dir.join(rel))
            .expect("an answer")
            .expect("a moved file keeps its place");
        assert_eq!(place.rel, PathBuf::from(rel));
        let Some(FileDiff::Unified(u)) =
            file_diff(&place.git, &place.root, &place.rel, context_for(0))
        else {
            panic!("a unified diff for {rel}");
        };
        let rows = fuxx_text::diff::rows::parse_diff(&u).rows;
        assert_eq!(rows.len(), lines, "{rel}: {u}");
        assert!(rows.iter().all(|r| r.kind == RowKind::Removed), "{rel}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_diff_is_coloured_only_when_both_sides_are_at_most_2_mb() {
    let h = Highlighter::load(&Theme::default().code_colors());
    let path = Path::new("gone.rs");
    let deleted = |lines: usize| {
        let mut u = format!("@@ -1,{lines} +0,0 @@\n");
        for i in 0..lines {
            u.push_str(&format!("-let value_{i:06} = \"{}\";\n", "x".repeat(40)));
        }
        FileDiff::Unified(u)
    };
    // A small deleted file (no disk text): coloured.
    let DiffState::Rows(small) = diff_state(deleted(10), None, 1, false, Some((&h, path)), None)
    else {
        panic!("rows");
    };
    assert!(
        small.doc.spans.is_some(),
        "a small deleted file is coloured"
    );
    // Its old side over 2 MB: uncoloured, though there's no disk text to say so.
    let big = deleted(40_000);
    let DiffState::Rows(d) = diff_state(big, None, 1, false, Some((&h, path)), None) else {
        panic!("rows");
    };
    assert!(
        d.doc.text.len() as u64 > PLAIN_ABOVE,
        "{}",
        d.doc.text.len()
    );
    assert!(
        d.doc.spans.is_none(),
        "an old side over 2 MB is not coloured"
    );
    assert!(!d.colourable);
    assert!(small.colourable);
}

#[test]
fn diff_signs_numbers_and_text_read_on_their_tints() {
    for (name, theme) in fuxx_ui::theme::every_theme() {
        let bg = theme.background;
        let bars = BarColours::of(&theme);
        let (removed, added) = sign_inks(&bars, bg);
        let faint = theme.ui().text_faint;
        use fuxx_ui::theme::tokens::TEXT_MIN;
        for (what, bar, sign) in [
            ("removed", bars.deleted, removed),
            ("added", bars.added, added),
        ] {
            // As painted: the bar colour at `TINT` over the background.
            let tint = mix(bg, bar, TINT);
            let c = |ink| fuxx_ui::theme::tokens::contrast(ink, tint);
            assert!(
                c(sign) >= MARK_MIN,
                "{name}: the {what} sign {:.2}",
                c(sign)
            );
            // The numbers and the text are text: 4.5:1.
            assert!(
                c(faint) >= TEXT_MIN,
                "{name}: numbers on {what} {:.2}",
                c(faint)
            );
            assert!(
                c(theme.foreground) >= TEXT_MIN,
                "{name}: text on {what} {:.2}",
                c(theme.foreground)
            );
        }
    }
}

#[test]
fn a_binary_file_on_disk_shows_the_binary_diff_note() {
    // Refused on disk at most 20 MB: binary (a NUL in its head). Over: too large.
    assert!(matches!(refused_diff(Some(12)), DiffState::Binary));
    assert!(matches!(
        refused_diff(Some(REFUSE_ABOVE)),
        DiffState::Binary
    ));
    assert!(matches!(
        refused_diff(Some(REFUSE_ABOVE + 1)),
        DiffState::Refuse
    ));
    assert!(matches!(refused_diff(None), DiffState::Refuse));
    // In Diff mode a refused file's binary diff says so; in Plain mode it's M11g's note.
    let binary = DiffState::Binary;
    let refused = DiffState::Refuse;
    assert_eq!(
        note_of(&State::Refuse, FileMode::Diff, &binary),
        Some(BINARY)
    );
    assert_eq!(
        note_of(&State::Refuse, FileMode::Diff, &refused),
        Some(REFUSED)
    );
    assert_eq!(
        note_of(&State::Refuse, FileMode::Plain, &binary),
        Some(REFUSED)
    );
}

#[test]
fn an_unchanged_diff_is_not_coloured_again() {
    let h = Highlighter::load(&Theme::default().code_colors());
    let path = Path::new("a.rs");
    let diff =
        || FileDiff::Unified("@@ -1,2 +1,2 @@\n let a = 1;\n-let b = 2;\n+let b = 3;\n".into());
    let colour = Some((&h, path));
    let DiffState::Rows(first) = diff_state(diff(), None, 1, false, colour, None) else {
        panic!("rows");
    };
    assert!(first.doc.spans.is_some(), "first rows are coloured");
    let held = ColouredRows {
        text: first.doc.text.clone(),
        rows: first.rows.clone(),
    };
    // The same text and rows again (a static tab's 5 s look-up): no highlighting, no spans.
    let DiffState::Rows(again) = diff_state(diff(), None, 2, false, colour, Some(&held)) else {
        panic!("rows");
    };
    assert!(
        again.doc.spans.is_none(),
        "an unchanged parse isn't coloured"
    );
    assert_eq!(*again.doc.text, *first.doc.text);
    assert_eq!(*again.rows, *first.rows);
    // Through `diff_answer` too.
    let Some(DiffState::Rows(answer)) =
        diff_answer(None, || Some(diff()), None, 2, false, colour, Some(&held))
    else {
        panic!("rows");
    };
    assert!(answer.doc.spans.is_none());
    // A changed parse is coloured.
    let changed =
        FileDiff::Unified("@@ -1,2 +1,2 @@\n let a = 1;\n-let b = 2;\n+let b = 4;\n".into());
    let DiffState::Rows(new) = diff_state(changed, None, 3, false, colour, Some(&held)) else {
        panic!("rows");
    };
    assert!(new.doc.spans.is_some(), "a changed parse is coloured");
}

#[test]
fn an_old_blob_or_a_diff_over_20_mb_is_refused() {
    let rows = || Some(FileDiff::Unified("@@ -1 +1 @@\n-a\n+b\n".into()));
    // The old blob over the limit: refused, git's diff never asked.
    let over = Some(REFUSE_ABOVE + 1);
    let refused = diff_answer(
        over,
        || unreachable!("no diff asked"),
        None,
        1,
        false,
        None,
        None,
    );
    assert!(matches!(refused, Some(DiffState::Refuse)));
    // At the limit, or not in HEAD: the diff.
    assert!(matches!(
        diff_answer(Some(REFUSE_ABOVE), rows, None, 1, false, None, None),
        Some(DiffState::Rows(_))
    ));
    assert!(matches!(
        diff_answer(None, rows, None, 1, false, None, None),
        Some(DiffState::Rows(_))
    ));
    // git's answer itself over the limit (the backstop): refused.
    let huge = || {
        let mut u = String::from("@@ -1 +1 @@\n-");
        u.push_str(&"a".repeat(REFUSE_ABOVE as usize));
        Some(FileDiff::Unified(u))
    };
    assert!(matches!(
        diff_answer(None, huge, None, 1, false, None, None),
        Some(DiffState::Refuse)
    ));
    // No answer from git: none (the rows shown stay).
    assert!(diff_answer(None, || None, None, 1, false, None, None).is_none());
}

/// M11ae: a drag past the text's edge scrolls faster the further out, from 1 pt a step to
/// 3 lines; inside, not at all.
#[test]
fn the_auto_scroll_speeds_up_the_further_out() {
    assert_eq!(edge_speed(0.0, 18.0), 0.0);
    assert_eq!(edge_speed(-3.0, 18.0), 0.0);
    assert_eq!(edge_speed(4.0, 18.0), 1.0);
    assert_eq!(edge_speed(80.0, 18.0), 10.0);
    assert_eq!(edge_speed(2000.0, 18.0), 54.0);
}

/// M11ae: how far a point is out of a span: after it, positive; before it, negative.
#[test]
fn outside_is_signed_by_the_side() {
    assert_eq!(outside(50.0, 0.0, 100.0), 0.0);
    assert_eq!(outside(130.0, 0.0, 100.0), 30.0);
    assert_eq!(outside(-20.0, 0.0, 100.0), -20.0);
}

// M11af: the live record kept on each reload.

const T0: SystemTime = SystemTime::UNIX_EPOCH;

fn agent(name: &str) -> Who {
    Who::Agent(AgentMark {
        name: name.into(),
        letter: letter_of(name),
        rgb: None,
    })
}

fn doc(text: &str) -> Doc {
    Doc::new(text.to_string(), 0)
}

/// A read of `text` after `live`'s last one, compared on the way (as the background read does).
fn text_read<'a>(live: &Live, doc: &'a Doc, when: SystemTime) -> Seen<'a> {
    Seen::Text {
        doc,
        compared: compare_with(live.prev().as_ref(), doc, false, LIMIT),
        when,
    }
}

/// The first text read marks nothing and is what the next read compares with; the next
/// read's "since" is the look before it.
#[test]
fn first_read_is_a_baseline() {
    let t0 = Instant::now();
    let mut live = Live::default();
    let first = doc("a\nb\nc\n");
    assert!(compare_with(live.prev().as_ref(), &first, false, LIMIT).is_none());
    let seen = text_read(&live, &first, T0);
    let revise = live.saw(seen, t0, |_| unreachable!("nothing to decide"));
    assert!(!revise);
    assert!(!live.record.any());
    assert_eq!(live.prev().map(|p| p.text), Some(first.text.clone()));
    // A look that finds nothing new, then a change: decided over the time since that look.
    let t1 = t0 + Duration::from_secs(1);
    let t2 = t0 + Duration::from_secs(2);
    assert!(!live.saw(Seen::Unchanged, t1, |_| unreachable!()));
    let second = doc("a\nB\nc\n");
    let seen = text_read(&live, &second, T0);
    let revise = live.saw(seen, t2, |since| {
        assert_eq!(since, t1);
        (agent("claude"), Sure::Exact, false)
    });
    assert!(!revise, "an exact, finished edit is not revised");
    assert!(live.record.mark(0).is_none());
    assert_eq!(live.record.mark(1).map(|m| &m.who), Some(&agent("claude")));
    assert!(live.record.mark(2).is_none());
}

/// A file that goes missing keeps its marks and its last text: when it comes back, the
/// new text is compared with that one.
#[test]
#[allow(clippy::single_range_in_vec_init)] // one block
fn missing_then_back_compares_with_last_text() {
    let t0 = Instant::now();
    let mut live = Live::default();
    let one = doc("a\nb\n");
    live.saw(text_read(&live, &one, T0), t0, |_| unreachable!());
    let two = doc("a\nB\n");
    let revise = live.saw(text_read(&live, &two, T0), t0, |_| {
        (Who::You, Sure::Exact, false)
    });
    assert!(revise, "yours may be revised by a late finish");
    live.saw(Seen::Missing, t0, |_| unreachable!());
    assert_eq!(live.record.mark(1).map(|m| &m.who), Some(&Who::You));
    let back = doc("a\nB\nc\n");
    let seen = text_read(&live, &back, T0);
    let Seen::Text { compared, .. } = &seen else {
        unreachable!()
    };
    assert_eq!(
        compared.as_ref().map(|c| c.blocks.clone()),
        Some(vec![2..3])
    );
    live.saw(seen, t0, |_| (agent("agy"), Sure::Guess, false));
    assert_eq!(live.record.mark(1).map(|m| &m.who), Some(&Who::You));
    assert_eq!(live.record.mark(2).map(|m| &m.who), Some(&agent("agy")));
}

/// A text shown plain (too large to colour), a compare given up and a refused file all
/// clear the marks; after a refusal the next text is a new baseline.
#[test]
fn plain_too_large_or_gave_up_clears_marks() {
    let t0 = Instant::now();
    let mut live = Live::default();
    let marked = |live: &mut Live| {
        let one = doc("a\nb\n");
        live.saw(text_read(live, &one, T0), t0, |_| unreachable!());
        let two = doc("a\nB\n");
        live.saw(text_read(live, &two, T0), t0, |_| {
            (Who::You, Sure::Exact, false)
        });
        assert!(live.record.any());
    };
    marked(&mut live);
    let plain = doc("a\nB\nc\n");
    assert!(compare_with(live.prev().as_ref(), &plain, true, LIMIT).is_none());
    live.saw(text_read(&live, &doc("x"), T0), t0, |_| {
        (Who::You, Sure::Exact, false)
    });
    let seen = Seen::Text {
        doc: &plain,
        compared: compare_with(live.prev().as_ref(), &plain, true, LIMIT),
        when: T0,
    };
    live.saw(seen, t0, |_| unreachable!("nothing to decide"));
    assert!(!live.record.any());
    // Given up (out of time): no answer, the marks cleared.
    let mut live = Live::default();
    marked(&mut live);
    let other = doc("q\nr\n");
    let gave_up = compare_with(live.prev().as_ref(), &other, false, Duration::ZERO);
    assert!(gave_up.is_none());
    let seen = Seen::Text {
        doc: &other,
        compared: gave_up,
        when: T0,
    };
    live.saw(seen, t0, |_| unreachable!("nothing to decide"));
    assert!(!live.record.any());
    // Refused: cleared, and the text after it is a baseline.
    let mut live = Live::default();
    marked(&mut live);
    live.saw(Seen::Refused, t0, |_| unreachable!());
    assert!(!live.record.any());
    assert!(live.prev().is_none());
}

/// M11ag: a change that only removed lines is decided too (a light reason may be about it):
/// its line is the one above its first gap (the first line for a gap at the top), and a
/// settle stamps it again; a change with new lines is its first block's; a read with no
/// change has none.
#[test]
fn a_pure_deletion_is_decided_and_stamped() {
    let t0 = Instant::now();
    let mut live = Live::default();
    let one = doc("a\nb\nc\nd\n");
    live.saw(text_read(&live, &one, T0), t0, |_| unreachable!());
    let two = doc("a\nd\n");
    let revise = live.saw(text_read(&live, &two, T0), t0, |_| {
        (agent("claude"), Sure::Exact, true)
    });
    assert!(revise, "decided while the edit was open");
    assert!(!live.record.any(), "nothing to mark");
    assert_eq!(
        live.latest_change(),
        Some((&agent("claude"), Sure::Exact, 0..1))
    );
    assert!(!live.settle((Who::You, Sure::Exact)), "no mark changed");
    assert_eq!(live.latest_change(), Some((&Who::You, Sure::Exact, 0..1)));
    let three = doc("d\n");
    live.saw(text_read(&live, &three, T0), t0, |_| {
        (agent("agy"), Sure::Exact, false)
    });
    assert_eq!(
        live.latest_change(),
        Some((&agent("agy"), Sure::Exact, 0..1))
    );
    let four = doc("d\nX\nY\n");
    live.saw(text_read(&live, &four, T0), t0, |_| {
        (agent("agy"), Sure::Guess, false)
    });
    assert_eq!(
        live.latest_change(),
        Some((&agent("agy"), Sure::Guess, 1..3))
    );
    let five = doc("d\nX\nY\n");
    live.saw(text_read(&live, &five, T0), t0, |_| {
        unreachable!("nothing to decide")
    });
    assert_eq!(live.latest_change(), None);
}

fn light_of(kind: LightKind, name: &str, reason: &str, at: Instant) -> Light {
    let Who::Agent(agent) = agent(name) else {
        unreachable!()
    };
    Light {
        kind,
        agent,
        clock: "10:42".into(),
        reason: reason.into(),
        reason_key: format!("a1:{reason}").into(),
        at,
    }
}

/// The notes filed for `path` as (anchor lines, hint, reason).
fn filed(store: &NoteStore, path: &Path) -> Vec<(Vec<String>, usize, String)> {
    (store.notes(path).iter())
        .map(|n| ((*n.anchor).clone(), n.hint, n.reason.to_string()))
        .collect()
}

/// M11ag (final fixes, F1): a reason left by a pure deletion is not filed under a change
/// that has new lines (a hidden tab shown again reads an ordinary edit and the deletion as
/// one change): it would sit on an unrelated block and hide that block's own note. It
/// stays, and a change that only removed lines takes it, on the line above the gap.
#[test]
fn a_deletions_reason_is_claimed_only_by_a_removal_only_change() {
    let (t0, path) = (Instant::now(), Path::new("src/workspace.rs"));
    let mut store = NoteStore::default();
    let mut live = Live::default();
    let one = doc("a\nb\nc\nd\ne\nf\n");
    live.saw(text_read(&live, &one, T0), t0, |_| unreachable!());
    // One read sees an edit of line b and the removal of d and e, both the agent's.
    store.expect_light(
        path.to_path_buf(),
        light_of(LightKind::Removed, "claude", "drop the dead lines", t0),
    );
    let mixed = doc("a\nB\nc\nf\n");
    live.saw(text_read(&live, &mixed, T0), t0, |_| {
        (agent("claude"), Sure::Exact, false)
    });
    assert_eq!(
        live.latest_change(),
        Some((&agent("claude"), Sure::Exact, 1..2))
    );
    assert!(!claim_light(&live, &mixed, path, &mut store, t0));
    assert!(filed(&store, path).is_empty(), "not on the edited block");
    // The deletion read alone: the reason on the line above the gap (c, 0-based 2).
    let mut live = Live::default();
    live.saw(text_read(&live, &one, T0), t0, |_| unreachable!());
    let gone = doc("a\nb\nc\nf\n");
    live.saw(text_read(&live, &gone, T0), t0, |_| {
        (agent("claude"), Sure::Exact, false)
    });
    assert!(claim_light(&live, &gone, path, &mut store, t0));
    assert_eq!(
        filed(&store, path),
        vec![(vec!["c".to_string()], 2, "drop the dead lines".to_string())]
    );
    assert!(!claim_light(&live, &gone, path, &mut store, t0), "taken");
}

/// M11ag: the reason of an agent that gives no text goes under the first block of its
/// change (spec 7b), and on the line above the gap when that change only removed lines.
#[test]
#[allow(clippy::single_range_in_vec_init)] // one block
fn a_no_text_reason_is_claimed_by_any_change_of_its_agent() {
    let (t0, path) = (Instant::now(), Path::new("src/workspace.rs"));
    let mut store = NoteStore::default();
    let mut live = Live::default();
    let one = doc("a\nb\nc\nd\ne\nf\n");
    live.saw(text_read(&live, &one, T0), t0, |_| unreachable!());
    let no_text = |reason| light_of(LightKind::NoText, "agy", reason, t0);
    store.expect_light(path.to_path_buf(), no_text("tidy the loop"));
    let two = doc("a\nB\nB2\nc\nd\ne\nF\n");
    live.saw(text_read(&live, &two, T0), t0, |_| {
        (agent("agy"), Sure::Exact, false)
    });
    assert_eq!(live.record.last_blocks(), &[1..3, 6..7]);
    // A reason is its file's: none is waiting for another path.
    assert!(!claim_light(
        &live,
        &two,
        Path::new("src/other.rs"),
        &mut store,
        t0
    ));
    assert!(claim_light(&live, &two, path, &mut store, t0));
    store.expect_light(path.to_path_buf(), no_text("cut the old lines"));
    let three = doc("a\nB\nB2\nc\nF\n");
    live.saw(text_read(&live, &three, T0), t0, |_| {
        (agent("agy"), Sure::Exact, false)
    });
    assert!(claim_light(&live, &three, path, &mut store, t0));
    let lines = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(
        filed(&store, path),
        vec![
            (lines(&["B", "B2"]), 1, "tidy the loop".to_string()),
            (lines(&["c"]), 3, "cut the old lines".to_string()),
        ]
    );
    // Past KEEP a reason is no one's.
    store.expect_light(path.to_path_buf(), no_text("stale"));
    let late = t0 + fuxx_text::edit_ledger::KEEP + Duration::from_secs(1);
    assert!(!claim_light(&live, &three, path, &mut store, late));
}

/// M11ag: a change read while the agent's edit was still open and decided a guess (or
/// yours) claims nothing; settled the agent's, exact (the revision check), the claim made
/// then files the reason. A deletion's reason: only when the settled change removed lines
/// alone.
#[test]
fn a_light_reason_is_claimed_once_the_change_is_settled() {
    let (t0, path) = (Instant::now(), Path::new("src/workspace.rs"));
    let Who::Agent(claude) = agent("claude") else {
        unreachable!()
    };
    let mut store = NoteStore::default();
    let mut live = Live::default();
    let one = doc("a\nb\nc\nd\n");
    live.saw(text_read(&live, &one, T0), t0, |_| unreachable!());
    let gone = doc("a\nd\n");
    let revise = live.saw(text_read(&live, &gone, T0), t0, |_| {
        (agent("claude"), Sure::Guess, true)
    });
    assert!(revise, "decided while the edit was open");
    // The edit finishes after the read: its reason is left then.
    store.expect_light(
        path.to_path_buf(),
        light_of(LightKind::Removed, "claude", "drop the dead lines", t0),
    );
    assert!(!claim_light(&live, &gone, path, &mut store, t0), "a guess");
    live.settle((Who::Agent(claude.clone()), Sure::Exact));
    assert!(claim_light(&live, &gone, path, &mut store, t0));
    assert_eq!(
        filed(&store, path),
        vec![(vec!["a".to_string()], 0, "drop the dead lines".to_string())]
    );

    // The same with a change that has new lines: settled, a deletion's reason stays.
    let mut live = Live::default();
    live.saw(text_read(&live, &one, T0), t0, |_| unreachable!());
    let mixed = doc("a\nB\nd\n");
    live.saw(text_read(&live, &mixed, T0), t0, |_| {
        (Who::You, Sure::Exact, true)
    });
    store.expect_light(
        path.to_path_buf(),
        light_of(LightKind::Removed, "claude", "another", t0),
    );
    assert!(live.revise(Some(claude)));
    assert!(!claim_light(&live, &mixed, path, &mut store, t0));
    assert_eq!(filed(&store, path).len(), 1);
}

/// M11ag (final fixes, F6): a placement that gave up (out of time) changes nothing shown
/// and is asked again by the next read or store change; an answer in time is shown.
#[test]
fn a_placement_given_up_keeps_the_notes_and_asks_again() {
    let mut asked = Some((3, 7));
    assert_eq!(placement_answer(None, &mut asked), None);
    assert_eq!(asked, None, "asked again next time");
    let mut asked = Some((3, 7));
    assert_eq!(
        placement_answer(Some(Vec::new()), &mut asked),
        Some(Vec::new())
    );
    assert_eq!(asked, Some((3, 7)));
}

/// A change is dated when fuxx saw it, unless the file's time is earlier (it changed while
/// the tab was hidden): one seen 10 minutes after it was made is marked but not warm.
#[test]
fn when_is_the_mtime_if_earlier() {
    let seen = T0 + Duration::from_secs(10_000);
    let ten_min_ago = seen - Duration::from_secs(600);
    assert_eq!(change_time(seen, Some(ten_min_ago)), ten_min_ago);
    assert_eq!(change_time(seen, None), seen);
    // A file time in the future (another clock): when it was seen.
    assert_eq!(change_time(seen, Some(seen + Duration::from_secs(5))), seen);
    let t0 = Instant::now();
    let mut live = Live::default();
    let one = doc("a\nb\n");
    live.saw(text_read(&live, &one, T0), t0, |_| unreachable!());
    let two = doc("a\nB\n");
    let when = change_time(seen, Some(ten_min_ago));
    live.saw(text_read(&live, &two, when), t0, |_| {
        (Who::You, Sure::Exact, false)
    });
    assert_eq!(live.record.mark(1).map(|m| m.when), Some(ten_min_ago));
    assert!(live.record.warm_blocks(seen).is_empty());
}

/// Your letter: git's user.name, else the account's full name, else Y.
#[test]
fn your_letter_from_git_name_then_account_then_y() {
    assert_eq!(your_letter(Some("fitz gerald"), Some("Someone Else")), 'F');
    assert_eq!(your_letter(None, Some("Someone Else")), 'S');
    assert_eq!(your_letter(Some("  "), Some("Someone Else")), 'S');
    assert_eq!(your_letter(Some("--"), Some("someone")), 'S');
    assert_eq!(your_letter(None, None), 'Y');
    assert_eq!(your_letter(Some(""), Some("\n")), 'Y');
}

/// The tab's own lines go to the compare without their endings: a CRLF text and its LF
/// twin, or a text with and without a last newline, have no changed lines.
#[test]
fn line_endings_alone_mark_nothing() {
    let prev = |d: &Doc| Prev {
        text: d.text.clone(),
        lines: d.lines.clone(),
    };
    let lf = doc("a\nb\nc\n");
    let crlf = doc("a\r\nb\r\nc\r\n");
    let c = compare_with(Some(&prev(&lf)), &crlf, false, LIMIT).unwrap();
    assert!(c.blocks.is_empty());
    assert_eq!(c.new_of_old, vec![Some(0), Some(1), Some(2)]);
    let without = doc("a\nb\nc");
    let c = compare_with(Some(&prev(&lf)), &without, false, LIMIT).unwrap();
    assert!(c.blocks.is_empty());
    let c = compare_with(Some(&prev(&without)), &crlf, false, LIMIT).unwrap();
    assert!(c.blocks.is_empty());
    assert_eq!(line_slices("a\r\nb", &[0..3, 3..4]), vec!["a", "b"]);
}

/// A guess, yours, or an edit still open may be revised; a late finish revises the latest
/// change's lines to that agent, exact, and says whether anything changed.
#[test]
fn a_late_finish_revises_the_latest_change() {
    let t0 = Instant::now();
    let mut live = Live::default();
    let one = doc("a\nb\nc\n");
    live.saw(text_read(&live, &one, T0), t0, |_| unreachable!());
    let two = doc("A\nb\nc\n");
    assert!(live.saw(text_read(&live, &two, T0), t0, |_| (
        agent("claude"),
        Sure::Guess,
        false
    )));
    let three = doc("A\nb\nC\n");
    assert!(live.saw(text_read(&live, &three, T0), t0, |_| (
        Who::You,
        Sure::Exact,
        false
    )));
    assert!(!live.revise(None));
    let claude = || match agent("claude") {
        Who::Agent(a) => a,
        Who::You => unreachable!(),
    };
    assert!(live.revise(Some(claude())));
    let m = live.record.mark(2).unwrap();
    assert_eq!((&m.who, m.sure), (&agent("claude"), Sure::Exact));
    // The earlier change is not the latest: still a guess.
    assert_eq!(live.record.mark(0).unwrap().sure, Sure::Guess);
    // Already so: nothing changes.
    assert!(!live.revise(Some(claude())));
    // An edit still open may be; an exact, finished one isn't.
    let open = doc("A\nb\nC\nd\n");
    assert!(live.saw(text_read(&live, &open, T0), t0, |_| (
        agent("claude"),
        Sure::Exact,
        true
    )));
    let four = doc("A\nB\nC\nd\n");
    assert!(!live.saw(text_read(&live, &four, T0), t0, |_| (
        agent("claude"),
        Sure::Exact,
        false
    )));
}

/// A read with no changed line (a touch, a save of the same text) marks nothing, so it is
/// not the latest change either.
#[test]
fn a_read_with_no_change_keeps_latest() {
    let t0 = Instant::now();
    let mut live = Live::default();
    live.saw(text_read(&live, &doc("a\nb\n"), T0), t0, |_| unreachable!());
    assert_eq!(live.latest, None);
    let later = T0 + Duration::from_secs(30);
    live.saw(text_read(&live, &doc("a\nb\n"), later), t0, |_| {
        unreachable!("nothing to decide")
    });
    assert_eq!(live.latest, None, "a touch is not a change");
    let changed = T0 + Duration::from_secs(40);
    live.saw(text_read(&live, &doc("a\nB\n"), changed), t0, |_| {
        (Who::You, Sure::Exact, false)
    });
    live.saw(
        text_read(&live, &doc("a\nB\n"), changed + Duration::from_secs(9)),
        t0,
        |_| unreachable!("nothing to decide"),
    );
    assert_eq!(live.latest, Some(changed));
}

/// Ruling R10: a change decided while an agent's edit was open is remembered so, with the
/// look before it; at its 2 s check it is settled, and may be downgraded (the edit never
/// finished ok: yours, or a guess).
#[test]
fn an_open_decision_is_settled_at_the_revision_turn() {
    let t0 = Instant::now();
    let t1 = t0 + Duration::from_secs(1);
    let mut live = Live::default();
    live.saw(text_read(&live, &doc("a\nb\n"), T0), t0, |_| unreachable!());
    assert!(live.saw(text_read(&live, &doc("a\nB\n"), T0), t1, |_| (
        agent("claude"),
        Sure::Exact,
        true
    )));
    let p = live.pending.expect("waits for its check");
    assert_eq!((p.at, p.since, p.open), (t1, t0, true));
    assert!(live.settle((Who::You, Sure::Exact)));
    let m = live.record.mark(1).unwrap();
    assert_eq!((&m.who, m.sure), (&Who::You, Sure::Exact));
    // Already so: nothing changes.
    assert!(!live.settle((Who::You, Sure::Exact)));
    // A guess, or yours, is not open.
    assert!(live.saw(text_read(&live, &doc("A\nB\n"), T0), t1, |_| (
        agent("agy"),
        Sure::Guess,
        false
    )));
    assert!(!live.pending.expect("waits").open);
}

// M11af Task 6: what the glow, the age words and the marks draw.

/// A record of `lines` lines whose `block` changed at `when`, by `who` (`sure`).
fn changed(
    record: &mut LineRecord,
    lines: usize,
    block: Range<usize>,
    who: Who,
    sure: Sure,
    when: SystemTime,
) {
    let c = Compared {
        new_of_old: (0..lines)
            .map(|i| (!block.contains(&i)).then_some(i))
            .collect(),
        blocks: vec![block],
    };
    record.apply(&c, lines, Mark { who, sure, when });
}

#[test]
fn warm_runs_carry_their_first_lines_words() {
    let now = T0 + Duration::from_secs(1_000);
    let ago = |s: u64| now - Duration::from_secs(s);
    let mut r = LineRecord::baseline(14);
    changed(&mut r, 14, 1..3, Who::You, Sure::Exact, ago(2));
    changed(&mut r, 14, 5..6, Who::You, Sure::Exact, ago(20));
    changed(&mut r, 14, 8..10, agent("claude"), Sure::Guess, ago(40));
    changed(&mut r, 14, 12..13, Who::You, Sure::Exact, ago(70));
    let warm = |lines: Range<usize>, level: u8, words: &str| Warm {
        lines,
        level,
        words: words.to_string(),
    };
    assert_eq!(
        warm_runs(&r, now),
        vec![
            warm(1..3, 3, "just now"),
            warm(5..6, 2, "20 s ago"),
            warm(8..10, 1, "40 s ago"),
        ]
    );
    // A minute on, everything has cooled.
    assert!(warm_runs(&r, now + Duration::from_secs(60)).is_empty());
}

#[test]
fn mark_tips_say_who_and_when() {
    let now = T0 + Duration::from_secs(10_000);
    let mark = |who: Who, sure: Sure, secs: u64| Mark {
        who,
        sure,
        when: now - Duration::from_secs(secs),
    };
    let tip = |m: Mark| mark_tip_words(&m, now);
    assert_eq!(
        tip(mark(agent("claude"), Sure::Exact, 12)),
        "claude \u{b7} 12 s ago"
    );
    assert_eq!(
        tip(mark(agent("claude"), Sure::Guess, 12)),
        "probably claude \u{b7} 12 s ago (it was working)"
    );
    assert_eq!(
        tip(mark(Who::You, Sure::Exact, 180)),
        "you \u{b7} 3 min ago"
    );
    assert_eq!(tip(mark(Who::You, Sure::Exact, 3)), "you \u{b7} just now");
    assert_eq!(
        tip(mark(agent("codex"), Sure::Guess, 7_200)),
        "probably codex \u{b7} 2 h ago (it was working)"
    );
    // A time ahead of now (a clock moved back) is just now.
    let ahead = Mark {
        who: Who::You,
        sure: Sure::Exact,
        when: now + Duration::from_secs(5),
    };
    assert_eq!(mark_tip_words(&ahead, now), "you \u{b7} just now");
}

/// The marks' column (16 pt) sits between the numbers and the bar, only while any line is
/// marked; without it the gutter is as before M11af.
#[test]
fn the_marks_column_opens_only_while_marked() {
    let without = columns(8.0, Gutter::plain(9, false, false));
    let with = columns(8.0, Gutter::plain(9, true, false));
    assert_eq!(without.marks_left, None);
    assert_eq!(without.text_left, 59.0);
    assert_eq!(with.new_right, without.new_right);
    assert_eq!(with.marks_left, Some(37.0));
    assert_eq!(with.bar_left, without.bar_left + MARK_COLUMN);
    assert_eq!(with.text_left, without.text_left + MARK_COLUMN);
}

/// The poll's refresh says "draw again" only when a run's level or words changed.
#[test]
fn refresh_says_when_the_glow_changed() {
    let now = T0 + Duration::from_secs(1_000);
    let mut live = Live::default();
    let mut r = LineRecord::baseline(3);
    changed(&mut r, 3, 1..2, Who::You, Sure::Exact, now);
    live.record = Rc::new(r);
    assert!(
        !live.refresh(now),
        "nothing marked yet as far as it knows: skipped"
    );
    live.latest = Some(now);
    assert!(live.refresh(now), "the first glow");
    assert!(
        !live.refresh(now + Duration::from_millis(900)),
        "still just now"
    );
    assert!(live.refresh(now + Duration::from_secs(5)), "5 s ago");
    assert!(!live.refresh(now + Duration::from_millis(5_500)));
    assert!(live.refresh(now + Duration::from_secs(60)), "cooled");
    assert!(
        !live.refresh(now + Duration::from_secs(61)),
        "nothing warm: nothing to draw"
    );
}

/// `marked` (what each frame asks) follows the record through every look.
#[test]
fn marked_follows_the_record() {
    let t0 = Instant::now();
    let mut live = Live::default();
    let first = doc("a\nb\n");
    live.saw(text_read(&live, &first, T0), t0, |_| unreachable!());
    assert!(!live.marked);
    let second = doc("a\nB\n");
    live.saw(text_read(&live, &second, T0), t0, |_| {
        (Who::You, Sure::Exact, false)
    });
    assert!(live.marked && live.record.any());
    live.saw(Seen::Unchanged, t0, |_| unreachable!());
    assert!(live.marked, "a look that finds nothing new keeps the marks");
    live.saw(Seen::Refused, t0, |_| unreachable!());
    assert!(!live.marked && !live.record.any());
}

// M11af part 4: Follow.
#[test]
fn follow_scroll_is_none_when_in_view() {
    assert_eq!(follow_scroll(10..40, 10, |_| false), None);
    assert_eq!(follow_scroll(10..40, 39, |_| false), None);
}

#[test]
fn follow_scroll_puts_line_at_top_rows() {
    assert_eq!(follow_scroll(10..40, 400, |_| false), Some(397));
    assert_eq!(
        follow_scroll(10..40, 40, |_| false),
        Some(37),
        "just below the view"
    );
    assert_eq!(
        follow_scroll(10..40, 2, |_| false),
        Some(0),
        "never above the first row"
    );
    assert_eq!(follow_scroll(10..40, 5, |_| false), Some(2));
    // M11ah: under a sticky line, one row more.
    assert_eq!(follow_scroll(10..40, 400, |_| true), Some(396));
}

#[test]
fn follow_off_by_default() {
    let mut live = Live::default();
    assert!(!live.follow);
    // A change by an agent never turns it on.
    let t0 = Instant::now();
    live.saw(text_read(&live, &doc("a\nb\n"), T0), t0, |_| unreachable!());
    live.saw(text_read(&live, &doc("a\nB\n"), T0), t0, |_| {
        (agent("claude"), Sure::Exact, false)
    });
    assert!(!live.follow);
}

/// Follow acts on an agent's latest change only (yours never moves the view), at its first
/// block's first line; clearing the marks turns it off; the pill is named from the newest
/// agent mark.
#[test]
fn follow_line_and_name() {
    let t0 = Instant::now();
    let mut live = Live::default();
    live.saw(
        text_read(&live, &doc("a\nb\nc\n"), T0),
        t0,
        |_| unreachable!(),
    );
    live.saw(text_read(&live, &doc("a\nb\nC\n"), T0), t0, |_| {
        (Who::You, Sure::Exact, false)
    });
    live.follow = true;
    assert_eq!(live.follow_line(), None, "your change never moves the view");
    assert_eq!(live.agent_name(), None, "no agent mark: no pill");
    live.saw(text_read(&live, &doc("a\nB\nC\n"), T0), t0, |_| {
        (agent("codex"), Sure::Exact, false)
    });
    assert_eq!(live.follow_line(), Some(1));
    assert_eq!(live.agent_name().as_deref(), Some("codex"));
    live.follow = false;
    assert_eq!(live.follow_line(), None, "off: no scroll");
    live.follow = true;
    live.saw(Seen::Refused, t0, |_| unreachable!());
    assert!(!live.follow, "the marks cleared");
    assert_eq!(live.agent_name(), None);
}

// M11ah Task 5: folding in File mode.

#[test]
fn fold_pill_says_its_hidden_lines() {
    assert_eq!(fold_pill_words(24), "\u{22ef} 24 lines");
    assert_eq!(fold_pill_words(1204), "\u{22ef} 1,204 lines");
    assert_eq!(fold_pill_words(1), "\u{22ef} 1 line");
}

/// Final review: the scrollbar's change items, worked out from the changes and the folds
/// (not a walk of every row): each bar's run on its line's rows (Wrap: all of them), a
/// folded line's own change and its hidden lines' as one, a deletion edge one mark at its
/// line's first row (hidden: in its fold's change; a fold of only deletions: one mark, with
/// Wrap too), changes past the end ignored.
#[test]
#[allow(clippy::single_range_in_vec_init)] // `hidden`: one hidden run
fn lane_change_items_come_from_the_changes_and_folds() {
    use LineChange::{Added, Changed, DeletedAfter};
    let ink = BarColours {
        added: Rgb { r: 1, g: 0, b: 0 },
        changed: Rgb { r: 2, g: 0, b: 0 },
        deleted: Rgb { r: 3, g: 0, b: 0 },
    };
    let (a, c, d) = (ink.added, ink.changed, ink.deleted);
    // 1-based as git counts: `bars` makes them 0-based.
    let changes = |list: &[(usize, LineChange)]| {
        let (by_line, deleted) = bars(list);
        Changes { by_line, deleted }
    };
    // Nothing hidden, no Wrap: lines 1–2 added (one run), 4 changed, deleted above 6, and
    // a change past the end.
    let ch = changes(&[
        (2, Added),
        (3, Added),
        (5, Changed),
        (6, DeletedAfter),
        (40, Added),
    ]);
    let map = RowMap::file(&[1; 10], None, &[], &[], 10.0);
    assert_eq!(
        file_change_items(&ch, &map, &ink),
        [(10.0, 20.0, a), (40.0, 10.0, c), (60.0, 0.0, d)]
    );
    // Lines 3..7 hidden under line 2 (row 2): its own added line, a hidden added line and a
    // deletion edge above hidden line 5: changed, on the fold's row; line 8 changed on row
    // 4; the deletion above line 9 on row 5 (the hidden edge drawn by its fold only).
    let ch = changes(&[
        (3, Added),
        (5, Added),
        (9, Changed),
        (5, DeletedAfter),
        (9, DeletedAfter),
    ]);
    let map = RowMap::file(&[1; 10], None, &[3..7], &[], 10.0);
    assert_eq!(
        file_change_items(&ch, &map, &ink),
        [(20.0, 10.0, c), (40.0, 10.0, c), (50.0, 0.0, d)]
    );
    // A hidden line's change on a fold whose line has none: the hidden change's colour.
    let ch = changes(&[(5, Added)]);
    assert_eq!(file_change_items(&ch, &map, &ink), [(20.0, 10.0, a)]);
    // Wrap: line 1 is 3 rows (1..4); its change covers them all.
    let ch = changes(&[(2, Changed), (5, Added)]);
    let map = RowMap::file(&[1, 9, 1, 1, 1], Some(4), &[], &[], 10.0);
    assert_eq!(
        file_change_items(&ch, &map, &ink),
        [(10.0, 30.0, c), (60.0, 10.0, a)]
    );
    // Wrap and a fold of only deletions (above hidden line 3): one mark at its folded
    // line's first row (not one per wrapped row).
    let ch = changes(&[(3, DeletedAfter), (5, Added)]);
    let map = RowMap::file(&[1, 9, 1, 1, 1], Some(4), &[2..4], &[], 10.0);
    assert_eq!(
        file_change_items(&ch, &map, &ink),
        [(40.0, 10.0, a), (10.0, 0.0, d)]
    );
    // No changes: nothing, whatever is folded.
    let none = changes(&[]);
    assert!(file_change_items(&none, &map, &ink).is_empty());
}

#[test]
fn a_fold_never_hides_a_change() {
    use LineChange::{Added, Changed, DeletedAfter};
    // 0-based: line 2 added, line 3 changed, lines deleted above line 9.
    let (by_line, deleted) = bars(&[(3, Added), (4, Changed), (9, DeletedAfter)]);
    let changes = Changes { by_line, deleted };
    let change = |hidden: Range<usize>| folded_summary(hidden, &changes, None).change;
    assert_eq!(change(2..4), Some(Changed), "added and changed: changed");
    assert_eq!(change(2..3), Some(Added), "all added: added");
    assert_eq!(change(5..10), Some(DeletedAfter), "only deletions");
    assert_eq!(change(2..10), Some(Changed), "added and deleted: changed");
    assert_eq!(change(10..12), None);
    // The edge under the fold's last hidden line is the next line's: not hidden.
    assert_eq!(change(5..9), None);
    // M11af: the warmest glow and the newest mark of the hidden lines.
    let now = T0 + Duration::from_secs(1_000);
    let ago = |s: u64| now - Duration::from_secs(s);
    let mut r = LineRecord::baseline(14);
    changed(&mut r, 14, 5..6, agent("claude"), Sure::Exact, ago(40));
    changed(&mut r, 14, 8..9, Who::You, Sure::Exact, ago(2));
    changed(&mut r, 14, 11..12, agent("agy"), Sure::Guess, ago(30));
    let live = LiveFrame {
        warm: Rc::new(warm_runs(&r, now)),
        record: Rc::new(r.clone()),
        your_letter: 'Y',
    };
    let all = folded_summary(4..12, &Changes::default(), Some(&live));
    assert_eq!(all.glow, Some(3), "levels 1 and 3: 3");
    assert_eq!(all.mark.as_ref(), r.mark(8), "the newest mark");
    assert_eq!(all.change, None);
    let cool = folded_summary(4..7, &Changes::default(), Some(&live));
    assert_eq!((cool.glow, cool.mark.as_ref()), (Some(1), r.mark(5)));
    assert_eq!(
        folded_summary(12..14, &Changes::default(), Some(&live)),
        FoldSummary::default()
    );
}

/// Review Focus 2: a reload that removes a folded block's first line, or shrinks the file
/// below a fold, opens it; the current line clears; nothing indexes past the end.
#[test]
fn reload_drops_folds_and_current_line_that_are_gone() {
    let new = ["// a", "// b", "fn a {", "    x", "}", "flat"];
    let outline = code_outline::outline(&new, false, LIMIT).expect("an outline");
    assert_eq!(outline.starting_at(2), Some(0));
    let set = |s: &[usize]| s.iter().copied().collect::<BTreeSet<usize>>();
    // Old line 0 moved down by 2 (followed); old 4 changed (opens); old 9 is past the
    // comparison's end (opens).
    let map = [Some(2), Some(3), Some(4), Some(5), None];
    assert_eq!(
        carry_folds(&set(&[0, 4, 9]), Some(&map), |_| true, &outline),
        set(&[2])
    );
    // A start that lands where the new outline has no block opens.
    assert_eq!(
        carry_folds(&set(&[1]), Some(&map), |_| true, &outline),
        set(&[])
    );
    // No comparison: kept where its line is the same, and never past the new end.
    let same = |l: usize| l < new.len() && l == 2;
    assert_eq!(carry_folds(&set(&[2, 40]), None, same, &outline), set(&[2]));
    // The current line: gone with its line, or past the new end.
    assert_eq!(carry_line(Some(&map), 4, |_| true), None);
    assert_eq!(carry_line(None, 40, same), None);
}

/// A fold at (0-based) line 11 hiding 12..36: the row after it is line 36, drawn `37`; in
/// Diff mode nothing is folded.
#[test]
fn numbers_skip_hidden_lines() {
    let mut lines = vec!["a"; 11];
    lines.push("fn a {");
    lines.extend(["    x"; 23]);
    lines.push("}");
    lines.extend(["b"; 4]);
    let mut doc = doc(&lines.join("\n"));
    let slices: Vec<&str> = lines.clone();
    doc.outline = code_outline::outline(&slices, false, LIMIT).map(Arc::new);
    let folded: BTreeSet<usize> = [11].into();
    let map = FileTab::row_map_of(&doc, FileMode::Plain, None, 10.0, &folded, None, false, &[]);
    assert_eq!(map.row(11), Some(Row::Line { line: 11, cell0: 0 }));
    assert_eq!(map.row(12), Some(Row::Line { line: 36, cell0: 0 }));
    assert_eq!(map.hidden_after(11).len(), 24, "the pill's 24 lines");
    assert_eq!(map.len(), 40 - 24);
    // Wrap on: the same lines hidden.
    let wrapped = FileTab::row_map_of(
        &doc,
        FileMode::Plain,
        Some(80),
        10.0,
        &folded,
        None,
        false,
        &[],
    );
    assert_eq!(wrapped.row(12), Some(Row::Line { line: 36, cell0: 0 }));
    // Not in Diff mode.
    let diff = FileTab::row_map_of(&doc, FileMode::Diff, None, 10.0, &folded, None, false, &[]);
    assert_eq!(diff.row(12), Some(Row::Line { line: 12, cell0: 0 }));
}

/// The fold column, 14 pt, between the numbers and the marks' column (numbers · fold ·
/// marks · bar · text).
#[test]
fn the_fold_column_sits_between_the_numbers_and_the_marks() {
    let plain = |marks, folds| {
        columns(
            8.0,
            Gutter::Plain {
                digits: 2,
                marks,
                folds,
            },
        )
    };
    let (none, fold, both) = (plain(false, false), plain(false, true), plain(true, true));
    assert_eq!(none.fold_left, None);
    assert_eq!(fold.fold_left, Some(32.0 + 5.0));
    assert_eq!(fold.bar_left, none.bar_left + 14.0);
    assert_eq!(fold.text_left, none.text_left + 14.0);
    assert_eq!(both.fold_left, Some(37.0));
    assert_eq!(both.marks_left, Some(37.0 + 14.0));
    assert_eq!(both.text_left, none.text_left + 14.0 + 16.0);
}

/// Ruling: a change or a deletion edge under a fold is hit on the folded line's row.
#[test]
#[allow(clippy::single_range_in_vec_init)] // one fold
fn a_press_on_a_folded_line_s_bar_finds_its_hidden_change() {
    // Line 2 folded, hiding 3..7: rows 0 1 2 | 7 8 9.
    let map = RowMap::file(&[1; 10], None, &[3..7], &[], 10.0);
    let deleted_only = Changes {
        by_line: HashMap::new(),
        deleted: vec![5],
    };
    assert_eq!(
        bar_at_rows(25.0, &map, &deleted_only),
        Some((5, LineChange::DeletedAfter))
    );
    let (by_line, deleted) = bars(&[(5, LineChange::Added), (8, LineChange::DeletedAfter)]);
    let mixed = Changes { by_line, deleted };
    // The first hidden change: (1-based) line 5, added.
    assert_eq!(
        bar_at_rows(25.0, &map, &mixed),
        Some((5, LineChange::Added))
    );
    // The edge above line 7 (the next shown row) is drawn there, as before.
    let edge = Changes {
        by_line: HashMap::new(),
        deleted: vec![7],
    };
    assert_eq!(
        bar_at_rows(29.0, &map, &edge),
        Some((7, LineChange::DeletedAfter))
    );
    assert_eq!(bar_at_rows(15.0, &map, &edge), None);
}

/// M11ah: a file with `impl Session` holding `fn refresh` (the outline is by indentation, so
/// any words do) and `fn small` after it.
const PLACE_FIXTURE: &str = "impl Session {
    fn refresh {
        let a = 1;
        if a > 0 {
            a;
        }
    }
}

fn small {
    let b = 2;
}
";

fn place_outline(named: &[usize]) -> (Vec<&'static str>, Outline) {
    let lines: Vec<&str> = PLACE_FIXTURE.lines().collect();
    let mut outline =
        code_outline::outline(&lines, false, code_outline::LIMIT).expect("an outline");
    outline.name(named);
    (lines, outline)
}

fn words(crumbs: &[Crumb]) -> String {
    crumbs
        .iter()
        .map(|c| c.words.as_str())
        .collect::<Vec<_>>()
        .join(" \u{203a} ")
}

#[test]
fn crumbs_go_outer_to_inner_from_the_file() {
    let (lines, outline) = place_outline(&[0, 1, 9]);
    // A top line inside `fn refresh` (its `let`; inside the `if`, the unnamed `if` is not
    // a part).
    for top in [2, 4] {
        let c = crumbs("session.rs", &outline, |i| lines[i], top, false);
        assert_eq!(
            words(&c),
            "session.rs \u{203a} impl Session \u{203a} fn refresh"
        );
        assert_eq!(
            c.iter().map(|c| c.line).collect::<Vec<_>>(),
            [None, Some(0), Some(1)],
            "the file's name goes to the top; each part to its first line"
        );
    }
    // Outside every block: the file's name alone.
    let c = crumbs("session.rs", &outline, |i| lines[i], 8, false);
    assert_eq!(words(&c), "session.rs");
    // No names yet (the colours not in): every block holding it.
    let (lines, outline) = place_outline(&[]);
    let c = crumbs("session.rs", &outline, |i| lines[i], 4, false);
    assert_eq!(
        words(&c),
        "session.rs \u{203a} impl Session \u{203a} fn refresh \u{203a} if a > 0"
    );
}

#[test]
fn crumbs_follow_the_top_not_the_current_line() {
    // The breadcrumb is worked out from the line at the top (the place has no current
    // line among its inputs): two tops, two paths, whatever line is current.
    let (lines, outline) = place_outline(&[0, 1, 9]);
    let at = |top: usize| place_of("session.rs", &outline, |i| lines[i], (top, top), false);
    assert_eq!(
        words(&at(2).crumbs),
        "session.rs \u{203a} impl Session \u{203a} fn refresh"
    );
    assert_eq!(words(&at(10).crumbs), "session.rs \u{203a} fn small");
    // `top` and `under` differ (the sticky line's row): the breadcrumb takes `top`.
    let place = place_of("session.rs", &outline, |i| lines[i], (8, 10), false);
    assert_eq!(words(&place.crumbs), "session.rs");
    assert_eq!(place.sticky, Some(Sticky::Line(9)));
}

#[test]
fn fit_crumbs_folds_outer_parts_first() {
    // Three parts, 60, 90 and 80 wide; " › " 20, "…" 15.
    let widths = [60.0, 90.0, 80.0];
    let fit = |room: f32| fit_crumbs(&widths, room, 15.0, 20.0);
    // All: 230 + 2 × 20 = 270.
    assert_eq!(fit(300.0), [Some(0), Some(1), Some(2)]);
    assert_eq!(fit(270.0), [Some(0), Some(1), Some(2)]);
    // The file's name into "…": 15 + 90 + 80 + 40 = 225.
    assert_eq!(fit(260.0), [None, Some(1), Some(2)]);
    // Narrow: "… › fn refresh", 15 + 20 + 80 = 115.
    assert_eq!(fit(120.0), [None, Some(2)]);
    // Very narrow: the last part still (cut where it is drawn).
    assert_eq!(fit(50.0), [Some(2)]);
    assert_eq!(fit(0.0), [Some(2)]);
    // One part, or none.
    assert_eq!(fit_crumbs(&[500.0], 10.0, 15.0, 20.0), [Some(0)]);
    assert!(fit_crumbs(&[], 10.0, 15.0, 20.0).is_empty());
}

#[test]
fn reveal_top_leaves_room_for_the_sticky_line() {
    assert_eq!(reveal_top(40, |_| true), 36);
    assert_eq!(reveal_top(40, |_| false), 37);
    // Asked with the row it would put at the top.
    assert_eq!(reveal_top(40, |r| r == 37), 36);
    assert_eq!(reveal_top(40, |r| r != 37), 37);
    // Near the top: from the first row.
    assert_eq!(reveal_top(2, |_| true), 0);
    assert_eq!(reveal_top(3, |_| true), 0);
    assert_eq!(reveal_top(0, |_| false), 0);
}

#[test]
fn the_sticky_line_is_none_at_its_own_first_line() {
    let (lines, outline) = place_outline(&[0, 1, 9]);
    let sticky =
        |under: usize| place_of("session.rs", &outline, |i| lines[i], (under, under), false).sticky;
    // At `impl Session`'s own first line: nothing above to pin.
    assert_eq!(sticky(0), None);
    // At `fn refresh`'s first line: not itself, the block above holding it (impl).
    assert_eq!(sticky(1), Some(Sticky::Line(0)));
    // Inside `fn refresh` (the `if` is not named): fn refresh.
    assert_eq!(sticky(2), Some(Sticky::Line(1)));
    assert_eq!(sticky(4), Some(Sticky::Line(1)));
    // Between blocks, and at `fn small`'s first line: none.
    assert_eq!(sticky(8), None);
    assert_eq!(sticky(9), None);
    assert_eq!(sticky(10), Some(Sticky::Line(9)));
}
