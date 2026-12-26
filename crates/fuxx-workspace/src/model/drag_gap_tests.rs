use super::*;

const MS: fn(u64) -> Duration = Duration::from_millis;

#[test]
fn the_landing_slot_is_the_gap_nearest_the_copy() {
    // Four 100 px tabs from x = 240, the third dragged: closed up, the others' centres are
    // 290, 390 and (the fourth, moved back) 490; the gap passes one when the copy's centre
    // is past it by half the gap (340, 440, 540): half way between two gaps' centres.
    let tabs = [
        (240.0, 340.0),
        (340.0, 440.0),
        (440.0, 540.0),
        (540.0, 640.0),
    ];
    let own = Some(2);
    // First, middle, end.
    assert_eq!(landing_slot(250.0, &tabs, own, 100.0), 0);
    assert_eq!(landing_slot(339.0, &tabs, own, 100.0), 0);
    assert_eq!(landing_slot(341.0, &tabs, own, 100.0), 1);
    assert_eq!(landing_slot(439.0, &tabs, own, 100.0), 1);
    assert_eq!(landing_slot(441.0, &tabs, own, 100.0), 2);
    // The fourth counts where it would be with the dragged one out (490), not at 590.
    assert_eq!(landing_slot(539.0, &tabs, own, 100.0), 2);
    assert_eq!(landing_slot(541.0, &tabs, own, 100.0), 3);
    assert_eq!(landing_slot(900.0, &tabs, own, 100.0), 3);
    // A shaky start: half a tab either way of its own centre (490) is its own place.
    for x in [441.0, 485.0, 490.0, 491.0, 495.0, 539.0] {
        assert_eq!(landing_slot(x, &tabs, own, 100.0), 2, "{x}");
    }
    // The copy right over any gap lands there.
    for slot in 0..4 {
        let centre = 240.0 + 100.0 * slot as f32 + 50.0;
        assert_eq!(landing_slot(centre, &tabs, own, 100.0), slot);
    }
    // From elsewhere (a 120 px tab): every tab counts where it is, passed at its centre
    // plus half the gap.
    assert_eq!(landing_slot(349.0, &tabs, None, 120.0), 0);
    assert_eq!(landing_slot(351.0, &tabs, None, 120.0), 1);
    assert_eq!(landing_slot(649.0, &tabs, None, 120.0), 3);
    assert_eq!(landing_slot(651.0, &tabs, None, 120.0), 4);
    // A bar scrolled 150 px left: the spans move with it.
    let scrolled = tabs.map(|(l, r)| (l - 150.0, r - 150.0));
    assert_eq!(landing_slot(250.0, &scrolled, own, 100.0), 1);
    assert_eq!(landing_slot(300.0, &scrolled, own, 100.0), 2);
    // An empty bar, and NaN: the first slot.
    assert_eq!(landing_slot(300.0, &[], None, 100.0), 0);
    assert_eq!(landing_slot(f32::NAN, &tabs, own, 100.0), 0);
    // Its own span alone (nothing else in the bar): the only slot.
    assert_eq!(landing_slot(900.0, &tabs[..1], Some(0), 100.0), 0);
}

#[test]
fn the_gap_moves_along_its_own_line_and_the_others_slide_aside() {
    // Dragged from 2 of 5 (100 px): at its own place, nothing moves.
    assert_eq!(gap_offsets(5, Some(2), Some(2), 100.0), [0.0; 5]);
    // To the front: the two before it slide right into its place.
    assert_eq!(
        gap_offsets(5, Some(2), Some(0), 100.0),
        [100.0, 100.0, 0.0, 0.0, 0.0]
    );
    assert_eq!(
        gap_offsets(5, Some(2), Some(1), 100.0),
        [0.0, 100.0, 0.0, 0.0, 0.0]
    );
    // Further on: the ones it passes slide left into its place.
    assert_eq!(
        gap_offsets(5, Some(2), Some(3), 100.0),
        [0.0, 0.0, 0.0, -100.0, 0.0]
    );
    assert_eq!(
        gap_offsets(5, Some(2), Some(4), 100.0),
        [0.0, 0.0, 0.0, -100.0, -100.0]
    );
}

#[test]
fn with_the_gap_elsewhere_its_line_closes_up_and_another_opens_one() {
    // No gap on its own line: the ones after it close up.
    assert_eq!(
        gap_offsets(4, Some(1), None, 80.0),
        [0.0, 0.0, -80.0, -80.0]
    );
    // Another line, the gap at 1: the ones from there on make room.
    assert_eq!(gap_offsets(3, None, Some(1), 80.0), [0.0, 80.0, 80.0]);
    assert_eq!(gap_offsets(3, None, Some(3), 80.0), [0.0; 3]);
    // Neither: nothing moves.
    assert_eq!(gap_offsets(3, None, None, 80.0), [0.0; 3]);
    assert_eq!(gap_offsets(0, None, Some(0), 80.0), Vec::<f32>::new());
}

#[test]
fn a_slide_eases_out_from_start_to_end() {
    assert_eq!(slide_at(0.0, 100.0, Duration::ZERO), 0.0);
    assert_eq!(slide_at(0.0, 100.0, SLIDE), 100.0);
    assert_eq!(slide_at(0.0, 100.0, MS(400)), 100.0);
    assert_eq!(slide_at(40.0, -60.0, SLIDE), -60.0);
    // Easing out: past half way at half the time.
    assert!(slide_at(0.0, 100.0, SLIDE / 2) > 50.0);
    // Never back, never past.
    let mut last = 0.0;
    for ms in 0..=160 {
        let at = slide_at(0.0, 100.0, MS(ms));
        assert!(at >= last && at <= 100.0, "{ms} ms: {at}");
        last = at;
    }
    let mut last = 0.0;
    for ms in 0..=160 {
        let at = slide_at(0.0, -100.0, MS(ms));
        assert!(at <= last && at >= -100.0, "{ms} ms: {at}");
        last = at;
    }
}

#[test]
fn a_new_target_mid_slide_carries_on_from_where_it_is() {
    let key = Slid::Tab(TabId(1));
    let t0 = Instant::now();
    let mut slides = Slides::default();
    // At rest, nothing slides.
    assert_eq!(slides.offset(key, 0.0, t0, true), 0.0);
    assert!(!slides.moving(t0));
    // A gap opens: it starts where it was.
    assert_eq!(slides.offset(key, 100.0, t0, true), 0.0);
    assert!(slides.moving(t0));
    let mid = slides.offset(key, 100.0, t0 + MS(50), true);
    assert_eq!(mid, slide_at(0.0, 100.0, MS(50)));
    // Turned back half way: from there, no jump, then home.
    assert_eq!(slides.offset(key, 0.0, t0 + MS(50), true), mid);
    let back = slides.offset(key, 0.0, t0 + MS(80), true);
    assert_eq!(back, slide_at(mid, 0.0, MS(30)));
    assert!(back < mid && back > 0.0);
    assert_eq!(slides.offset(key, 0.0, t0 + MS(50) + SLIDE, true), 0.0);
    assert!(!slides.moving(t0 + MS(50) + SLIDE));
    // Without motion: there at once.
    let other = Slid::Row(WorkspaceId(7));
    assert_eq!(slides.offset(other, 42.0, t0, false), 42.0);
    assert!(!slides.moving(t0 + MS(50) + SLIDE));
    // The drag ended: every slide goes.
    slides.offset(key, 100.0, t0, true);
    slides.clear();
    assert_eq!(slides.offset(key, 0.0, t0 + MS(10), true), 0.0);
}
