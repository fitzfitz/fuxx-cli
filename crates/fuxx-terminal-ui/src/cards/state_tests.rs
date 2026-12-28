use super::*;

#[test]
fn card_point_maps_a_panel_pixel_to_its_grid_line() {
    // Row 0 of the region is line -40, at (100, 200); cells 8 x 17.
    let at = |x: f32, y: f32| card_point((x, y), (100.0, 200.0), Line(-40), (8.0, 17.0), 80);
    let (point, side) = at(100.0 + 5.0 * 8.0 + 2.0, 200.0 + 3.0 * 17.0 + 5.0);
    assert_eq!(
        (point.line, point.column, side),
        (Line(-37), Column(5), Side::Left)
    );
    let (point, side) = at(100.0 + 5.0 * 8.0 + 6.0, 200.0);
    assert_eq!(
        (point.line, point.column, side),
        (Line(-40), Column(5), Side::Right)
    );
    // Past the edges: the first and last columns.
    assert_eq!(at(10.0, 200.0).0.column, Column(0));
    assert_eq!(at(10_000.0, 200.0).0.column, Column(79));
}

#[test]
fn typing_snaps_the_column_to_the_bottom() {
    let mut state = CardsState {
        scroll: 340.0,
        max_scroll: 900.0,
        ..CardsState::default()
    };
    state.typed();
    assert_eq!(state.scroll, 0.0);
}

#[test]
fn elapsed_words() {
    let words = running_words("npm test", std::time::Duration::from_secs(75));
    assert_eq!(words, "\u{25cf} npm test \u{b7} 1m 15s");
    assert_eq!(
        running_words("make", std::time::Duration::from_millis(12_400)),
        "\u{25cf} make \u{b7} 12s"
    );
}

/// #5: a card's hit areas are cut to the column's view: the part scrolled above it takes no
/// presses (it would lie over the pane's tab bar).
#[test]
fn hits_are_cut_to_the_view() {
    let hit = CardHit {
        id: "c".into(),
        card: (10.0, -50.0, 300.0, 200.0),
        cmd: (10.0, -32.0, 300.0, 17.0),
        fold: Some((21.0, 100.0, 278.0, 17.0)),
        command: None,
        outcome: Outcome::Ok,
    };
    let cut = clip_hit(&hit, (0.0, 0.0, 400.0, 600.0)).expect("partly in view");
    assert_eq!(cut.card, (10.0, 0.0, 300.0, 150.0));
    assert_eq!(
        cut.cmd.3, 0.0,
        "the command line is above the view: no handle"
    );
    assert_eq!(cut.fold, hit.fold, "the fold row is in view");
    assert!(
        clip_hit(&hit, (0.0, 200.0, 400.0, 600.0)).is_none(),
        "wholly out of view"
    );
}
