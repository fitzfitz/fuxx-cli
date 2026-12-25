use super::*;

fn style(shape: CursorShape, blinking: bool) -> CursorStyle {
    CursorStyle { shape, blinking }
}

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

#[test]
fn marker_becomes_the_setting_blinking_whatever_its_flag() {
    for blinking in [true, false] {
        for (setting, shape) in [
            (CursorShapeSetting::Bar, PaintShape::Bar),
            (CursorShapeSetting::Underline, PaintShape::Underline),
            (CursorShapeSetting::Hollow, PaintShape::Hollow),
            (CursorShapeSetting::Block, PaintShape::Block),
        ] {
            assert_eq!(
                effective_style(style(CursorShape::HollowBlock, blinking), setting),
                PaintStyle {
                    shape,
                    blinking: true
                }
            );
        }
    }
}

#[test]
fn a_programs_choice_is_unchanged() {
    for blinking in [true, false] {
        for (shape, paint) in [
            (CursorShape::Beam, PaintShape::Bar),
            (CursorShape::Underline, PaintShape::Underline),
            (CursorShape::Block, PaintShape::Block),
            (CursorShape::Hidden, PaintShape::Hidden),
        ] {
            assert_eq!(
                effective_style(style(shape, blinking), CursorShapeSetting::Hollow),
                PaintStyle {
                    shape: paint,
                    blinking
                }
            );
        }
    }
}

fn colours() -> (UiColors, Theme) {
    let theme = Theme::default();
    (theme.ui(), theme)
}

#[test]
fn colour_follows_status_or_stays_the_themes() {
    let (ui, theme) = colours();
    let own = theme.cursor.unwrap_or(theme.foreground);
    assert_eq!(
        cursor_color(Status::Working, true, &ui, &theme),
        ui.ring_working
    );
    assert_eq!(
        cursor_color(Status::Waiting, true, &ui, &theme),
        ui.ring_waiting
    );
    assert_eq!(cursor_color(Status::Done, true, &ui, &theme), ui.ring_done);
    assert_eq!(cursor_color(Status::Idle, true, &ui, &theme), own);
    for s in [Status::Working, Status::Waiting, Status::Done, Status::Idle] {
        assert_eq!(cursor_color(s, false, &ui, &theme), own);
    }
}

#[test]
fn breath_holds_then_cycles() {
    assert_eq!(breath_alpha(ms(300), ms(800)), 1.0);
    assert_eq!(breath_alpha(ms(599), ms(800)), 1.0);
    assert!((breath_alpha(ms(600), ms(800)) - 0.35).abs() < 1e-5);
    assert!((breath_alpha(ms(700), ms(0)) - 1.0).abs() < 1e-5);
    assert!((breath_alpha(ms(700), ms(800)) - 0.35).abs() < 1e-5);
    assert!((breath_alpha(ms(700), PERIOD) - 1.0).abs() < 1e-5);
    let a = breath_alpha(ms(700), ms(400));
    assert!(a > 0.35 && a < 1.0);
}

/// The schedule, drawn: from clock 0, stepping by `breath_wait`, the clock
/// and alpha of every frame up to the end of the tenth breath.
fn frames_over(breaths: u32) -> Vec<(Duration, f32)> {
    let end = PERIOD * breaths;
    let mut clock = Duration::ZERO;
    let mut frames = Vec::new();
    while clock <= end {
        let wait = breath_wait(clock);
        assert!(
            wait >= BREATH_MIN && wait <= ms(170),
            "the wait at {clock:?} is {wait:?}"
        );
        clock += wait;
        frames.push((clock, breath_alpha(clock + HOLD, clock)));
    }
    frames
}

#[test]
fn breath_frames_are_level_crossings() {
    let frames = frames_over(10);
    let mut last = breath_alpha(HOLD, Duration::ZERO);
    for &(clock, alpha) in &frames {
        assert!(
            (alpha - last).abs() <= BREATH_STEP + 1e-4,
            "a step of {} at {clock:?}",
            (alpha - last).abs()
        );
        last = alpha;
    }
    // Breath i is (i·1.6 s, (i+1)·1.6 s], its peak frame included (shifted by 1 ms for
    // the nanosecond each wait is rounded up by).
    for i in 0..10u32 {
        let (from, to) = (PERIOD * i + ms(1), PERIOD * (i + 1) + ms(1));
        let breath: Vec<f32> = frames
            .iter()
            .filter(|(c, _)| *c > from && *c <= to)
            .map(|f| f.1)
            .collect();
        assert!(breath.len() <= 22, "breath {i}: {} frames", breath.len());
        assert!(
            breath.iter().any(|a| (a - 0.35).abs() < 1e-4),
            "breath {i} draws its trough: {breath:?}"
        );
        assert!(
            breath.iter().any(|a| (a - 1.0).abs() < 1e-4),
            "breath {i} draws its peak: {breath:?}"
        );
    }
}

#[test]
fn the_rest_starts_at_a_peak_and_any_change_ends_it() {
    assert_eq!(
        BREATH_REST_AT.as_nanos() % PERIOD.as_nanos(),
        0,
        "a whole number of breaths"
    );
    assert_eq!(breath_alpha(BREATH_REST_AT + HOLD, BREATH_REST_AT), 1.0);
    assert!(!breath_rests(BREATH_REST_AT - ms(1)));
    assert!(breath_rests(BREATH_REST_AT));
    // At rest the cursor is full, where the breath would be at its trough.
    let trough = BREATH_REST_AT + PERIOD / 2;
    assert_eq!(breath_alpha(trough + HOLD, trough), 1.0);
    // The schedule's frame that starts the rest is the peak, on the dot.
    let mut clock = BREATH_REST_AT - PERIOD;
    while !breath_rests(clock) {
        clock += breath_wait(clock);
    }
    assert!(
        clock - BREATH_REST_AT < ms(1),
        "the rest begins at {clock:?}, not at the peak"
    );
    // Resting asks for no frames.
    assert_eq!(needs_frames(true, true, true, false, false), Frames::None);
    // That a change ends the rest is the view's part (it sets the time of the change, so
    // the breath clock starts again from 0): `CursorMotion`'s tests in `terminal_view` and
    // the ui-shots scene `cursor-breath-resumes` cover it.
}

fn glide(now: Instant) -> Glide {
    Glide {
        from: (0.0, 0.0),
        to: (10, 0),
        start: now,
    }
}

#[test]
fn glide_position_eases_out() {
    let t0 = Instant::now();
    let g = glide(t0);
    assert_eq!(g.position(t0), (0.0, 0.0));
    let mid = g.position(t0 + ms(45)).0;
    assert!((mid - 8.75).abs() < 1e-3, "{mid}");
    assert_eq!(g.position(t0 + ms(90)), (10.0, 0.0));
    assert_eq!(g.position(t0 + ms(500)), (10.0, 0.0));
}

#[test]
fn far_jumps_and_screen_switches_do_not_glide() {
    let t0 = Instant::now();
    assert!(glide_from_now(None, (0.0, 0.0), (0, 25), 25, false, t0).is_none());
    assert!(glide_from_now(None, (0.0, 0.0), (3, 1), 1, true, t0).is_none());
    assert!(glide_from_now(None, (0.0, 0.0), (3, 20), 20, false, t0).is_some());
    assert!(glide_from_now(None, (0.0, 0.0), (0, 21), 21, false, t0).is_none());
    assert!(glide_from_now(None, (3.0, 4.0), (3, 4), 0, false, t0).is_none());
}

#[test]
fn a_retarget_starts_from_the_drawn_point() {
    let t0 = Instant::now();
    let g = glide(t0);
    let drawn = g.position(t0 + ms(45));
    let next = glide_from_now(Some(&g), drawn, (2, 3), 3, false, t0 + ms(45)).unwrap();
    assert_eq!(next.from, drawn);
    assert_eq!(next.to, (2, 3));
    assert_eq!(next.start, t0 + ms(45));
    // The same target keeps the running glide.
    let same = glide_from_now(Some(&g), drawn, (10, 0), 0, false, t0 + ms(45)).unwrap();
    assert_eq!(same, g);
}

#[test]
fn trail_counts() {
    let t0 = Instant::now();
    let g = glide(t0);
    assert_eq!(trail(&g, t0 + ms(30)).len(), 5);
    let xs: Vec<f32> = trail(&g, t0 + ms(80)).iter().map(|c| c.0).collect();
    assert!(xs.windows(2).all(|w| w[0] > w[1]), "{xs:?}");
    assert!(xs[0] < g.position(t0 + ms(80)).0);
    // 149 ms after the glide ends the copies are all but gone; at 150 ms they are.
    let late = trail(&g, t0 + ms(239));
    assert_eq!(late.len(), 5);
    assert!(late.iter().all(|c| c.3 < 0.01));
    assert!(trail(&g, t0 + ms(240)).is_empty());
    assert_eq!(trail(&g, t0 + ms(150)).len(), 5);
    assert!(trail(&g, t0 + ms(240)).is_empty());
    assert!(trail(&g, t0 + ms(400)).is_empty());
    let short = Glide {
        from: (4.0, 0.0),
        to: (5, 0),
        start: t0,
    };
    assert!(trail(&short, t0 + ms(30)).is_empty());
    for (_, _, scale, alpha) in trail(&g, t0 + ms(30)) {
        assert!(scale > 0.0 && scale < 1.0 && alpha > 0.0 && alpha < 1.0);
    }
}

#[test]
fn sparks_are_deterministic_spread_and_short_lived() {
    let t0 = Instant::now();
    let a = sparks_for_key(42, (100.0, 50.0), t0);
    assert_eq!(a, sparks_for_key(42, (100.0, 50.0), t0));
    assert_ne!(a, sparks_for_key(43, (100.0, 50.0), t0));
    for (i, s) in a.iter().enumerate() {
        assert!((6.0..=14.0).contains(&s.reach), "{}", s.reach);
        for o in &a[i + 1..] {
            assert!((s.angle - o.angle).abs() > 0.1);
        }
    }
    let (p, alpha) = spark_at(&a[0], t0).unwrap();
    assert_eq!(p, (100.0, 50.0));
    assert!((alpha - 1.0).abs() < 1e-5);
    assert!(spark_at(&a[0], t0 + ms(349)).is_some());
    assert!(spark_at(&a[0], t0 + ms(350)).is_none());
}

#[test]
fn frames_wanted() {
    assert_eq!(needs_frames(false, true, true, true, true), Frames::None);
    assert_eq!(needs_frames(true, false, true, true, true), Frames::None);
    assert_eq!(needs_frames(true, true, false, true, true), Frames::None);
    assert_eq!(needs_frames(true, true, true, true, false), Frames::Breath);
    assert_eq!(
        needs_frames(true, true, true, false, true),
        Frames::EveryFrame
    );
    assert_eq!(
        needs_frames(true, true, true, true, true),
        Frames::EveryFrame
    );
    assert_eq!(needs_frames(true, true, true, false, false), Frames::None);
}
