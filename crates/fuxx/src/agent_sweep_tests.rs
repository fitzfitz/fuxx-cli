use super::*;

fn a_box() -> Outline {
    // A 600 × 80 box: corners 12, 12 and 17; the notch's circle 22 in from its corner.
    outline(
        0.0,
        0.0,
        600.0,
        80.0,
        Shape {
            top_left: 12.0,
            top_right: 12.0,
            bottom_left: 17.0,
            notch: Notch {
                centre: (583.0, 63.0),
                cut: 25.0,
                joint: 14.0,
            },
        },
    )
}

#[test]
fn the_outline_runs_round_the_box_from_its_top_left() {
    let o = a_box();
    assert_eq!(o.at(0.0), (12.0, 0.0), "from the top-left corner's end");
    let end = o.at(o.length());
    assert!(
        (end.0 - 12.0).abs() < 0.01 && end.1.abs() < 0.01,
        "and back: {end:?}"
    );
    // About the box's perimeter (its corners and the wave take a little off).
    let around = 2.0 * (600.0 + 80.0);
    assert!(
        o.length() > 0.85 * around && o.length() < around,
        "length {}",
        o.length()
    );
    for s in (0..o.length() as usize).step_by(7) {
        let (x, y) = o.at(s as f32);
        assert!(
            (-0.01..=600.01).contains(&x) && (-0.01..=80.01).contains(&y),
            "inside the box at {s}: {x},{y}"
        );
    }
    // Clockwise: a fifth of the way round it is well along the top edge.
    let (x, y) = o.at(o.length() * 0.2);
    assert!(x > 100.0 && y < 1.0, "clockwise ({x},{y})");
}

#[test]
fn a_span_keeps_its_ends_on_the_line() {
    let o = a_box();
    let pts = o.span(100.0, 700.0);
    assert_eq!(pts.first().copied(), Some(o.at(100.0)));
    assert_eq!(pts.last().copied(), Some(o.at(700.0)));
    assert!(pts.len() > 10, "the corner between kept");
}

#[test]
fn the_pass_waits_runs_once_and_fades_in_and_out() {
    assert_eq!(
        frame(0.0).map(|f| f.fade),
        Some(0.0),
        "waiting: nothing shows"
    );
    let start = frame(DELAY_MS).expect("starts");
    assert_eq!((start.head, start.fade, start.landing), (0.0, 0.0, 0.0));
    // The landing: dark until the last quarter, lit in its middle, gone at the end.
    assert_eq!(frame(DELAY_MS + 600.0).map(|f| f.landing), Some(0.0));
    let lit = frame(DELAY_MS + LAP_MS * 0.875).expect("landing");
    assert!(lit.landing > 0.99, "{lit:?}");
    let end = frame(DELAY_MS + LAP_MS).expect("the last frame");
    assert!(end.landing < 0.01, "{end:?}");
    let mid = frame(DELAY_MS + 600.0).expect("runs");
    assert!(mid.fade > 0.99 && mid.head > 0.8, "{mid:?}");
    let near = frame(DELAY_MS + LAP_MS - 1.0).expect("still on");
    assert!(
        near.fade < 0.02 && near.head > 0.99,
        "gone as it arrives {near:?}"
    );
    assert_eq!(frame(DELAY_MS + LAP_MS + 1.0), None, "over: nothing drawn");
    // The head only moves forward.
    let heads: Vec<f32> = (0..=12)
        .filter_map(|k| frame(DELAY_MS + k as f32 * 100.0))
        .map(|f| f.head)
        .collect();
    assert!(heads.windows(2).all(|w| w[0] <= w[1]), "{heads:?}");
}

#[test]
fn the_tail_fades_into_the_rim() {
    let accent = Rgb {
        r: 203,
        g: 166,
        b: 247,
    };
    let glow = Rgb {
        r: 255,
        g: 255,
        b: 255,
    };
    for dark in [true, false] {
        assert_eq!(ink(0.0, dark, accent, glow).1, 1.0, "the head whole");
        assert_eq!(ink(1.0, dark, accent, glow).1, 0.0, "its end gone");
        let alphas: Vec<f32> = (0..=10)
            .map(|k| ink(k as f32 / 10.0, dark, accent, glow).1)
            .collect();
        assert!(alphas.windows(2).all(|w| w[0] >= w[1]), "fading {alphas:?}");
    }
}
