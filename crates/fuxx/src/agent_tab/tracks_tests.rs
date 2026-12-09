use super::*;
use crate::agent_steps::Glyph;
use crate::ui_tokens::chat;

#[test]
fn tracks_fall_back_to_rows_under_560() {
    assert!(!fits_tracks(559.0));
    assert!(fits_tracks(560.0));
    assert!(fits_tracks(1400.0));
}

#[test]
fn columns_sit_after_the_label_column() {
    assert_eq!(column_x(36, 36), chat::TRACK_LABEL_W);
    assert_eq!(column_x(37, 36), chat::TRACK_LABEL_W + chat::TRACK_COL_W);
}

#[test]
fn the_lane_snaps_to_six_columns() {
    assert_eq!(lane_width(1), 6.0 * chat::TRACK_COL_W);
    assert_eq!(lane_width(6), 6.0 * chat::TRACK_COL_W);
    assert_eq!(lane_width(7), 12.0 * chat::TRACK_COL_W);
    assert_eq!(lane_width(24), 24.0 * chat::TRACK_COL_W);
}

#[test]
fn a_click_elsewhere_clears_the_cursor() {
    // The 2026-11-25 chores: "the 'active' border is not removed when I clicked anywhere".
    let c = || {
        Some(TrackCursor {
            lead: "t1".into(),
            col: 2,
        })
    };
    assert_eq!(cursor_after_click(c(), false, false), None);
    assert_eq!(
        cursor_after_click(c(), true, false),
        c(),
        "a click on the tracks"
    );
    assert_eq!(
        cursor_after_click(c(), false, true),
        c(),
        "its call's detail open"
    );
    assert_eq!(cursor_after_click(None, false, false), None);
}

#[test]
fn the_cursor_moves_within_the_shown_columns() {
    assert_eq!(cursor_moved(None, 1, 36..60), 59);
    assert_eq!(cursor_moved(Some(36), -1, 36..60), 36);
    assert_eq!(cursor_moved(Some(59), 1, 36..60), 59);
    assert_eq!(cursor_moved(Some(40), 1, 36..60), 41);
}

/// Each call is a real icon (the 2026-11-24 chores: "change it into icon and make it easily
/// readable"): an eye reads, a magnifier searches, a pen edits, a terminal runs, a check
/// passed, an ✕ failed; the running arc is the call's own mark.
#[test]
fn a_band_shows_its_word_only_where_it_fits() {
    assert!(!fits_word("Ran", 1));
    assert!(fits_word("Ran", 2));
    assert!(!fits_word("Looking around", 4));
    assert!(fits_word("Looking around", 6));
}

#[test]
fn every_glyph_but_the_arc_has_an_icon() {
    use crate::icons::Icon;
    assert_eq!(
        [
            Glyph::Read,
            Glyph::Search,
            Glyph::Edit,
            Glyph::Script,
            Glyph::Command,
            Glyph::Passed,
            Glyph::Failed,
            Glyph::Planned,
            Glyph::Cleared,
            Glyph::Check,
        ]
        .map(glyph_icon),
        [
            Some(Icon::Eye),
            Some(Icon::Search),
            Some(Icon::FilePen),
            Some(Icon::Terminal),
            Some(Icon::Terminal),
            Some(Icon::Check),
            Some(Icon::Stop),
            Some(Icon::Stop),
            Some(Icon::Stop),
            Some(Icon::Circle),
        ]
    );
    assert_eq!(glyph_icon(Glyph::Running), None);
}
