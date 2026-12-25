use super::*;

fn s(secs: f32) -> Duration {
    Duration::from_secs_f32(secs)
}

#[test]
fn nothing_when_everything_fits() {
    assert_eq!(thumb(100.0, 100.0, 0.0), None);
    assert_eq!(thumb(100.0, 60.0, 0.0), None);
    assert_eq!(thumb(0.0, 500.0, 0.0), None);
}

#[test]
fn the_thumb_is_the_visible_share_placed_by_the_scroll() {
    assert_eq!(
        thumb(100.0, 400.0, 0.0),
        Some(Thumb {
            start: 0.0,
            len: 25.0
        })
    );
    assert_eq!(thumb(100.0, 400.0, 300.0).map(|t| t.start), Some(75.0));
    // Past either end: kept on the track.
    assert_eq!(thumb(100.0, 400.0, 900.0).map(|t| t.start), Some(75.0));
    assert_eq!(thumb(100.0, 400.0, -10.0).map(|t| t.start), Some(0.0));
}

#[test]
fn a_long_text_keeps_a_thumb_you_can_grab() {
    assert_eq!(thumb(100.0, 100_000.0, 0.0).map(|t| t.len), Some(24.0));
    // Never longer than the track.
    assert_eq!(
        thumb(20.0, 30.0, 5.0).map(|t| (t.start, t.len)),
        Some((0.0, 20.0))
    );
}

#[test]
fn offset_for_is_the_inverse_kept_within_the_text() {
    assert_eq!(offset_for(75.0, 100.0, 400.0), 300.0);
    assert_eq!(offset_for(37.5, 100.0, 400.0), 150.0);
    assert_eq!(offset_for(-5.0, 100.0, 400.0), 0.0);
    assert_eq!(offset_for(999.0, 100.0, 400.0), 300.0);
    // Nothing to scroll, or no room to move the thumb: the top.
    assert_eq!(offset_for(10.0, 100.0, 80.0), 0.0);
    assert_eq!(offset_for(10.0, 20.0, 30.0), 0.0);
}

#[test]
fn alpha_holds_then_fades_in_200_ms() {
    assert_eq!(alpha(s(0.0), false), 0.35);
    assert_eq!(alpha(s(0.5), false), 0.35);
    assert!((alpha(s(1.1), false) - 0.175).abs() < 1e-4);
    assert_eq!(alpha(s(1.2), false), 0.0);
    assert_eq!(alpha(s(1.3), false), 0.0);
    assert_eq!(alpha(s(5.0), true), 0.55);
}

#[test]
fn a_bar_shows_after_a_poke_until_faded() {
    let t0 = Instant::now();
    let mut bar = Bar::default();
    assert!(!bar.is_shown(t0), "never active");
    bar.poke(t0);
    assert!(bar.is_shown(t0 + s(1.1)));
    assert!(!bar.is_shown(t0 + s(1.3)));
    // A later poke starts the second again.
    bar.poke(t0 + s(1.0));
    assert!(bar.is_shown(t0 + s(2.1)));
}

#[test]
fn hovered_or_dragged_shows_at_its_strongest() {
    let t0 = Instant::now();
    let mut bar = Bar::default();
    assert!(bar.set_hot(true), "changed");
    assert!(!bar.set_hot(true), "unchanged");
    assert_eq!(bar.alpha_at(t0), 0.55);
    bar.set_hot(false);
    assert_eq!(bar.alpha_at(t0), 0.0);
    bar.start_drag(Axis::Vertical, 4.0);
    assert_eq!(bar.drag(), Some((Axis::Vertical, 4.0)));
    assert_eq!(bar.alpha_at(t0 + s(9.0)), 0.55);
    assert!(bar.end_drag(t0), "was dragging");
    assert!(!bar.end_drag(t0), "no drag");
    // Released: active from then, so it fades as after a scroll.
    assert_eq!(bar.alpha_at(t0 + s(0.5)), 0.35);
    assert!(!bar.is_shown(t0 + s(1.3)));
}

#[test]
fn hidden_ends_the_drag_and_the_hover_and_shows_nothing() {
    let t0 = Instant::now();
    let mut bar = Bar::default();
    bar.poke(t0);
    bar.set_hot(true);
    bar.start_drag(Axis::Vertical, 4.0);
    assert!(bar.hide(), "was dragging");
    assert_eq!(bar.drag(), None);
    assert!(!bar.is_shown(t0), "nothing shows");
    assert!(!bar.set_hot(false), "not hot any more");
    assert!(!bar.hide(), "no drag");
    // A fade task still running draws once more, then ends.
    assert!(bar.begin_fade());
    assert_eq!(bar.fade_step(t0), (true, false));
}

#[test]
fn the_fade_task_redraws_only_while_fading_and_ends_at_zero() {
    let t0 = Instant::now();
    let mut bar = Bar::default();
    bar.poke(t0);
    assert!(bar.begin_fade(), "none running");
    assert!(!bar.begin_fade(), "one runs already");
    // Holding: no frames needed.
    assert_eq!(bar.fade_step(t0 + s(0.5)), (false, true));
    // Fading: a frame each step.
    assert_eq!(bar.fade_step(t0 + s(1.1)), (true, true));
    // Gone: a last frame clears it, and the task ends.
    assert_eq!(bar.fade_step(t0 + s(1.3)), (true, false));
    assert!(bar.begin_fade(), "ended, so a poke starts another");
    // Hot: held at full strength with no frames; the task ends.
    bar.set_hot(true);
    assert_eq!(bar.fade_step(t0 + s(1.4)), (false, false));
    assert!(bar.begin_fade());
}

const RED: Rgb = Rgb {
    r: 200,
    g: 40,
    b: 40,
};
const BLUE: Rgb = Rgb {
    r: 40,
    g: 40,
    b: 200,
};

#[test]
fn lane_marks_scale_to_the_track() {
    // A 1000 pt text on a 100 pt lane: a mark 500 down and 100 tall is 50 down, 10 long.
    let marks = lane(&[(500.0, 100.0, RED)], 1000.0, 100.0, 2.0);
    assert_eq!(
        marks,
        [LaneMark {
            top: 50.0,
            len: 10.0,
            color: RED
        }]
    );
    assert!(lane(&[(1.0, 1.0, RED)], 0.0, 100.0, 2.0).is_empty());
    assert!(lane(&[], 1000.0, 100.0, 2.0).is_empty());
}

#[test]
fn a_lane_mark_is_at_least_two_points() {
    let marks = lane(
        &[(500.0, 1.0, RED), (1000.0, 1.0, BLUE)],
        1000.0,
        100.0,
        2.0,
    );
    assert_eq!(marks[0].len, 2.0);
    // The last one is kept on the track.
    assert_eq!(marks[1].len, 2.0);
    assert_eq!(marks[1].top, 98.0);
}

#[test]
fn lane_marks_on_one_point_merge() {
    // Two runs 10 content points apart on a 10x scaled-down lane: 1 pt apart, so each
    // grown to 2 pt they touch and are one mark.
    let marks = lane(
        &[(100.0, 10.0, RED), (120.0, 10.0, RED)],
        1000.0,
        100.0,
        2.0,
    );
    assert_eq!(
        marks,
        [LaneMark {
            top: 10.0,
            len: 4.0,
            color: RED
        }]
    );
    // Far apart: two.
    let two = lane(
        &[(100.0, 10.0, RED), (600.0, 10.0, RED)],
        1000.0,
        100.0,
        2.0,
    );
    assert_eq!(two.len(), 2);
}

#[test]
fn different_colours_do_not_merge() {
    let marks = lane(
        &[(100.0, 10.0, RED), (120.0, 10.0, BLUE)],
        1000.0,
        100.0,
        2.0,
    );
    assert_eq!(marks.len(), 2);
    assert_eq!((marks[0].color, marks[1].color), (RED, BLUE));
}
