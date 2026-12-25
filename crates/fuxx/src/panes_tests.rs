use super::*;

/// Part 8 of the chores: the window's edge is one screen pixel, the one macOS's rim covers.
#[test]
fn the_cards_corners_follow_the_windows() {
    // The dark-panel chore (your words: "the border radius on the floating panel, is not
    // matching the window (outter border) border radius"): 14 (the window's own) widened
    // the gap at the corner, the strict parallel curve (14 − 8 = 6) read too tight against
    // macOS's smooth corner; you picked 9 from renders side by side, then "add more border
    // radius": 11, the next of those renders.
    assert_eq!(CARD_RADIUS, 11.0);
    let parallel = WINDOW_RADIUS - fuxx_ui::theme::tokens::size::CARD_INSET;
    assert!(parallel < CARD_RADIUS && CARD_RADIUS < WINDOW_RADIUS);
}

#[test]
fn the_window_edge_is_one_screen_pixel() {
    assert_eq!(window_edge_width(1.0), 1.0);
    assert_eq!(window_edge_width(2.0), 0.5);
    assert_eq!(window_edge_width(0.0), 1.0, "no scale yet: a whole point");
}

#[test]
fn the_grab_strip_is_centred_on_the_hairline_at_any_ratio() {
    // A split `w` wide: the sides take their shares and give up the 1 px hairline in
    // proportion (flex shrink), so the first side ends, and the line starts, at
    // `ratio * (w - line)`. The strip (`GRAB` wide) is placed at `ratio * w`, shifted by
    // `grab_shift`: its middle is the line's middle.
    let line = HAIRLINE;
    for w in [400.0_f32, 961.0] {
        for ratio in [0.1, 0.5, 0.9] {
            let line_middle = ratio * (w - line) + line / 2.0;
            let strip_start = ratio * w + grab_shift(ratio, line, GRAB);
            let strip_middle = strip_start + GRAB / 2.0;
            assert!(
                (strip_middle - line_middle).abs() < 0.01,
                "{w} at {ratio}: strip middle {strip_middle}, line middle {line_middle}"
            );
        }
    }
    assert_eq!(GRAB, 6.0, "the strip stays 6 px wide");
}

#[test]
fn the_accent_line_is_centred_in_the_strip() {
    // The 2 px line sits as far from either side of the strip, so over the hairline's
    // middle, at any ratio.
    assert_eq!(accent_offset(6.0), 2.0);
    let line = accent_offset(GRAB);
    let (before, after) = (line, GRAB - line - DIVIDER_ACTIVE);
    assert!(line >= 0.0 && after >= 0.0, "{line}");
    assert!((before - after).abs() < 1e-4, "{before} vs {after}");
    // Its middle is the hairline's middle (the strip's middle).
    let hairline_middle = (GRAB - HAIRLINE) / 2.0 + HAIRLINE / 2.0;
    assert!((line + DIVIDER_ACTIVE / 2.0 - hairline_middle).abs() < 1e-4);
}

#[test]
fn a_divider_lights_up_on_hover_or_drag_only_for_its_own_split() {
    let here = [true, false];
    let other = [true];
    assert!(!divider_active(&here, None, None));
    assert!(divider_active(&here, Some(&here), None));
    assert!(divider_active(&here, None, Some(&here)));
    assert!(!divider_active(&here, Some(&other), None));
    assert!(!divider_active(&here, None, Some(&[])));
    assert!(!divider_active(&[], Some(&here), Some(&other)));
}
