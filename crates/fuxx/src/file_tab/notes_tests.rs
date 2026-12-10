use super::*;
use crate::edit_ledger_global::agent_mark_for;

fn placed(id: u64, under: usize) -> Placed {
    Placed {
        note: Note {
            id,
            agent: agent_mark_for("claude"),
            clock: "10:42".into(),
            reason: "why".into(),
            reason_key: format!("a1:{id}").into(),
            anchor: Arc::new(vec!["x".into()]),
            hint: under,
        },
        under,
    }
}

fn span(under: usize, rows: usize, note: usize) -> NoteSpan {
    NoteSpan { under, rows, note }
}

/// `lines` wrapped lines whose last one stays clear of "less" (open: as many rows).
fn n(lines: usize) -> Shaped {
    Shaped { lines, open: lines }
}

#[test]
fn note_spans_fold_to_two_rows_and_open_to_all() {
    let notes = [placed(7, 4), placed(9, 10)];
    let none = HashSet::new();
    // Five lines folded: two rows; one line: one row (no "more").
    let spans = note_spans(&notes, &[n(5), n(1)], &none, Some);
    assert_eq!(spans, [span(4, 2, 0), span(10, 1, 1)]);
    // Opened (by id): all five.
    let open = HashSet::from([7]);
    let spans = note_spans(&notes, &[n(5), n(1)], &open, Some);
    assert_eq!(spans, [span(4, 5, 0), span(10, 1, 1)]);
    // A note opened that has one line: still one.
    let open = HashSet::from([7, 9]);
    assert_eq!(
        note_spans(&notes, &[n(5), n(1)], &open, Some)[1],
        span(10, 1, 1)
    );
    assert_eq!(
        (
            note_rows(n(5), false),
            note_rows(n(5), true),
            note_rows(n(1), false)
        ),
        (2, 5, 1)
    );
    assert_eq!((note_rows(n(2), false), note_rows(n(0), true)), (2, 0));
    // Fix round 1: its last line under "less": open, one row more; folded, still two.
    let under_less = Shaped { lines: 5, open: 6 };
    let spans = note_spans(&notes, &[under_less, n(1)], &HashSet::from([7]), Some);
    assert_eq!(spans[0], span(4, 6, 0));
    assert_eq!(note_rows(under_less, false), 2);
    // A note not shaped yet: no span.
    assert_eq!(note_spans(&notes, &[n(3)], &none, Some), [span(4, 2, 0)]);
    // Sorted by the row they are under, whatever order they came in.
    let swapped = [placed(9, 10), placed(7, 4)];
    let spans = note_spans(&swapped, &[n(1), n(5)], &none, Some);
    assert_eq!(spans, [span(4, 2, 1), span(10, 1, 0)]);
}

#[test]
fn note_spans_in_diff_follow_the_new_line() {
    let row = |kind, old, new| DiffRow { kind, old, new };
    // Old line 43 removed, new 43 and 44 added; new line 45 unchanged (old 44).
    let rows = [
        row(RowKind::Same, Some(42), Some(42)),
        row(RowKind::Removed, Some(43), None),
        row(RowKind::Added, None, Some(43)),
        row(RowKind::Added, None, Some(44)),
        row(RowKind::Same, Some(44), Some(45)),
    ];
    // 0-based file line 43 is new line 44: row 3; 44 is new 45: row 4.
    let notes = [placed(1, 43), placed(2, 44), placed(3, 90)];
    let at = under_rows(&rows, &notes);
    assert_eq!(at.get(&43), Some(&3));
    assert_eq!(at.get(&44), Some(&4));
    assert_eq!(at.get(&90), None, "a line the diff doesn't show");
    let shaped = [n(1), n(3), n(1)];
    let spans = note_spans(&notes, &shaped, &HashSet::new(), |u| at.get(&u).copied());
    assert_eq!(spans, [span(3, 1, 0), span(4, 2, 1)], "none: no span");
    // A removed-only neighbourhood: the old line's row has no new number.
    let removed = [row(RowKind::Removed, Some(44), None)];
    assert!(under_rows(&removed, &[placed(1, 43)]).is_empty());
}

/// Fix round 1: "less" sits at the end of an open note's last row, `NOTE_MORE_GAP` plus its
/// width; a last line that runs into that box gets a row of its own for "less".
#[test]
fn less_takes_a_row_of_its_own_when_the_last_line_runs_under_it() {
    let gap = code::NOTE_MORE_GAP;
    let (room, label) = (600.0, 26.0);
    let edge = room - label - gap;
    // Clear of the box: as many rows as lines.
    assert_eq!(open_rows(5, edge - 1.0, room, label), 5);
    assert_eq!(open_rows(5, edge, room, label), 5, "touching is clear");
    // Into the box, or a full last line: one row more.
    assert_eq!(open_rows(5, edge + 0.5, room, label), 6);
    assert_eq!(open_rows(3, room, room, label), 4);
    // Two lines or fewer have no "less": never more rows.
    assert_eq!(open_rows(2, room, room, label), 2);
    assert_eq!(open_rows(1, room, room, label), 1);
}

#[test]
fn notes_pill_words_one_two_both() {
    assert_eq!(notes_pill_words(&[]), None);
    assert_eq!(
        notes_pill_words(&["claude"]).as_deref(),
        Some("1 note from claude")
    );
    assert_eq!(
        notes_pill_words(&["claude", "claude"]).as_deref(),
        Some("2 notes from claude")
    );
    assert_eq!(
        notes_pill_words(&["agy", "agy", "agy"]).as_deref(),
        Some("3 notes from agy")
    );
    assert_eq!(
        notes_pill_words(&["claude", "agy"]).as_deref(),
        Some("2 notes")
    );
}

#[test]
fn next_note_below_the_view_else_the_first() {
    assert_eq!(next_note(&[], 100.0), None);
    // The first note whose top is at or below the view's bottom.
    assert_eq!(next_note(&[10.0, 90.0, 150.0, 400.0], 100.0), Some(2));
    assert_eq!(next_note(&[10.0, 100.0, 150.0], 100.0), Some(1));
    // None below: wrap to the first.
    assert_eq!(next_note(&[10.0, 90.0], 100.0), Some(0));
    assert_eq!(next_note(&[50.0], 100.0), Some(0));
}

#[test]
fn note_prefix_is_agent_clock_dash() {
    let p = placed(1, 0);
    assert_eq!(note_prefix(&p.note), "claude \u{b7} 10:42 \u{2014} ");
    let mut agy = p.note.clone();
    agy.agent = agent_mark_for("agy");
    agy.clock = "09:05".into();
    assert_eq!(note_prefix(&agy), "agy \u{b7} 09:05 \u{2014} ");
}
