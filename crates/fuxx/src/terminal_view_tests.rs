use std::time::{Duration, Instant};

#[test]
fn the_tab_step_svgs_are_the_steps_radius() {
    use fuxx_ui::icons::{Icon, view_box};
    for i in [Icon::TabStepFill, Icon::TabStepEdge] {
        assert_eq!(
            view_box(i),
            (
                0.0,
                0.0,
                fuxx_ui::components::folder_tab::TAB_STEP,
                fuxx_ui::components::folder_tab::TAB_STEP
            ),
            "{i:?}"
        );
    }
}

use gpui::{Bounds, point, px, size};

use super::{
    CursorMotion, GridLayout, Screen, breath_redraw, breath_sleep, cursor_cells, inset,
    is_typed_text,
};
use fuxx_term::grid::CellView;
use fuxx_ui::theme::Theme;

/// The main screen of an 80x24 terminal, not scrolled back, never cleared.
const MAIN: Screen = Screen {
    alt: false,
    offset: 0,
    cols: 80,
    rows: 24,
    clears: 0,
};

#[test]
fn first_sight_appears_at_once() {
    let t0 = Instant::now();
    let mut m = CursorMotion::new(t0);
    assert_eq!(m.follow(Some((2, 1)), MAIN, true, t0), Some((2.0, 1.0)));
    assert!(m.glide.is_none());
}

#[test]
fn the_cursor_returns_solid_when_focus_comes_back() {
    let t0 = Instant::now();
    let mut m = CursorMotion::new(t0);
    let t1 = t0 + Duration::from_secs(5);
    m.note_live(true, t1);
    assert_eq!(m.changed, t1);
    // Staying live leaves the breath alone; losing and regaining focus restarts it.
    let t2 = t1 + Duration::from_secs(5);
    m.note_live(true, t2);
    assert_eq!(m.changed, t1);
    m.note_live(false, t2);
    let t3 = t2 + Duration::from_secs(1);
    m.note_live(true, t3);
    assert_eq!(m.changed, t3);
}

#[test]
fn the_breath_restarts_when_it_may_run_again() {
    let t0 = Instant::now();
    let mut m = CursorMotion::new(t0);
    let t1 = t0 + Duration::from_secs(400);
    m.note_glowing(true, t1);
    assert_eq!(m.changed, t1);
    // Still glowing leaves the breath alone (it may rest); off then on restarts it.
    let t2 = t1 + Duration::from_secs(400);
    m.note_glowing(true, t2);
    assert_eq!(m.changed, t1);
    m.note_glowing(false, t2);
    assert_eq!(m.changed, t1);
    let t3 = t2 + Duration::from_secs(1);
    m.note_glowing(true, t3);
    assert_eq!(m.changed, t3);
}

#[test]
fn a_move_glides_from_the_old_cell() {
    let t0 = Instant::now();
    let mut m = CursorMotion::new(t0);
    m.follow(Some((2, 1)), MAIN, true, t0);
    let t1 = t0 + Duration::from_millis(500);
    // However many moves came between two paints, the paint sees only the last cell.
    assert_eq!(m.follow(Some((12, 1)), MAIN, true, t1), Some((2.0, 1.0)));
    let g = m.glide.expect("a glide");
    assert_eq!((g.from, g.to, g.start), ((2.0, 1.0), (12, 1), t1));
    assert_eq!(m.changed, t1);
    assert!(m.gliding(t1));
    // A retarget mid-glide starts where the cursor is drawn.
    let t2 = t1 + Duration::from_millis(45);
    let drawn = g.position(t2);
    m.follow(Some((3, 4)), MAIN, true, t2);
    let g2 = m.glide.expect("a new glide");
    assert_eq!((g2.from, g2.to), (drawn, (3, 4)));
    // Over once its time is up.
    assert!(!m.gliding(t2 + Duration::from_millis(90)));
    assert_eq!(
        m.follow(Some((3, 4)), MAIN, true, t2 + Duration::from_millis(90)),
        Some((3.0, 4.0))
    );
}

#[test]
fn no_glide_when_off_far_on_another_screen_or_after_hiding() {
    let t0 = Instant::now();
    let mut m = CursorMotion::new(t0);
    m.follow(Some((2, 1)), MAIN, true, t0);
    assert_eq!(m.follow(Some((9, 1)), MAIN, false, t0), Some((9.0, 1.0)));
    assert!(m.glide.is_none());
    // 21 rows, counted from the cells.
    assert_eq!(m.follow(Some((9, 22)), MAIN, true, t0), Some((9.0, 22.0)));
    assert!(m.glide.is_none());
    // The alternate screen, or the view scrolled back.
    let alt = Screen { alt: true, ..MAIN };
    assert_eq!(m.follow(Some((0, 0)), alt, true, t0), Some((0.0, 0.0)));
    assert!(m.glide.is_none());
    let back = Screen { offset: 3, ..alt };
    assert_eq!(m.follow(Some((0, 3)), back, true, t0), Some((0.0, 3.0)));
    assert!(m.glide.is_none());
    // Hidden, then back elsewhere.
    assert_eq!(m.follow(None, back, true, t0), None);
    assert_eq!(m.follow(Some((5, 5)), back, true, t0), Some((5.0, 5.0)));
    assert!(m.glide.is_none());
}

#[test]
fn no_glide_after_a_clear_or_a_resize_but_a_line_feed_glides() {
    let t0 = Instant::now();
    let mut m = CursorMotion::new(t0);
    m.follow(Some((2, 10)), MAIN, true, t0);
    // `clear` from a prompt 10 rows down: the cursor is home at once.
    let cleared = Screen { clears: 1, ..MAIN };
    assert_eq!(m.follow(Some((0, 0)), cleared, true, t0), Some((0.0, 0.0)));
    assert!(m.glide.is_none());
    // A resize reflows the cursor's row: no glide either, frame after frame of a drag.
    m.follow(Some((0, 5)), cleared, true, t0);
    let narrow = Screen {
        cols: 60,
        ..cleared
    };
    assert_eq!(m.follow(Some((0, 6)), narrow, true, t0), Some((0.0, 6.0)));
    assert!(m.glide.is_none());
    let shorter = Screen { rows: 20, ..narrow };
    assert_eq!(m.follow(Some((0, 4)), shorter, true, t0), Some((0.0, 4.0)));
    assert!(m.glide.is_none());
    // A plain line feed on the same screen still glides.
    assert_eq!(m.follow(Some((0, 5)), shorter, true, t0), Some((0.0, 4.0)));
    assert_eq!(m.glide.map(|g| g.to), Some((0, 5)));
}

#[test]
fn the_breath_sleeps_through_its_hold() {
    use fuxx_ui::components::cursor_look::{BREATH_MIN, HOLD, breath_wait};
    let ms = Duration::from_millis;
    // While the breath holds, one sleep to its end, not a wake-up every 50 ms.
    assert_eq!(breath_sleep(Duration::ZERO), HOLD);
    assert_eq!(breath_sleep(ms(100)), ms(500));
    assert_eq!(breath_sleep(ms(599)), ms(1));
    // Past it, to the breath's next frame (the first level, 162 ms from the peak).
    assert_eq!(breath_sleep(HOLD), breath_wait(Duration::ZERO));
    assert!(breath_sleep(HOLD) > ms(160) && breath_sleep(HOLD) < ms(165));
    assert_eq!(breath_sleep(HOLD + ms(5)), breath_wait(ms(5)));
    assert!(breath_sleep(ms(5000)) >= BREATH_MIN);
}

#[test]
fn the_breath_redraws_only_once_its_hold_is_over() {
    assert!(!breath_redraw(Duration::ZERO));
    assert!(!breath_redraw(Duration::from_millis(599)));
    assert!(breath_redraw(Duration::from_millis(600)));
    assert!(breath_redraw(Duration::from_secs(5)));
}

#[test]
fn a_block_on_a_wide_character_covers_both_halves() {
    let theme = Theme::default();
    let blank = CellView::blank(&theme.term_colors());
    let wide = CellView {
        ch: '漢',
        wide: true,
        ..blank
    };
    let spacer = CellView {
        ch: ' ',
        spacer: true,
        ..blank
    };
    let line = [blank, wide, spacer, blank];
    assert_eq!(cursor_cells(&line, 1), 2);
    assert_eq!(cursor_cells(&line, 0), 1);
    assert_eq!(cursor_cells(&line, 3), 1);
    // A wide character cut at the edge, or out of range: one cell.
    assert_eq!(cursor_cells(&[blank, wide], 1), 1);
    assert_eq!(cursor_cells(&line, 9), 1);
}

#[test]
fn only_typed_text_sparks() {
    for typed in [&b"a"[..], "ß".as_bytes(), b" ", b"abc"] {
        assert!(is_typed_text(typed), "{typed:?}");
    }
    for not in [
        &b""[..],
        b"\r",
        b"\t",
        b"\x1b[D",
        b"\x03",
        b"\x7f",
        b"\x1bb",
    ] {
        assert!(!is_typed_text(not), "{not:?}");
    }
}

/// Final review #2: a background-service session turns card-capable only on a real mark,
/// or at its snapshot (`Unknown`) when its grid already holds a tag; a bash session never.
#[test]
fn only_a_real_mark_or_a_tag_makes_a_session_card_capable() {
    use super::integration_after;
    use fuxx_term::command_name::CommandMark;
    assert_eq!(
        integration_after(&CommandMark::Unknown, None, || false),
        None
    );
    assert_eq!(
        integration_after(&CommandMark::Unknown, None, || true),
        Some(true)
    );
    assert_eq!(
        integration_after(&CommandMark::Prompt, None, || false),
        Some(true)
    );
    assert_eq!(
        integration_after(&CommandMark::Prompt, Some(false), || true),
        Some(false),
        "a spawned shell's answer stands"
    );
}

/// M11ab: in card view the terminal takes the live box's inside (`card_dims`); otherwise
/// today's fit inside the padding.
#[test]
fn card_mode_resizes_to_the_box() {
    let bounds = Bounds::new(point(px(0.0), px(0.0)), size(px(1000.0), px(700.0)));
    for split in [false, true] {
        assert_eq!(
            super::pane_dims(true, bounds, split, px(8.0), px(17.0)),
            crate::card_view::card_dims(bounds.size, split, 8.0, 17.0)
        );
        assert_eq!(
            super::pane_dims(false, bounds, split, px(8.0), px(17.0)),
            GridLayout::fit(inset(bounds, split), px(8.0), px(17.0)).dims
        );
    }
}

#[test]
fn inset_balances_leftover() {
    let bounds = Bounds::new(point(px(0.0), px(0.0)), size(px(400.0), px(300.0)));
    // 28 px sides, 22 px top and bottom; 20 and 14 in a split.
    assert_eq!(
        inset(bounds, false),
        Bounds::new(point(px(28.0), px(22.0)), size(px(344.0), px(256.0)))
    );
    assert_eq!(
        inset(bounds, true),
        Bounds::new(point(px(20.0), px(14.0)), size(px(360.0), px(272.0)))
    );
    // 9 x 17 cells: 38 columns use 342 of 344 px, 15 rows 255 of 256. What's left over is
    // shared evenly, so the grid sits 1 px further in on each side, half a px top and bottom.
    let grid = GridLayout::fit(inset(bounds, false), px(9.0), px(17.0));
    assert_eq!((grid.dims.cols, grid.dims.rows), (38, 15));
    assert_eq!(grid.origin, point(px(29.0), px(22.5)));
    let right = bounds.size.width - (grid.origin.x + grid.cell_width * 38.0);
    let bottom = bounds.size.height - (grid.origin.y + grid.line_height * 15.0);
    assert_eq!((right, bottom), (px(29.0), px(22.5)));
}

#[test]
fn hit_testing_uses_the_inset_origin() {
    // A pane right of a 220 px sidebar: 544 x 356 inside the padding, 8 x 17 cells, so
    // 68 x 20 cells with 0 and 16 px left over; the grid starts at (248, 30).
    let bounds = Bounds::new(point(px(220.0), px(0.0)), size(px(600.0), px(400.0)));
    let grid = GridLayout::fit(inset(bounds, false), px(8.0), px(17.0));
    assert_eq!((grid.dims.cols, grid.dims.rows), (68, 20));
    assert_eq!(grid.origin, point(px(248.0), px(30.0)));
    let at = |x: f32, y: f32| {
        let (p, _) = grid.grid_point(point(px(x), px(y)), 0);
        (p.column.0, p.line.0)
    };
    // Just inside cell (3, 2).
    assert_eq!(at(248.0 + 3.0 * 8.0 + 1.0, 30.0 + 2.0 * 17.0 + 1.0), (3, 2));
    // In the padding, left of and above the grid: the first cell, not the second.
    assert_eq!(at(235.0, 10.0), (0, 0));
    // The last cell's far edge.
    assert_eq!(
        at(248.0 + 68.0 * 8.0 - 1.0, 30.0 + 20.0 * 17.0 - 1.0),
        (67, 19)
    );
    // In a split the padding is 20 and 14: 560 x 372 inside, 70 x 21 cells with 0 and 15 px
    // left over; the grid starts at (240, 21.5).
    let grid = GridLayout::fit(inset(bounds, true), px(8.0), px(17.0));
    assert_eq!((grid.dims.cols, grid.dims.rows), (70, 21));
    assert_eq!(grid.origin, point(px(240.0), px(21.5)));
}
