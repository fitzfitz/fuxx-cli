use super::*;

/// Chore 2026-12-08: a tooltip is at most `TIP_MAX` wide; one whose widest line (plus its
/// padding and edges) wouldn't fit wraps at that width, a shorter one stays one line.
#[test]
fn a_long_tip_wraps_at_its_max() {
    assert_eq!(TIP_MAX, 420.0);
    assert!(!tip_wraps(120.0));
    assert!(!tip_wraps(TIP_MAX - 2.0 * TIP_PAD_X - 2.0));
    assert!(tip_wraps(TIP_MAX - 2.0 * TIP_PAD_X - 1.0));
    assert!(tip_wraps(1600.0));
}

#[test]
fn the_open_button_sits_at_the_sidebars_right_edge_on_the_gears_centre() {
    use crate::title_area::{FOOTER_BUTTON, footer_buttons};
    for w in [180.0, 240.0, 260.0, 340.0, 400.0] {
        assert_eq!(
            open_button_x(w) + HIT + OPEN_EDGE,
            w,
            "width {w}: the band's edge"
        );
        assert_eq!(
            open_button_x(w) + HIT / 2.0,
            footer_buttons(w)[2] + FOOTER_BUTTON / 2.0,
            "width {w}: over the footer gear's centre"
        );
    }
    // Centred on the lights: the window's one line (critique issue 3).
    assert_eq!(BUTTON_Y + HIT / 2.0, CHROME_LINE);
    assert_eq!(lights_clear(false), 84.0);
    assert_eq!(lights_clear(true), 13.0);
}

#[test]
fn the_open_button_stays_in_a_window_narrower_than_the_sidebar() {
    use fuxx_ui::theme::tokens::size::{SIDEBAR_MAX_WIDTH, SIDEBAR_MIN_WIDTH};
    // As wide as the sidebar or wider: at the sidebar band's right edge, as ever.
    assert_eq!(open_button_at(240.0, 960.0), open_button_x(240.0));
    assert_eq!(open_button_at(240.0, 240.0), open_button_x(240.0));
    // Narrower: `BAND_EDGE` in from the window's right edge.
    assert_eq!(open_button_at(240.0, 200.0), 200.0 - BAND_EDGE - HIT);
    let mut s = SIDEBAR_MIN_WIDTH;
    while s <= SIDEBAR_MAX_WIDTH {
        for k in 0..=200 {
            let w = 60.0 + k as f32 * 2.0;
            let x = open_button_at(s, w);
            assert!(
                x + HIT + BAND_EDGE <= w,
                "sidebar {s}, window {w}: off the window"
            );
            assert!(
                x <= open_button_x(s),
                "sidebar {s}, window {w}: past the band's edge"
            );
        }
        s += 10.0;
    }
}

/// Your screenshot (2026-11-20, "fix alignment and add more acceptable gaps"): the button
/// was tight on the green light. The lights on macOS 26 are 14 pt, 22 apart; the icon now
/// starts `LIGHTS_GAP` past the green one's edge.
#[test]
fn the_band_button_keeps_a_clear_gap_after_the_lights() {
    use fuxx_ui::theme::tokens::size::{LIGHT, LIGHT_PITCH, TRAFFIC_LIGHTS};
    let green_edge = TRAFFIC_LIGHTS.0 + 2.0 * LIGHT_PITCH + LIGHT;
    assert_eq!(green_edge, 76.0);
    let icon_left = lights_clear(false) + (HIT - ICON) / 2.0;
    assert_eq!(icon_left - green_edge, LIGHTS_GAP);
    assert_eq!(LIGHTS_GAP, 12.0);
}

#[test]
fn the_slide_eases_out_and_ends_on_the_target() {
    let at = |ms: u64, showing| {
        let from = if showing { 0.0 } else { 1.0 };
        shown_fraction(Duration::from_millis(ms), from, showing)
    };
    assert_eq!(at(0, true), 0.0);
    assert_eq!(at(0, false), 1.0);
    assert_eq!(at(160, true), 1.0);
    assert_eq!(at(160, false), 0.0);
    assert_eq!(at(400, true), 1.0, "stays at the end");
    // Ease-out: past half way by half the time, and always rising.
    assert!(at(80, true) > 0.5);
    assert!(at(40, true) < at(80, true) && at(80, true) < at(120, true));
    // Showing and hiding mirror each other.
    assert!((at(50, true) + at(50, false) - 1.0).abs() < 1e-6);
}

#[test]
fn a_slide_turned_back_half_way_starts_where_the_other_had_got_to() {
    // Hiding, 60 ms in, then shown again: the new slide starts at that fraction, no jump.
    let hiding = Slide {
        showing: false,
        since: Instant::now() - Duration::from_millis(60),
        from: 1.0,
    };
    let now = hiding.shown();
    assert!(now > 0.0 && now < 1.0, "{now}");
    let back = Slide::start(true, Some(hiding));
    assert!((back.from - now).abs() < 0.02, "{} vs {now}", back.from);
    let at = |ms: u64| shown_fraction(Duration::from_millis(ms), 0.4, true);
    assert_eq!(at(0), 0.4);
    assert_eq!(at(160), 1.0);
    assert!(at(40) > 0.4 && at(40) < at(80) && at(80) < 1.0);
    // Hiding from part way, too.
    assert_eq!(shown_fraction(Duration::ZERO, 0.7, false), 0.7);
    assert_eq!(shown_fraction(Duration::from_millis(160), 0.7, false), 0.0);
    // No slide under way: from fully out (showing) or fully in (hiding).
    assert_eq!(Slide::start(true, None).from, 0.0);
    assert_eq!(Slide::start(false, None).from, 1.0);
}

#[test]
fn the_tooltip_names_what_a_click_does() {
    assert_eq!(tooltip_text(false), "Hide sidebar (⌘\\)");
    assert_eq!(tooltip_text(true), "Show sidebar (⌘\\)");
}
