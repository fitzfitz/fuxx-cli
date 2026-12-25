use super::*;
use fuxx_ui::theme::tokens::reader::{MEASURE, OUTLINE_GAP, OUTLINE_W};

/// "On this page" shows as a column (plan-time call 13) from the prose column, the side
/// padding each side, the gap and the outline (784 pt with M11al's 28 pt padding).
#[test]
fn the_outline_column_shows_from_the_column_padding_gap_and_outline() {
    let from = MEASURE + 2.0 * TERMINAL_PADDING.0 + OUTLINE_GAP + OUTLINE_W;
    assert!(outline_fits(from));
    assert!(outline_fits(1200.0));
    assert!(!outline_fits(from - 1.0));
    assert!(!outline_fits(700.0));
}

/// A reload keeps the place by row, shifted by the change in front-matter rows (plan-time
/// call 4): front matter added is row + 1, removed row − 1 (not above 0), the offset kept
/// unless the row it was in (the front matter itself) is gone.
#[test]
fn a_reload_shifts_the_top_row_by_the_front_matter_change() {
    let at = |item_ix: usize, offset: f32| ListOffset {
        item_ix,
        offset_in_item: px(offset),
    };
    let got = |top: ListOffset, was, now| {
        let t = shifted_top(top, was, now);
        (t.item_ix, f32::from(t.offset_in_item))
    };
    assert_eq!(got(at(31, 5.0), 0, 1), (32, 5.0), "added");
    assert_eq!(got(at(32, 5.0), 1, 0), (31, 5.0), "removed");
    assert_eq!(got(at(7, 5.0), 1, 1), (7, 5.0), "kept");
    assert_eq!(got(at(0, 5.0), 0, 0), (0, 5.0), "none");
    assert_eq!(
        got(at(0, 40.0), 1, 0),
        (0, 0.0),
        "in the front matter, now gone"
    );
    assert_eq!(
        got(at(0, 40.0), 0, 1),
        (1, 40.0),
        "the first block, front matter added"
    );
}

/// The reading-progress line's share (M11ai Task 9): the scroll offset over the room to
/// scroll (content less the view), 0 at the top and 1 at the end, kept within 0..1; none
/// when the doc fits (no track).
#[test]
fn the_progress_share_is_the_offset_over_the_room_to_scroll() {
    let area = Bounds::new(point(px(0.0), px(40.0)), size(px(700.0), px(500.0)));
    let share = |content: f32, offset: f32| progress_of(Track::of_list(area, content, offset));
    assert_eq!(share(1500.0, 0.0), Some(0.0));
    assert_eq!(share(1500.0, 250.0), Some(0.25));
    assert_eq!(share(1500.0, 500.0), Some(0.5));
    assert_eq!(share(1500.0, 1000.0), Some(1.0));
    assert_eq!(share(1500.0, 1200.0), Some(1.0), "kept within 0..1");
    assert_eq!(share(1500.0, -30.0), Some(0.0), "kept within 0..1");
    assert_eq!(share(500.0, 0.0), None, "the doc fits");
    assert_eq!(share(300.0, 0.0), None, "the doc fits");
}
