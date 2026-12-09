use super::*;
use crate::code_outline::{LIMIT, outline};

/// Rows from letters: `s` unchanged, `a` added, `r` removed, numbered as git would.
fn rows_of(kinds: &str) -> Vec<DiffRow> {
    let (mut old, mut new) = (1, 1);
    kinds
        .chars()
        .map(|c| {
            let row = match c {
                's' => DiffRow {
                    kind: RowKind::Same,
                    old: Some(old),
                    new: Some(new),
                },
                'a' => DiffRow {
                    kind: RowKind::Added,
                    old: None,
                    new: Some(new),
                },
                'r' => DiffRow {
                    kind: RowKind::Removed,
                    old: Some(old),
                    new: None,
                },
                _ => panic!("{c}"),
            };
            if row.old.is_some() {
                old += 1;
            }
            if row.new.is_some() {
                new += 1;
            }
            row
        })
        .collect()
}

fn s(n: usize) -> String {
    "s".repeat(n)
}

#[test]
fn a_change_gets_three_lines_of_context() {
    // 10 unchanged, a removed and an added row, 10 unchanged.
    let rows = rows_of(&format!("{}ra{}", s(10), s(10)));
    let g = group(&rows);
    assert_eq!(g.cards.len(), 1);
    let card = &g.cards[0];
    assert_eq!(card.rows, 7..15);
    assert_eq!(card.changed, 10..12);
    assert_eq!(
        (card.added, card.removed, card.kind),
        (1, 1, CardKind::Both)
    );
    // At the file's ends the context is cut short.
    let g = group(&rows_of("as"));
    assert_eq!(g.cards[0].rows, 0..2);
    assert_eq!(g.cards[0].kind, CardKind::Added);
    assert_eq!(group(&rows_of("ssr")).cards[0].kind, CardKind::Removed);
}

#[test]
fn runs_whose_context_touches_share_a_card() {
    // Gap 6: the contexts (3 + 3) meet: one card.
    let g = group(&rows_of(&format!("a{}a", s(6))));
    assert_eq!(g.cards.len(), 1);
    assert_eq!(g.cards[0].changed, 0..8);
    assert_eq!((g.cards[0].added, g.cards[0].removed), (2, 0));
    // Gap 7: two cards with one plain row between (not folded: under 8).
    let g = group(&rows_of(&format!("a{}r", s(7))));
    assert_eq!(g.cards.len(), 2);
    assert_eq!(g.cards[0].rows, 0..4);
    assert_eq!(g.cards[1].rows, 5..9);
    assert!(g.stretches.is_empty());
}

#[test]
fn stretches_fold_from_eight_lines() {
    // 7 + 3 + 3 = 13 between the changes: a 7-row gap, shown.
    let g = group(&rows_of(&format!("a{}a", s(13))));
    assert_eq!(g.cards.len(), 2);
    assert!(g.stretches.is_empty());
    // 8 rows left: one stretch.
    let g = group(&rows_of(&format!("a{}a", s(14))));
    assert_eq!(
        g.stretches,
        [Stretch {
            rows: 4..12,
            new_start: Some(5)
        }]
    );
    // Before the first card and after the last too.
    let g = group(&rows_of(&format!("{}a{}", s(11), s(11))));
    assert_eq!(
        g.stretches,
        [
            Stretch {
                rows: 0..8,
                new_start: Some(1)
            },
            Stretch {
                rows: 15..23,
                new_start: Some(16)
            },
        ]
    );
    // 10 before: 7 left, shown.
    assert!(group(&rows_of(&format!("{}a", s(10)))).stretches.is_empty());
}

#[test]
fn a_new_or_deleted_file_is_one_card_with_nothing_folded() {
    let g = group(&rows_of(&"a".repeat(40)));
    assert_eq!(g.whole, Some(Whole::New));
    assert_eq!(g.cards.len(), 1);
    assert_eq!(g.cards[0].rows, 0..40);
    assert_eq!(g.cards[0].added, 40);
    assert!(g.stretches.is_empty());
    let g = group(&rows_of(&"r".repeat(20)));
    assert_eq!(g.whole, Some(Whole::Deleted));
    assert_eq!((g.cards.len(), g.cards[0].removed), (1, 20));
    assert_eq!(group(&rows_of("sa")).whole, None);
    assert_eq!(group(&[]), Grouped::default());
}

/// A side's lines and its outline, named on `named`.
fn side<'a>(lines: &[&'a str], named: &[usize]) -> (Outline, Vec<&'a str>) {
    let mut o = outline(lines, false, LIMIT).expect("an outline");
    o.name(named);
    (o, lines.to_vec())
}

#[test]
fn titles_name_the_innermost_named_block() {
    // New lines 1..=60: `impl Session {` (named) on line 30, `fn refresh() {` (named) on
    // 35 holding an `if` block; the change's added rows on lines 43..=54.
    let mut new_lines = vec!["x"; 60];
    new_lines[29] = "impl Session {";
    new_lines[34] = "    fn refresh(&mut self) {";
    for l in &mut new_lines[35..58] {
        *l = "        if token.expired() {";
    }
    new_lines[35] = "        if token.expired() {";
    for l in &mut new_lines[36..57] {
        *l = "            go();";
    }
    new_lines[57] = "        }";
    new_lines[58] = "    }";
    new_lines[59] = "}";
    let (new_o, new_l) = side(&new_lines, &[29, 34]);
    // 42 unchanged, a removed row, 12 added (new lines 43..=54), one unchanged, 2 removed,
    // 4 unchanged: one card from new line 40 (context) to 58.
    let rows = rows_of(&format!("{}r{}srr{}", s(42), "a".repeat(12), s(4)));
    let g = group(&rows);
    let t = title(
        &g.cards[0],
        &rows,
        g.whole,
        Some((&new_o, &new_l)),
        None,
        false,
    );
    assert_eq!(t.name, "fn refresh(&mut self)");
    assert_eq!(t.counts_words(), "+12 \u{2212}3");
    assert_eq!(t.lines_words().as_deref(), Some("lines 40\u{2013}58"));
    assert_eq!(t.separator(), "  ");
}

#[test]
fn a_removal_only_titles_from_the_old_side() {
    let old_lines = ["fn keep() {", "    a();", "    b();", "}", "x"];
    let (old_o, old_l) = side(&old_lines, &[0]);
    let rows = rows_of("ssrss");
    let g = group(&rows);
    let t = title(
        &g.cards[0],
        &rows,
        g.whole,
        None,
        Some((&old_o, &old_l)),
        false,
    );
    assert_eq!(t.name, "fn keep()");
    assert_eq!(t.counts_words(), "\u{2212}1");
    assert_eq!(t.lines, Some((1, 4)));
}

#[test]
fn outside_any_block_reads_top_level() {
    let new_lines = ["use a;", "use b;", "fn x() {", "    y();", "}"];
    let (new_o, new_l) = side(&new_lines, &[2]);
    let rows = rows_of("sassss");
    let g = group(&rows);
    let t = title(
        &g.cards[0],
        &rows,
        g.whole,
        Some((&new_o, &new_l)),
        None,
        false,
    );
    assert_eq!(t.name, "Top level");
    // No outline at all: the same.
    let t = title(&g.cards[0], &rows, g.whole, None, None, false);
    assert_eq!(t.name, "Top level");
}

#[test]
fn whole_file_titles() {
    let rows = rows_of(&"a".repeat(120));
    let g = group(&rows);
    let t = title(&g.cards[0], &rows, g.whole, None, None, false);
    let words = format!("{}{}{}", t.name, t.separator(), t.counts_words());
    assert_eq!(words, "New file \u{b7} +120");
    assert_eq!(t.lines_words(), None);
    let rows = rows_of(&"r".repeat(80));
    let g = group(&rows);
    let t = title(&g.cards[0], &rows, g.whole, None, None, false);
    let words = format!("{}{}{}", t.name, t.separator(), t.counts_words());
    assert_eq!(words, "Deleted file \u{b7} \u{2212}80");
    // Over 999: with thousands.
    let rows = rows_of(&"a".repeat(1200));
    let g = group(&rows);
    let t = title(&g.cards[0], &rows, g.whole, None, None, false);
    assert_eq!(t.counts_words(), "+1,200");
}

#[test]
fn unchanged_words_say_how_many() {
    assert_eq!(
        unchanged_words(36),
        "\u{22ef} 36 unchanged lines \u{2014} click to show"
    );
    assert_eq!(
        unchanged_words(1234),
        "\u{22ef} 1,234 unchanged lines \u{2014} click to show"
    );
}

/// Rows for `kinds` and a line per row from `texts` (one per row, in order).
fn marks_of(
    kinds: &str,
    texts: &[&str],
    limit: Duration,
) -> Option<HashMap<usize, Vec<Range<usize>>>> {
    let rows = rows_of(kinds);
    let g = group(&rows);
    let widths: Vec<usize> = texts.iter().map(|t| t.chars().count()).collect();
    word_marks(&rows, texts, &widths, &g.cards, limit)
}

fn marked<'a>(
    text: &'a str,
    marks: &HashMap<usize, Vec<Range<usize>>>,
    row: usize,
) -> Vec<&'a str> {
    marks
        .get(&row)
        .map(|v| v.iter().map(|r| &text[r.clone()]).collect())
        .unwrap_or_default()
}

#[test]
fn pairs_uneven_runs_pad_the_shorter_side() {
    let rows = rows_of("srrra");
    assert_eq!(
        pair(&rows, 0..5),
        vec![
            (Some(0), Some(0)),
            (Some(1), Some(4)),
            (Some(2), None),
            (Some(3), None)
        ]
    );
    // More added than removed: padded the other way; a later run pairs on its own.
    let rows = rows_of("raasra");
    assert_eq!(
        pair(&rows, 0..6),
        vec![
            (Some(0), Some(1)),
            (None, Some(2)),
            (Some(3), Some(3)),
            (Some(4), Some(5))
        ]
    );
}

#[test]
fn only_the_changed_word_is_marked() {
    let (old, new) = ("let token = old();", "let token = fresh();");
    let marks = marked_pair(old, new);
    assert_eq!(marked(old, &marks, 0), vec!["old"]);
    assert_eq!(marked(new, &marks, 1), vec!["fresh"]);
    assert_eq!(marks[&0].len(), 1);
    assert_eq!(marks[&1].len(), 1);
}

fn marked_pair(old: &str, new: &str) -> HashMap<usize, Vec<Range<usize>>> {
    marks_of("ra", &[old, new], WORD_LIMIT).expect("in time")
}

#[test]
fn lines_sharing_under_half_their_words_get_no_marks() {
    let marks = marked_pair("fn refresh(&self) -> Token {", "return cache.lookup(key);");
    assert!(marks.is_empty(), "{marks:?}");
}

#[test]
fn word_marks_sit_on_char_boundaries() {
    let (old, new) = ("let caf\u{e9} = 1;", "let caf\u{e9}s = 1;");
    let marks = marked_pair(old, new);
    for (row, text) in [(0, old), (1, new)] {
        for r in marks.get(&row).into_iter().flatten() {
            assert!(
                text.is_char_boundary(r.start) && text.is_char_boundary(r.end),
                "{r:?}"
            );
            assert!(r.start < r.end);
        }
    }
    // A pure insertion marks the word it grew; the old side has nothing to mark.
    assert_eq!(marked(new, &marks, 1), vec!["cafés"]);
    assert!(!marks.contains_key(&0));
    let (old, new) = ("caf\u{e9} = 1;", "caf\u{e8} = 1;");
    let marks = marked_pair(old, new);
    assert_eq!(marked(old, &marks, 0), vec!["caf\u{e9}"]);
    assert_eq!(marked(new, &marks, 1), vec!["caf\u{e8}"]);
    // A tab-indented line: the marks are byte ranges, tab untouched.
    let (old, new) = ("\t\tcall(old, 1);", "\t\tcall(fresh, 1);");
    let marks = marked_pair(old, new);
    assert_eq!(marked(old, &marks, 0), vec!["old"]);
    assert_eq!(marked(new, &marks, 1), vec!["fresh"]);
}

#[test]
fn long_lines_are_not_paired() {
    let long = format!("let x = {};", "a".repeat(crate::file_tab::LONG_LINE + 10));
    let new = format!("let y = {};", "a".repeat(crate::file_tab::LONG_LINE + 10));
    let rows = rows_of("ra");
    let g = group(&rows);
    let texts = [long.as_str(), new.as_str()];
    let widths: Vec<usize> = texts.iter().map(|t| t.chars().count()).collect();
    let marks = word_marks(&rows, &texts, &widths, &g.cards, WORD_LIMIT).unwrap();
    assert!(marks.is_empty());
}

#[test]
fn gave_up_gives_no_marks() {
    let texts = ["let token = old();", "let token = fresh();"];
    assert_eq!(marks_of("ra", &texts, Duration::ZERO), None);
}
