use super::*;

#[test]
fn the_still_phase_draws_moving_marks_as_reduce_motion_does() {
    // Waiting's halo halfway (as drawn still), Working's arc from the top (turn 0).
    let mid = (HALO_MIN + HALO_MAX) / 2.0;
    assert!((halo_alpha(STILL_PHASE) - mid).abs() < 1e-4);
    assert_eq!((STILL_PHASE * TURNS_PER_BEAT).fract(), 0.0);
}

#[test]
fn should_tick_only_when_something_moves() {
    use Status::*;
    // Something spins or pulses, with motion on and the window in view: tick.
    assert!(should_tick(true, false, true, &[Idle, Working]));
    assert!(should_tick(true, false, true, &[Done, Waiting]));
    // Only still marks on screen (or none): no ticker.
    assert!(!should_tick(true, false, true, &[Idle, Done]));
    assert!(!should_tick(true, false, true, &[]));
    // Animations off, or macOS Reduce motion on: no ticker whatever is on screen.
    assert!(!should_tick(false, false, true, &[Working, Waiting]));
    assert!(!should_tick(true, true, true, &[Working, Waiting]));
    // The window hidden, minimised or fully covered: nothing to see, so no ticker.
    assert!(!should_tick(true, false, false, &[Working, Waiting]));
}

#[test]
fn pop_curve_ends_at_rest() {
    assert!((pop_curve(0.0) - 0.6).abs() < 1e-4, "starts small");
    assert!((pop_curve(1.0) - 1.0).abs() < 1e-6, "ends at rest");
    // Past the end (a late frame) it stays at rest.
    assert_eq!(pop_curve(1.5), 1.0);
    // It overshoots to about 1.15 once, and never beyond.
    let samples: Vec<f32> = (0..=100).map(|i| pop_curve(i as f32 / 100.0)).collect();
    let peak = samples.iter().copied().fold(0.0, f32::max);
    assert!((peak - 1.15).abs() < 0.01, "peak {peak}");
    assert!(
        samples
            .iter()
            .all(|s| (0.6 - 1e-4..=1.15 + 1e-4).contains(s))
    );
    // Continuous: no jumps between neighbouring samples.
    assert!(samples.windows(2).all(|w| (w[1] - w[0]).abs() < 0.05));
}

fn ui() -> UiColors {
    fuxx_ui::theme::Theme::default().ui()
}

fn rgb(r: u8, g: u8, b: u8) -> Rgb {
    Rgb { r, g, b }
}

#[test]
fn a_12px_mark_keeps_the_sizes_the_paths_had() {
    let (ui, fill) = (ui(), rgb(1, 2, 3));
    let at = |s| layers(s, &ui, 0.0, None, true, fill, 12.0);
    // Idle: a ring 10 px across (radius 4.25 to the middle of a 1.5 line).
    assert_eq!(
        at(Status::Idle),
        vec![Layer::Ring {
            d: 10.0,
            width: 1.5,
            color: hsla(ui.ring_idle)
        }]
    );
    // Working: the arc's glyph fills the box.
    assert!(matches!(
        at(Status::Working)[..],
        [Layer::Glyph { icon: Icon::MarkArc, d, .. }] if d == 12.0
    ));
    // Waiting: a 12 px halo under a 7 px dot.
    match &at(Status::Waiting)[..] {
        [Layer::Disc { d: halo, .. }, Layer::Disc { d: dot, color }] => {
            assert_eq!((*halo, *dot), (12.0, 7.0));
            assert_eq!(*color, hsla(ui.ring_waiting));
        }
        other => panic!("waiting: {other:?}"),
    }
    // Done: a 10 px dot, its check (an 8-unit glyph) cut out in the surface's colour.
    assert_eq!(
        at(Status::Done),
        vec![
            Layer::Disc {
                d: 10.0,
                color: hsla(ui.ring_done)
            },
            Layer::Glyph {
                icon: Icon::MarkCheck,
                d: 8.0,
                turn: 0.0,
                color: hsla(fill)
            },
        ]
    );
    // They scale with the box.
    assert_eq!(
        layers(Status::Idle, &ui, 0.0, None, true, fill, 24.0),
        vec![Layer::Ring {
            d: 20.0,
            width: 3.0,
            color: hsla(ui.ring_idle)
        }]
    );
}

#[test]
fn the_arc_turns_with_the_clock_and_stands_still_with_motion_off() {
    let (ui, fill) = (ui(), rgb(0, 0, 0));
    let turn = |phase, still| match layers(Status::Working, &ui, phase, None, still, fill, 12.0)[..]
    {
        [Layer::Glyph { turn, .. }] => turn,
        _ => panic!("one glyph"),
    };
    // An eighth of a beat is half a turn (four turns a beat).
    assert!((turn(0.125, false) - TAU / 2.0).abs() < 1e-4);
    assert_eq!(turn(0.125, true), 0.0, "still: from the top");
}

#[test]
fn the_halo_breathes_and_holds_its_middle_with_motion_off() {
    let (ui, fill) = (ui(), rgb(0, 0, 0));
    let alpha = |phase, still| match layers(Status::Waiting, &ui, phase, None, still, fill, 12.0)[..]
    {
        [Layer::Disc { color, .. }, _] => color.a,
        _ => panic!("halo and dot"),
    };
    assert!((alpha(0.0, false) - HALO_MIN).abs() < 1e-4);
    assert!((alpha(1.0 / 6.0, false) - HALO_MAX).abs() < 1e-4);
    assert!((alpha(0.0, true) - (HALO_MIN + HALO_MAX) / 2.0).abs() < 1e-4);
}

#[test]
fn done_pops_from_small_unless_motion_is_off() {
    let (ui, fill) = (ui(), rgb(0, 0, 0));
    let sizes = |popping, still| {
        layers(Status::Done, &ui, 0.0, popping, still, fill, 12.0)
            .iter()
            .map(Layer::d)
            .collect::<Vec<_>>()
    };
    let close = |a: Vec<f32>, b: [f32; 2]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-4);
    assert!(close(sizes(Some(0.0), false), [6.0, 4.8]), "starts at 0.6");
    assert!(close(sizes(Some(0.0), true), [10.0, 8.0]));
    assert!(close(sizes(None, false), [10.0, 8.0]));
}

#[test]
fn the_clock_wraps_after_one_beat() {
    let mut phase = 0.0;
    for _ in 0..48 {
        phase = advance(phase);
        assert!((0.0..1.0).contains(&phase));
    }
    assert_eq!(phase, 0.0);
    // Twelve ticks (1.2 s) are one turn of the arc.
    let quarter = (0..12).fold(0.0, |p, _| advance(p));
    assert!((quarter * TURNS_PER_BEAT - 1.0).abs() < 1e-6);
}
