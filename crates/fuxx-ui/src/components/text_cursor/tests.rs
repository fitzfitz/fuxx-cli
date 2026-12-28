//! The cursor's glide, breath and width, with the clock handed in.

use std::time::{Duration, Instant};

use fuxx_term::grid::CellView;

use super::motion::Screen;
use super::{CursorMotion, breath_redraw, breath_sleep, cursor_cells};
use crate::theme::Theme;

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
    use crate::components::cursor_look::{BREATH_MIN, HOLD, breath_wait};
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
