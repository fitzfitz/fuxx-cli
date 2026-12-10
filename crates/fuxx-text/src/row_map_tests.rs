use super::*;

fn line(line: usize, cell0: usize) -> Option<Row> {
    Some(Row::Line { line, cell0 })
}

/// Each row as (line, its first cell).
fn listed(map: &RowMap) -> Vec<(usize, usize)> {
    (0..map.len())
        .map(|r| match map.row(r) {
            Some(Row::Line { line, cell0 }) => (line, cell0),
            other => panic!("row {r}: {other:?}"),
        })
        .collect()
}

#[test]
fn with_nothing_hidden_and_no_wrap_it_is_the_identity() {
    let map = RowMap::file(&[3, 10, 0, 5], None, &[], &[], 10.0);
    assert_eq!(map.len(), 4);
    for r in 0..4 {
        assert_eq!(map.row(r), line(r, 0));
        assert_eq!(map.top(r), r as f32 * 10.0);
        assert_eq!(map.first_row(r), Some(r));
    }
    assert_eq!(map.row(4), None);
    assert_eq!(map.top(4), 40.0);
    assert_eq!(map.top(9), 40.0, "past the end: the height");
    assert_eq!(map.height(), 40.0);
    assert_eq!(map.columns(), None);
    // After the last line: the row count (lines deleted at the end).
    assert_eq!(map.first_row(4), Some(4));
    // Empty ranges hide nothing.
    let empty = RowMap::file(&[1, 1], None, &[1..1], &[], 10.0);
    assert_eq!(listed(&empty), [(0, 0), (1, 0)]);
    // A fractional row height: the same tops as the row count times it.
    let odd = RowMap::file(&[1; 50], None, &[], &[], 18.000_002);
    assert_eq!(odd.top(37), 18.000_002 * 37.0);
}

/// M11x part 2's `visual_rows` / `first_rows` cases, now the map's.
#[test]
fn wrapped_lines_take_their_rows() {
    let map = RowMap::file(&[3, 10, 0], Some(4), &[], &[], 10.0);
    assert_eq!(listed(&map), [(0, 0), (1, 0), (1, 4), (1, 8), (2, 0)]);
    // Each line's first row, and after the last line the row count.
    let first: Vec<_> = (0..=3).map(|i| map.first_row(i)).collect();
    assert_eq!(first, [Some(0), Some(1), Some(4), Some(5)]);
    assert_eq!(map.columns(), Some(4));
    assert_eq!((map.top(2), map.top(4), map.height()), (20.0, 40.0, 50.0));
    // Without Wrap, a row a line.
    let plain = RowMap::file(&[3, 10], None, &[], &[], 10.0);
    assert_eq!(listed(&plain), [(0, 0), (1, 0)]);
    assert_eq!(
        (plain.first_row(0), plain.first_row(1), plain.first_row(2)),
        (Some(0), Some(1), Some(2))
    );
    // Exactly full: no empty row after it.
    assert_eq!(
        listed(&RowMap::file(&[8], Some(4), &[], &[], 10.0)),
        [(0, 0), (0, 4)]
    );
    // No room at all is one column.
    let narrow = RowMap::file(&[2], Some(0), &[], &[], 10.0);
    assert_eq!(listed(&narrow), [(0, 0), (0, 1)]);
    assert_eq!(narrow.columns(), Some(1));
    // Listed tops are the identity's: the row count times a fractional row height.
    let odd = RowMap::file(&[1; 50], Some(4), &[], &[], 18.000_002);
    assert_eq!(odd.top(37), 18.000_002 * 37.0);
    assert_eq!(odd.height(), 18.000_002 * 50.0);
}

/// Final review: a file's hidden runs are held by the folded line before them (its first
/// row with Wrap), touching runs as one; a hidden line's row is its fold's.
#[test]
fn a_files_hidden_lines_are_held_by_their_fold() {
    let map = RowMap::file(
        &[1, 9, 1, 1, 1, 1, 1, 1],
        Some(4),
        &[2..4, 4..5, 6..8],
        &[],
        10.0,
    );
    // Rows: line 0, line 1 (3 rows: 1..4), line 5 (row 4).
    assert_eq!(map.held(), [(2..5, 1), (6..8, 4)]);
    assert_eq!(map.row_holding(3), Some(1), "hidden: its fold's first row");
    assert_eq!(map.row_holding(7), Some(4));
    assert_eq!(map.row_holding(5), Some(4), "shown: its own");
    assert_eq!(map.lines_held_at(1), Some(2..5));
    assert_eq!(map.lines_held_at(2), None);
    assert!(
        RowMap::file(&[1; 4], None, &[], &[], 10.0)
            .held()
            .is_empty()
    );
    assert!(
        RowMap::file(&[1; 4], Some(4), &[], &[], 10.0)
            .held()
            .is_empty()
    );
}

#[test]
fn hidden_lines_have_no_row() {
    let map = RowMap::file(&[1; 10], None, &[3..7], &[], 10.0);
    assert_eq!(map.len(), 6);
    assert_eq!(map.first_row(2), Some(2));
    assert_eq!(map.first_row(3), None);
    assert_eq!(map.first_row(5), None);
    assert_eq!(map.first_row(6), None);
    assert_eq!(map.first_row(7), Some(3));
    assert_eq!(map.row(3), line(7, 0));
    assert_eq!(map.first_row(10), Some(6));
    assert_eq!(map.height(), 60.0);
    // Out of order, overlapping and running past the end: each line hidden once.
    #[allow(clippy::reversed_empty_ranges)]
    let map = RowMap::file(&[1; 10], None, &[8..20, 3..5, 4..7, 6..2], &[], 10.0);
    assert_eq!(listed(&map), [(0, 0), (1, 0), (2, 0), (7, 0)]);
    assert_eq!(map.first_row(10), Some(4));
    // With Wrap: a shown line keeps all its rows.
    let wrapped = RowMap::file(&[2, 9, 9, 2], Some(4), &[1..2], &[], 10.0);
    assert_eq!(listed(&wrapped), [(0, 0), (2, 0), (2, 4), (2, 8), (3, 0)]);
    assert_eq!(wrapped.first_row(3), Some(4));
}

/// Review Focus 5: a press below hidden lines, with Wrap on, lands on the row drawn there.
#[test]
fn row_at_finds_the_row_drawn_at_y_with_hidden_lines_and_titles() {
    // Rows: 0 | 1 1 1 | (2, 3 hidden) 4 | 5 5.
    let map = RowMap::file(&[2, 10, 2, 2, 2, 8], Some(4), &[2..4], &[], 10.0);
    assert_eq!(
        listed(&map),
        [(0, 0), (1, 0), (1, 4), (1, 8), (4, 0), (5, 0), (5, 4)]
    );
    let at = |y: f32| map.row(map.row_at(y));
    assert_eq!(at(45.0), line(4, 0), "below the hidden lines: line 4");
    assert_eq!(at(40.0), line(4, 0), "its top edge");
    assert_eq!(at(39.9), line(1, 8));
    assert_eq!(at(25.0), line(1, 4));
    assert_eq!(at(55.0), line(5, 0));
    // Above the text: the first row; below it: the last.
    assert_eq!(map.row_at(-5.0), 0);
    assert_eq!(map.row_at(0.0), 0);
    assert_eq!(map.row_at(1000.0), 6);
    // The identity agrees.
    let plain = RowMap::file(&[1; 5], None, &[], &[], 10.0);
    assert_eq!(
        [-3.0, 0.0, 9.9, 10.0, 35.0, 49.9, 50.0, 400.0].map(|y| plain.row_at(y)),
        [0, 0, 0, 1, 3, 4, 4, 4]
    );
}

#[test]
fn rows_in_covers_partly_shown_rows() {
    let plain = RowMap::file(&[1; 10], None, &[], &[], 10.0);
    let listed = RowMap::file(&[1; 10], Some(4), &[], &[], 10.0);
    for map in [&plain, &listed] {
        assert_eq!(map.rows_in(15.0..35.0), 1..4);
        assert_eq!(map.rows_in(10.0..30.0), 1..3, "edges: no extra row");
        assert_eq!(map.rows_in(-5.0..5.0), 0..1);
        assert_eq!(map.rows_in(95.0..200.0), 9..10);
        assert_eq!(map.rows_in(100.0..150.0), 10..10, "past the end: none");
    }
    // Hidden lines: the rows shown, not the lines.
    let folded = RowMap::file(&[1; 10], None, &[2..8], &[], 10.0);
    assert_eq!(folded.rows_in(0.0..100.0), 0..4);
}

#[test]
fn a_shown_line_knows_the_lines_hidden_after_it() {
    let map = RowMap::file(&[1; 10], None, &[3..7, 8..10], &[], 10.0);
    assert_eq!(map.hidden_after(2), 3..7);
    assert_eq!(map.hidden_after(7), 8..10, "to the end");
    assert_eq!(map.hidden_after(0), 1..1);
    assert!(map.hidden_after(4).is_empty(), "a hidden line");
    assert!(map.hidden_after(30).is_empty(), "past the end");
    // With Wrap: after all of the line's rows.
    let wrapped = RowMap::file(&[9, 2, 2, 2], Some(4), &[1..3], &[], 10.0);
    assert_eq!(wrapped.hidden_after(0), 1..3);
    assert!(wrapped.hidden_after(3).is_empty());
    // The identity hides nothing.
    let plain = RowMap::file(&[1; 4], None, &[], &[], 10.0);
    assert!(plain.hidden_after(1).is_empty());
}

#[test]
fn change_starts_are_runs() {
    let mut by_line = HashMap::new();
    for l in [3, 4, 5, 9] {
        by_line.insert(l, LineChange::Changed);
    }
    assert_eq!(change_starts(&by_line, &[12], 20), [3, 9, 12]);
    // An edge at the end is held to the last line; one touching a run joins it.
    assert_eq!(change_starts(&by_line, &[20], 20), [3, 9, 19]);
    assert_eq!(change_starts(&by_line, &[6, 9], 20), [3, 9]);
    assert_eq!(change_starts(&by_line, &[3], 20), [3, 9]);
    assert!(change_starts(&by_line, &[], 0).is_empty());
}

#[test]
fn step_change_moves_from_the_current_line() {
    let starts = [3, 9, 12];
    assert_eq!(step_change(&starts, Some(3), 0, true), Some(9));
    assert_eq!(step_change(&starts, Some(5), 0, true), Some(9));
    assert_eq!(step_change(&starts, Some(9), 0, false), Some(3));
    assert_eq!(step_change(&starts, Some(10), 99, false), Some(9));
}

#[test]
fn step_change_from_the_top_without_one() {
    let starts = [3, 9, 12];
    assert_eq!(
        step_change(&starts, None, 9, true),
        Some(9),
        "at or after the top"
    );
    assert_eq!(step_change(&starts, None, 4, true), Some(9));
    assert_eq!(
        step_change(&starts, None, 9, false),
        Some(3),
        "before the top"
    );
    assert_eq!(step_change(&starts, None, 0, true), Some(3));
}

#[test]
fn step_change_stops_at_the_ends() {
    let starts = [3, 9, 12];
    assert_eq!(step_change(&starts, Some(12), 0, true), None);
    assert_eq!(step_change(&starts, Some(3), 0, false), None);
    assert_eq!(step_change(&starts, None, 13, true), None);
    assert_eq!(step_change(&starts, None, 3, false), None);
    assert_eq!(step_change(&[], None, 0, true), None);
}

/// The diff of `diff_cards`' tests: rows from letters (`s` unchanged, `a` added).
fn diff_rows(kinds: &str) -> Vec<crate::diff::rows::DiffRow> {
    use crate::diff::rows::{DiffRow, RowKind};
    let mut n = 0;
    kinds
        .chars()
        .map(|c| {
            n += 1;
            match c {
                'a' => DiffRow {
                    kind: RowKind::Added,
                    old: None,
                    new: Some(n),
                },
                _ => DiffRow {
                    kind: RowKind::Same,
                    old: Some(n),
                    new: Some(n),
                },
            }
        })
        .collect()
}

/// 11 unchanged, an added row, 14 unchanged, an added row, 11 unchanged: a stretch (0..8),
/// card 0 (8..15), a stretch (15..23), card 1 (23..30), a stretch (30..38).
fn two_cards() -> crate::diff::cards::Grouped {
    let rows = diff_rows(&format!(
        "{}a{}a{}",
        "s".repeat(11),
        "s".repeat(14),
        "s".repeat(11)
    ));
    let g = crate::diff::cards::group(&rows);
    assert_eq!(g.cards.len(), 2);
    assert_eq!(g.stretches.len(), 3);
    g
}

#[test]
fn diff_rows_have_titles_and_folded_stretches() {
    use crate::metrics::{CARD_GAP, CARD_TITLE};
    let g = two_cards();
    let widths = vec![1; 38];
    let layout = DiffLayout {
        grouped: &g,
        shown: &[false, false, false],
        closed: &[false, false],
        pairs: None,
    };
    let map = RowMap::diff(&widths, None, &layout, &[], 10.0);
    // ⋯ | title 0 | 8..15 | ⋯ | title 1 | 23..30 | ⋯
    let rows: Vec<Row> = (0..map.len()).filter_map(|r| map.row(r)).collect();
    assert_eq!(rows.len(), 1 + 1 + 7 + 1 + 1 + 7 + 1);
    assert_eq!(rows[0], Row::Unchanged { stretch: 0 });
    assert_eq!(rows[1], Row::Title { card: 0 });
    assert_eq!(rows[2], Row::Line { line: 8, cell0: 0 });
    assert_eq!(rows[9], Row::Unchanged { stretch: 1 });
    assert_eq!(rows[10], Row::Title { card: 1 });
    assert_eq!(rows[18], Row::Unchanged { stretch: 2 });
    // A stretch is one row; the first card's title CARD_TITLE tall, right under it; the
    // next card's CARD_GAP further down.
    assert_eq!(map.top(1), 10.0);
    assert_eq!(map.top(2), 10.0 + CARD_TITLE);
    assert_eq!(map.top(10) - map.top(9), 10.0 + CARD_GAP);
    assert_eq!(map.top(11) - map.top(10), CARD_TITLE);
    assert_eq!(map.height(), 17.0 * 10.0 + 2.0 * CARD_TITLE + CARD_GAP);
    assert_eq!(map.first_row(8), Some(2));
    assert_eq!(map.first_row(3), None, "folded");
    assert_eq!(map.row_holding(3), Some(0), "its stretch's row");
    assert_eq!(map.row_holding(8), Some(2));
}

#[test]
fn a_diff_s_cards_are_found_by_row() {
    let g = two_cards();
    let widths = vec![1; 38];
    let layout = DiffLayout {
        grouped: &g,
        shown: &[false, false, false],
        closed: &[false, false],
        pairs: None,
    };
    let map = RowMap::diff(&widths, None, &layout, &[], 10.0);
    assert_eq!(
        (map.title_row(1), map.card_rows(1)),
        (Some(10), Some(10..18))
    );
    assert_eq!(map.card_at(12), Some(1));
    assert_eq!(map.card_at(9), None);
    assert_eq!(map.cards_in(0..1), 0..0);
    assert_eq!(map.cards_in(0..11), 0..2);
    assert_eq!(map.cards_in(9..10), 1..1, "between them: none");
    assert_eq!(map.cards_in(5..12), 0..2);
    assert_eq!(
        RowMap::file(&[1], None, &[], &[], 10.0).cards_in(0..1),
        0..0
    );
    assert!(map.hidden_after(14).is_empty(), "no fold pill in a diff");
}

#[test]
fn a_shown_stretch_is_its_lines_and_a_closed_card_its_title() {
    let g = two_cards();
    let widths = vec![1; 38];
    let layout = DiffLayout {
        grouped: &g,
        shown: &[false, true, false],
        closed: &[true, false],
        pairs: None,
    };
    let map = RowMap::diff(&widths, None, &layout, &[], 10.0);
    let rows: Vec<Row> = (0..map.len()).filter_map(|r| map.row(r)).collect();
    assert_eq!(
        &rows[..4],
        [
            Row::Unchanged { stretch: 0 },
            Row::Title { card: 0 },
            Row::Line { line: 15, cell0: 0 },
            Row::Line { line: 16, cell0: 0 },
        ]
    );
    assert_eq!(rows.len(), 1 + 1 + 8 + 1 + 7 + 1);
    assert_eq!(map.first_row(9), None, "inside the closed card");
    assert_eq!(map.row_holding(9), Some(1), "its title's row");
    assert_eq!(map.lines_held_at(1), Some(8..15), "the closed card's lines");
    assert_eq!(map.lines_held_at(0), Some(0..8), "the stretch's lines");
    assert_eq!(map.lines_held_at(2), None, "a line's row");
    assert_eq!(map.card_rows(0), Some(1..2));
    // With Wrap, a line takes its rows inside a card.
    let mut wide = widths.clone();
    wide[8] = 9;
    let map = RowMap::diff(&wide, Some(4), &layout_all(&g), &[], 10.0);
    assert_eq!(map.row(2), Some(Row::Line { line: 8, cell0: 0 }));
    assert_eq!(map.row(4), Some(Row::Line { line: 8, cell0: 8 }));
    assert_eq!(map.columns(), Some(4));
}

fn layout_all(g: &crate::diff::cards::Grouped) -> DiffLayout<'_> {
    DiffLayout {
        grouped: g,
        shown: &[false, false, false],
        closed: &[false, false],
        pairs: None,
    }
}

/// Review Focus 5 in Diff mode: a press below titles and a folded stretch, Wrap on, lands
/// on the row drawn there.
#[test]
fn row_at_finds_rows_below_titles_and_stretches() {
    use crate::metrics::{CARD_GAP, CARD_TITLE};
    let g = two_cards();
    let mut widths = vec![1; 38];
    widths[24] = 9; // three rows at 4 columns
    let map = RowMap::diff(&widths, Some(4), &layout_all(&g), &[], 10.0);
    let at = |y: f32| map.row(map.row_at(y));
    assert_eq!(at(5.0), Some(Row::Unchanged { stretch: 0 }));
    assert_eq!(at(10.0 + CARD_TITLE - 0.1), Some(Row::Title { card: 0 }));
    assert_eq!(at(10.0 + CARD_TITLE), Some(Row::Line { line: 8, cell0: 0 }));
    // Card 1: its title after the ⋯ row and the gap, then line 23, then 24's three rows.
    let title1 = 10.0 + CARD_TITLE + 70.0 + 10.0 + CARD_GAP;
    assert_eq!(map.top(map.title_row(1).unwrap()), title1);
    assert_eq!(
        at(title1 - 1.0),
        Some(Row::Unchanged { stretch: 1 }),
        "the gap"
    );
    assert_eq!(
        at(title1 + CARD_TITLE + 5.0),
        Some(Row::Line { line: 23, cell0: 0 })
    );
    assert_eq!(
        at(title1 + CARD_TITLE + 25.0),
        Some(Row::Line { line: 24, cell0: 4 })
    );
    assert_eq!(
        at(title1 + CARD_TITLE + 45.0),
        Some(Row::Line { line: 25, cell0: 0 })
    );
    assert_eq!(map.rows_in(0.0..10.0 + CARD_TITLE), 0..2);
}

/// M11ah Task 11: side by side, each card's rows paired (`diff_cards::pair`): a removed and
/// an added line level, each half cut at the half's columns, the pair as tall as its
/// taller half (the shorter padded with none); rows outside the cards are a line on both
/// halves; both lines of a pair start on its first row.
#[test]
fn pairs_take_the_taller_half_when_wrapped() {
    use crate::diff::rows::{DiffRow, RowKind};
    let row = |kind, old, new| DiffRow { kind, old, new };
    // s s - + + s : a card over all six (too few to fold anything).
    let rows = vec![
        row(RowKind::Same, Some(1), Some(1)),
        row(RowKind::Same, Some(2), Some(2)),
        row(RowKind::Removed, Some(3), None),
        row(RowKind::Added, None, Some(3)),
        row(RowKind::Added, None, Some(4)),
        row(RowKind::Same, Some(4), Some(5)),
    ];
    let g = crate::diff::cards::group(&rows);
    assert_eq!(g.cards.len(), 1);
    let pairs: Vec<CardPairs> = g
        .cards
        .iter()
        .map(|c| crate::diff::cards::pair(&rows, c.rows.clone()))
        .collect();
    let layout = DiffLayout {
        grouped: &g,
        shown: &[],
        closed: &[false],
        pairs: Some(&pairs),
    };
    // The removed line 9 cells (3 rows at 4 columns), the first added 2 (1 row).
    let widths = [1, 1, 9, 2, 5, 1];
    let map = RowMap::diff(&widths, Some(4), &layout, &[], 10.0);
    let got: Vec<Row> = (0..map.len()).filter_map(|r| map.row(r)).collect();
    let both = |l: usize| Row::Pair {
        old: Some((l, 0)),
        new: Some((l, 0)),
    };
    assert_eq!(
        got,
        [
            Row::Title { card: 0 },
            both(0),
            both(1),
            Row::Pair {
                old: Some((2, 0)),
                new: Some((3, 0))
            },
            Row::Pair {
                old: Some((2, 4)),
                new: None
            },
            Row::Pair {
                old: Some((2, 8)),
                new: None
            },
            // The second added line (5 cells: 2 rows) faces an empty half.
            Row::Pair {
                old: None,
                new: Some((4, 0))
            },
            Row::Pair {
                old: None,
                new: Some((4, 4))
            },
            both(5),
        ]
    );
    assert_eq!(map.first_row(2), Some(3), "the removed line's first row");
    assert_eq!(map.first_row(3), Some(3), "level with it, the added one");
    assert_eq!(map.first_row(4), Some(6));
    assert_eq!(map.row_holding(5), Some(8));
    assert_eq!(map.card_rows(0), Some(0..9));
    assert_eq!(got[4].line(), Some(2));
    assert_eq!(got[6].line(), Some(4));
    assert_eq!(got[3].half(Half::New), Some((3, 0)));
    assert_eq!(got[4].half(Half::New), None);
    assert_eq!(Row::Title { card: 0 }.line(), None);
    // Without Wrap a pair is one row; a stretch outside the cards is a line on both halves.
    let map = RowMap::diff(&widths, None, &layout, &[], 10.0);
    assert_eq!(map.len(), 1 + 6 - 1);
    assert_eq!(
        map.row(3),
        Some(Row::Pair {
            old: Some((2, 0)),
            new: Some((3, 0))
        })
    );
    let g2 = two_cards();
    let pairs2: Vec<CardPairs> = g2
        .cards
        .iter()
        .map(|c| c.rows.clone().map(|l| (Some(l), Some(l))).collect())
        .collect();
    let layout = DiffLayout {
        grouped: &g2,
        shown: &[true, false, false],
        closed: &[false, false],
        pairs: Some(&pairs2),
    };
    let map = RowMap::diff(&[1; 38], None, &layout, &[], 10.0);
    assert_eq!(
        map.row(0),
        Some(both(0)),
        "a shown stretch's line, both halves"
    );
}

/// M11ah Task 11: a press on an empty half takes that side's nearest line: above (at its
/// end), else below (at its start), never past a title.
#[test]
fn an_empty_half_takes_the_nearest_line_of_its_side() {
    use crate::diff::rows::{DiffRow, RowKind};
    let row = |kind, old, new| DiffRow { kind, old, new };
    let rows = vec![
        row(RowKind::Same, Some(1), Some(1)),
        row(RowKind::Same, Some(2), Some(2)),
        row(RowKind::Removed, Some(3), None),
        row(RowKind::Added, None, Some(3)),
        row(RowKind::Added, None, Some(4)),
        row(RowKind::Same, Some(4), Some(5)),
    ];
    let g = crate::diff::cards::group(&rows);
    let pairs: Vec<CardPairs> = (g.cards.iter())
        .map(|c| crate::diff::cards::pair(&rows, c.rows.clone()))
        .collect();
    let layout = DiffLayout {
        grouped: &g,
        shown: &[],
        closed: &[false],
        pairs: Some(&pairs),
    };
    let widths = [1, 1, 9, 2, 5, 1];
    // Title | s0 | s1 | 2·3 | 2·_ | 2·_ | _·4 | _·4 | s5
    let map = RowMap::diff(&widths, Some(4), &layout, &[], 10.0);
    assert_eq!(map.nearest_on(4, Half::New), Some((3, true)));
    assert_eq!(map.nearest_on(6, Half::Old), Some((2, true)));
    assert_eq!(map.nearest_on(3, Half::Old), Some((2, true)), "its own");
    // A card starting with an added line: no old line above it (the title), the one below.
    let rows = vec![
        row(RowKind::Added, None, Some(1)),
        row(RowKind::Same, Some(1), Some(2)),
    ];
    let g = crate::diff::cards::group(&rows);
    let pairs: Vec<CardPairs> = (g.cards.iter())
        .map(|c| crate::diff::cards::pair(&rows, c.rows.clone()))
        .collect();
    let layout = DiffLayout {
        grouped: &g,
        shown: &[],
        closed: &[false],
        pairs: Some(&pairs),
    };
    let map = RowMap::diff(&[1, 1], None, &layout, &[], 10.0);
    assert_eq!(map.row(0), Some(Row::Title { card: 0 }));
    assert_eq!(map.nearest_on(1, Half::Old), Some((1, false)));
    assert_eq!(map.nearest_on(0, Half::Old), None, "a title has no half");
}

fn note(under: usize, rows: usize, note: usize) -> NoteSpan {
    NoteSpan { under, rows, note }
}

/// M11ag: a note's rows follow its line's, each a row tall; the lines below move down.
#[test]
fn note_rows_follow_their_line() {
    let map = RowMap::file(&[1; 10], None, &[], &[note(4, 2, 0)], 10.0);
    assert_eq!(map.len(), 12);
    assert_eq!(map.row(4), line(4, 0));
    assert_eq!(map.row(5), Some(Row::Note { note: 0, k: 0 }));
    assert_eq!(map.row(6), Some(Row::Note { note: 0, k: 1 }));
    assert_eq!(map.row(7), line(5, 0));
    assert_eq!(map.first_row(5), Some(7));
    assert_eq!(map.first_row(10), Some(12), "past the end: the row count");
    assert_eq!(map.top(7), 7.0 * 10.0);
    assert_eq!(map.height(), 120.0);
    assert_eq!(map.note_rows(0), Some(5..7));
    assert_eq!(map.note_rows(1), None, "no such note");
    // A note row shows no line and no half; its line is the one it is under.
    let row = map.row(5).unwrap();
    assert_eq!((row.line(), row.half(Half::Old)), (None, None));
    assert_eq!(
        [4, 5, 6, 7].map(|r| map.line_of(r)),
        [Some(4), Some(4), Some(4), Some(5)]
    );
    assert_eq!(map.line_of(12), None, "past the last row");
    assert!(map.hidden_after(4).is_empty(), "not folded");
    // Two notes, in order, under two lines.
    let map = RowMap::file(&[1; 4], None, &[], &[note(0, 1, 3), note(2, 1, 7)], 10.0);
    let rows: Vec<_> = (0..map.len()).filter_map(|r| map.row(r)).collect();
    assert_eq!(
        rows,
        [
            Row::Line { line: 0, cell0: 0 },
            Row::Note { note: 3, k: 0 },
            Row::Line { line: 1, cell0: 0 },
            Row::Line { line: 2, cell0: 0 },
            Row::Note { note: 7, k: 0 },
            Row::Line { line: 3, cell0: 0 },
        ]
    );
    assert_eq!(
        (map.note_rows(3), map.note_rows(7)),
        (Some(1..2), Some(4..5))
    );
    assert_eq!(map.line_of(4), Some(2));
}

/// M11ag: a note under a hidden line (a fold's) or past the last line has no rows.
#[test]
fn a_note_under_a_hidden_line_has_no_rows() {
    let map = RowMap::file(
        &[1; 10],
        None,
        &[3..7],
        &[note(5, 2, 0), note(10, 1, 1)],
        10.0,
    );
    assert_eq!(map.len(), 6);
    assert_eq!(map.note_rows(0), None);
    assert_eq!(map.note_rows(1), None);
    assert!((0..map.len()).all(|r| !matches!(map.row(r), Some(Row::Note { .. }))));
    assert_eq!(map.held(), [(3..7, 2)]);
    // Wrap off and nothing hidden, but a note: every row listed all the same.
    let map = RowMap::file(&[1; 3], None, &[], &[note(1, 1, 0)], 10.0);
    assert_eq!(map.len(), 4);
    assert_eq!(map.row(2), Some(Row::Note { note: 0, k: 0 }));
}

/// M11ag: a note under a folded line follows its row; the fold still knows its hidden
/// lines (the pill), stepping over the note's rows.
#[test]
fn a_note_under_a_fold_line_follows_it_and_hidden_after_skips_it() {
    let map = RowMap::file(&[1; 10], None, &[3..7], &[note(2, 2, 0)], 10.0);
    // 0 | 1 | 2 | note | note | 7 | 8 | 9
    assert_eq!(map.len(), 8);
    assert_eq!(map.note_rows(0), Some(3..5));
    assert_eq!(map.hidden_after(2), 3..7);
    assert_eq!(map.held(), [(3..7, 2)]);
    assert_eq!(map.row_holding(4), Some(2), "a hidden line: its fold's row");
    assert_eq!(map.lines_held_at(2), Some(3..7));
    assert_eq!(map.lines_held_at(3), None, "a note row holds nothing");
    assert_eq!(map.first_row(7), Some(5));
    // A fold to the end with a note under it.
    let map = RowMap::file(&[1; 10], None, &[8..10], &[note(7, 1, 0)], 10.0);
    assert_eq!(map.hidden_after(7), 8..10);
    assert_eq!(map.note_rows(0), Some(8..9));
}

/// M11ag: with Wrap, a note follows its line's last row.
#[test]
fn note_rows_follow_a_wrapped_line() {
    let map = RowMap::file(&[1, 9, 1], Some(4), &[], &[note(1, 1, 0)], 10.0);
    let rows: Vec<_> = (0..map.len()).filter_map(|r| map.row(r)).collect();
    assert_eq!(
        rows,
        [
            Row::Line { line: 0, cell0: 0 },
            Row::Line { line: 1, cell0: 0 },
            Row::Line { line: 1, cell0: 4 },
            Row::Line { line: 1, cell0: 8 },
            Row::Note { note: 0, k: 0 },
            Row::Line { line: 2, cell0: 0 },
        ]
    );
    assert_eq!(map.first_row(2), Some(5));
    assert_eq!(map.line_of(4), Some(1));
    assert!(map.hidden_after(1).is_empty());
}

/// M11ag: Diff mode: a note follows its row unified, the whole pair side by side (inside
/// the card); none in a folded stretch or a closed card; a press on an empty half looks
/// past the note's rows.
#[test]
fn diff_note_rows_follow_the_row_and_the_pair() {
    use crate::diff::rows::{DiffRow, RowKind};
    let row = |kind, old, new| DiffRow { kind, old, new };
    let rows = vec![
        row(RowKind::Same, Some(1), Some(1)),
        row(RowKind::Same, Some(2), Some(2)),
        row(RowKind::Removed, Some(3), None),
        row(RowKind::Added, None, Some(3)),
        row(RowKind::Added, None, Some(4)),
        row(RowKind::Same, Some(4), Some(5)),
    ];
    let g = crate::diff::cards::group(&rows);
    let pairs: Vec<CardPairs> = (g.cards.iter())
        .map(|c| crate::diff::cards::pair(&rows, c.rows.clone()))
        .collect();
    let layout = |pairs| DiffLayout {
        grouped: &g,
        shown: &[],
        closed: &[false],
        pairs,
    };
    let widths = [1, 1, 9, 2, 5, 1];
    // Unified: title | 0 | 1 | 2 | 3 | note | 4 | 5.
    let map = RowMap::diff(&widths, None, &layout(None), &[note(3, 1, 0)], 10.0);
    assert_eq!(map.len(), 8);
    assert_eq!(map.row(4), line(3, 0));
    assert_eq!(map.row(5), Some(Row::Note { note: 0, k: 0 }));
    assert_eq!(map.row(6), line(4, 0));
    assert_eq!(map.card_rows(0), Some(0..8), "inside its card");
    assert_eq!(map.line_of(5), Some(3));
    // Side by side: title | 0 | 1 | 2·3 | 2·_ | 2·_ | note | _·4 | _·4 | 5.
    let map = RowMap::diff(
        &widths,
        Some(4),
        &layout(Some(&pairs)),
        &[note(3, 1, 0)],
        10.0,
    );
    assert_eq!(map.note_rows(0), Some(6..7));
    assert_eq!(
        map.row(7),
        Some(Row::Pair {
            old: None,
            new: Some((4, 0))
        })
    );
    assert_eq!(map.line_of(6), Some(3));
    assert_eq!(map.first_row(4), Some(7));
    assert_eq!(
        map.nearest_on(7, Half::Old),
        Some((2, true)),
        "past the note"
    );
    assert_eq!(
        map.nearest_on(6, Half::New),
        Some((3, true)),
        "the note's line"
    );
    // A note in a folded stretch or a closed card: no rows.
    let g = two_cards();
    let widths = vec![1; 38];
    let notes = [note(3, 1, 0), note(9, 1, 1), note(24, 1, 2)];
    let layout = DiffLayout {
        grouped: &g,
        shown: &[false, false, false],
        closed: &[true, false],
        pairs: None,
    };
    let map = RowMap::diff(&widths, None, &layout, &notes, 10.0);
    assert_eq!((map.note_rows(0), map.note_rows(1)), (None, None));
    let at = map.first_row(24).unwrap() + 1;
    assert_eq!(map.note_rows(2), Some(at..at + 1));
    assert_eq!(map.card_at(at), Some(1));
}

/// M11ag: presses and the rows in sight count note rows.
#[test]
fn row_at_and_rows_in_count_note_rows() {
    let map = RowMap::file(&[1; 10], None, &[], &[note(4, 2, 0)], 10.0);
    assert_eq!(
        [45.0, 55.0, 65.0, 70.0].map(|y| map.row_at(y)),
        [4, 5, 6, 7]
    );
    assert_eq!(map.row(map.row_at(75.0)), line(5, 0));
    assert_eq!(map.rows_in(45.0..75.0), 4..8);
    assert_eq!(map.row_at(1000.0), 11);
}

/// M11ag: Follow and reveals land on lines: each line's first row, its holding row and the
/// fold's lines are the same with notes.
#[test]
fn first_row_is_unchanged_by_notes() {
    let map = RowMap::file(&[1, 9, 1, 1, 1], Some(4), &[3..4], &[note(1, 2, 0)], 10.0);
    for l in [0, 1, 2, 4] {
        assert_eq!(map.row(map.first_row(l).unwrap()), line(l, 0), "line {l}");
        assert_eq!(map.row_holding(l), map.first_row(l));
    }
    assert_eq!(map.row_holding(3), map.first_row(2), "hidden: its fold's");
    assert_eq!(map.lines_held_at(map.first_row(2).unwrap()), Some(3..4));
}
