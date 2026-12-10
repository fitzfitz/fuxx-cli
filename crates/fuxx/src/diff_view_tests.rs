use super::*;
use crate::diff_model::{FileDiff, LineChange};

fn row(kind: RowKind, old: Option<usize>, new: Option<usize>) -> DiffRow {
    DiffRow { kind, old, new }
}
use RowKind::*;

const HEAD: &str = "diff --git a/f b/f\nindex 1..2 100644\n--- a/f\n+++ b/f\n";

#[test]
fn parse_diff_keeps_every_row_in_order() {
    let p = parse_diff(&format!("{HEAD}@@ -1,3 +1,4 @@\n a\n-b\n+B\n c\n+d\n"));
    assert_eq!(p.text, "a\nb\nB\nc\nd");
    assert_eq!(
        p.rows,
        vec![
            row(Same, Some(1), Some(1)),
            row(Removed, Some(2), None),
            row(Added, None, Some(2)),
            row(Same, Some(3), Some(3)),
            row(Added, None, Some(4)),
        ]
    );
}

#[test]
fn no_newline_markers_are_skipped() {
    let p = parse_diff(&format!(
        "{HEAD}@@ -1 +1 @@\n-a\n\\ No newline at end of file\n+b\n\\ No newline at end of file\n"
    ));
    assert_eq!(p.text, "a\nb");
    assert_eq!(p.rows.len(), 2);
}

#[test]
fn crlf_lines_lose_their_cr() {
    let p = parse_diff("@@ -0,0 +1 @@\n+a\r\n");
    assert_eq!(p.text, "a");
    assert_eq!(p.rows, vec![row(Added, None, Some(1))]);
    // A CR inside a line stays.
    assert_eq!(parse_diff("@@ -0,0 +1 @@\n+a\rb\r\n").text, "a\rb");
}

#[test]
fn two_hunks_have_a_gap_between() {
    let p = parse_diff(&format!("{HEAD}@@ -1 +1 @@\n-a\n+A\n@@ -9 +9 @@\n-i\n+I\n"));
    assert_eq!(
        p.rows,
        vec![
            row(Removed, Some(1), None),
            row(Added, None, Some(1)),
            row(Gap, None, None),
            row(Removed, Some(9), None),
            row(Added, None, Some(9)),
        ]
    );
    assert_eq!(p.text, "a\nA\n\ni\nI");
}

#[test]
fn a_deleted_file_is_all_removed() {
    let p = parse_diff("@@ -1,2 +0,0 @@\n-x\n-y\n");
    assert_eq!(
        p.rows,
        vec![row(Removed, Some(1), None), row(Removed, Some(2), None)]
    );
    assert_eq!(p.text, "x\ny");
}

#[test]
fn a_dash_dash_line_inside_a_hunk_is_content() {
    let p = parse_diff("@@ -1,2 +1,2 @@\n--- x\n+++ y\n");
    assert_eq!(p.text, "-- x\n++ y");
    assert_eq!(parse_diff(HEAD), Parsed::default());
    assert_eq!(parse_diff(""), Parsed::default());
}

#[test]
fn a_blank_context_line_without_its_space_still_counts() {
    // `diff.suppressBlankEmpty=true` drops the leading space of an empty context line.
    let p = parse_diff("@@ -1,3 +1,3 @@\n a\n\n-b\n+B\n");
    assert_eq!(
        p.rows,
        vec![
            row(Same, Some(1), Some(1)),
            row(Same, Some(2), Some(2)),
            row(Removed, Some(3), None),
            row(Added, None, Some(3)),
        ]
    );
    assert_eq!(p.text, "a\n\nb\nB");
}

#[test]
fn a_line_starting_with_a_non_ascii_char_does_not_panic() {
    let p = parse_diff("@@ -1 +1 @@\n\u{e9}x\n+\u{e9}y\n");
    // The unknown-prefix line is skipped; the next is a normal row.
    assert_eq!(p.rows, vec![row(Added, None, Some(1))]);
    assert_eq!(p.text, "\u{e9}y");
}

#[test]
fn all_added_numbers_every_line() {
    let p = all_added("x\ny\n");
    assert_eq!(
        p.rows,
        vec![row(Added, None, Some(1)), row(Added, None, Some(2))]
    );
    assert_eq!(p.text, "x\ny");
    assert!(all_added("").rows.is_empty());
    // No trailing newline, CRLF.
    assert_eq!(all_added("a\r\nb").text, "a\nb");
    assert_eq!(all_added("a\r\nb").rows.len(), 2);
}

#[test]
fn context_is_the_line_count_plus_one() {
    assert_eq!(context_for(0), 1);
    assert_eq!(context_for(10), 11);
}

#[test]
fn diff_outcome_cases() {
    assert!(matches!(
        diff_outcome(FileDiff::Unified(String::new()), None),
        Outcome::Same
    ));
    assert!(matches!(
        diff_outcome(FileDiff::Unified(HEAD.into()), None),
        Outcome::Same
    ));
    assert!(matches!(
        diff_outcome(FileDiff::AllAdded, None),
        Outcome::Same
    ));
    assert!(matches!(
        diff_outcome(FileDiff::Binary, Some("x")),
        Outcome::Binary
    ));
    match diff_outcome(FileDiff::AllAdded, Some("q\n")) {
        Outcome::Rows(p) => assert_eq!(p.rows, vec![row(Added, None, Some(1))]),
        _ => panic!("rows"),
    }
    match diff_outcome(FileDiff::Unified("@@ -1 +1 @@\n-a\n+b\n".into()), None) {
        Outcome::Rows(p) => assert_eq!(p.rows.len(), 2),
        _ => panic!("rows"),
    }
}

#[test]
fn sides_rebuild_old_and_new() {
    let p = parse_diff("@@ -1,3 +1,3 @@\n a\n-b\n+B\n c\n");
    assert_eq!(
        sides(&p),
        ("a\nb\nc\n".to_string(), "a\nB\nc\n".to_string())
    );
    assert_eq!(sides(&Parsed::default()), (String::new(), String::new()));
    // A gap contributes to neither side.
    let g = parse_diff("@@ -1 +1 @@\n-a\n+A\n@@ -9 +9 @@\n x\n");
    assert_eq!(sides(&g), ("a\nx\n".to_string(), "A\nx\n".to_string()));
}

#[test]
fn diff_spans_take_each_row_from_its_side() {
    let rgb = |n: u8| alacritty_terminal::vte::ansi::Rgb { r: n, g: n, b: n };
    let old: Vec<Vec<crate::highlight::Span>> = vec![vec![(0..1, rgb(1))], vec![(0..2, rgb(2))]];
    let new: Vec<Vec<crate::highlight::Span>> = vec![vec![(0..1, rgb(10))], vec![(0..3, rgb(11))]];
    let rows = [
        row(Removed, Some(2), None),
        row(Same, Some(3), Some(2)),
        row(Gap, None, None),
        row(Added, None, Some(1)),
        row(Added, None, Some(9)),
    ];
    let got = diff_spans(&rows, &old, &new);
    assert_eq!(got[0], old[1]);
    assert_eq!(got[1], new[1]);
    assert!(got[2].is_empty());
    assert_eq!(got[3], new[0]);
    assert!(got[4].is_empty());
}

#[test]
fn reveal_row_and_first_change() {
    let p = parse_diff("@@ -1,5 +1,6 @@\n a\n b\n-c\n-d\n+C\n+D\n+E\n f\n");
    // rows: 0 a, 1 b, 2 -c, 3 -d, 4 +C, 5 +D, 6 +E, 7 f
    assert_eq!(first_change(&p.rows), Some(2));
    assert_eq!(reveal_row(&p.rows, (3, LineChange::Changed)), Some(2));
    assert_eq!(reveal_row(&p.rows, (4, LineChange::Changed)), Some(5));
    assert_eq!(reveal_row(&p.rows, (5, LineChange::Added)), Some(6));
    assert_eq!(reveal_row(&p.rows, (2, LineChange::DeletedAfter)), Some(2));
    assert_eq!(reveal_row(&p.rows, (0, LineChange::DeletedAfter)), Some(0));
    assert_eq!(reveal_row(&p.rows, (99, LineChange::Changed)), None);
    let same = parse_diff("@@ -1,2 +1,2 @@\n a\n b\n");
    assert_eq!(first_change(&same.rows), None);
    assert_eq!(first_change(&[]), None);
    // A pure addition's own row.
    let add = parse_diff("@@ -1 +1,2 @@\n a\n+b\n");
    assert_eq!(reveal_row(&add.rows, (2, LineChange::Added)), Some(1));
}
