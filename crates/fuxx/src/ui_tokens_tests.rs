use super::*;

const fn rgb(v: u32) -> Rgb {
    Rgb {
        r: (v >> 16) as u8,
        g: (v >> 8) as u8,
        b: v as u8,
    }
}

#[test]
fn the_sidebars_band_and_default_width_are_the_uplifts() {
    use super::size::*;
    // Chore 2026-11-20 (critique issue 3, "fix alignment"): one line for the window's top,
    // the pane bars' middle (under the `CARD_INSET` strip); the sidebar's band reaches the
    // bars' bottom; the lights (14 pt on macOS 26) centred on the line. A new window's
    // sidebar 290, inside its limits.
    assert_eq!(CHROME_LINE, CARD_INSET + TAB_BAR / 2.0);
    assert_eq!(CHROME_LINE, 28.0);
    assert_eq!(TOP_BAND, CARD_INSET + TAB_BAR);
    assert_eq!(TRAFFIC_LIGHTS, (18.0, CHROME_LINE - LIGHT / 2.0));
    assert_eq!(LIGHT, 14.0);
    assert_eq!(SIDEBAR_DEFAULT_WIDTH, 290.0);
    assert!((SIDEBAR_MIN_WIDTH..=SIDEBAR_MAX_WIDTH).contains(&SIDEBAR_DEFAULT_WIDTH));
}

#[test]
fn contrast_is_the_wcag_ratio() {
    assert!((contrast(rgb(0x000000), rgb(0xffffff)) - 21.0).abs() < 0.01);
    assert!((contrast(rgb(0xffffff), rgb(0x000000)) - 21.0).abs() < 0.01);
    assert!((contrast(rgb(0x777777), rgb(0x777777)) - 1.0).abs() < 0.001);
    // Known value: #767676 on white is the classic 4.54:1.
    assert!((contrast(rgb(0x767676), rgb(0xffffff)) - 4.54).abs() < 0.01);
}

#[test]
fn ensure_contrast_keeps_hue() {
    let cases = [
        // Catppuccin Latte's amber on a light sidebar: darkens.
        (rgb(0xdf8e1d), rgb(0xe8ebef), MARK_MIN),
        // Gruvbox's red on its dark sidebar: lightens.
        (rgb(0xcc241d), rgb(0x212121), MARK_MIN),
        // A dull blue as text on a dark background.
        (rgb(0x3b4a7a), rgb(0x1e1e2e), TEXT_MIN),
    ];
    for (fg, bg, min) in cases {
        assert!(contrast(fg, bg) < min, "{fg:?} already passes");
        let out = ensure_contrast(fg, bg, min);
        assert!(contrast(out, bg) >= min, "{fg:?} → {out:?} on {bg:?}");
        // Just far enough: not pushed all the way to black or white.
        assert!(contrast(out, bg) < min + 0.5, "{fg:?} → {out:?} overshoots");
        let d = (hue(out) - hue(fg)).abs();
        assert!(d.min(360.0 - d) < 3.0, "{fg:?} → {out:?} changed hue");
    }
}

#[test]
fn ensure_contrast_leaves_passing_colours_alone() {
    let fg = rgb(0xcdd6f4);
    assert_eq!(ensure_contrast(fg, rgb(0x1e1e2e), TEXT_MIN), fg);
}

#[test]
fn ensure_contrast_turns_around_when_one_way_cannot_reach() {
    // Slightly lighter than a mid-grey background: white can't reach 4.5:1 there, black can.
    let bg = rgb(0x808080);
    let out = ensure_contrast(rgb(0x8a8590), bg, TEXT_MIN);
    assert!(contrast(out, bg) >= TEXT_MIN, "{out:?}");
    // Impossible floors give the better of black and white.
    assert_eq!(ensure_contrast(rgb(0x8a8590), bg, 30.0), rgb(0x000000));
}

/// The lane ink: of blue, magenta and cyan, the hue farthest from the accent and the
/// status colours; none when the best is under 25 degrees away.
#[test]
fn the_lane_ink_stands_apart_from_the_accent_and_the_status_colours() {
    let expected = [
        ("Catppuccin Latte", 0x179299),
        ("Catppuccin Mocha", 0x94e2d5),
        ("Dracula", 0xff79c6),
        ("Nord", 0xb48ead),
        ("Gruvbox Dark", 0x689d6a),
        ("TokyoNight", 0xbb9af7),
    ];
    let themes = crate::theme::every_theme();
    for (name, want) in expected {
        let theme = &themes.iter().find(|(n, _)| *n == name).expect(name).1;
        let ui = theme.ui();
        let p = theme.palette;
        let got = lane_hue(
            &[p[4], p[5], p[6]],
            &[ui.accent, ui.ring_working, ui.ring_waiting, ui.ring_done],
        );
        assert_eq!(got, Some(rgb(want)), "{name}");
    }
    // Too close to everything: none.
    let red = rgb(0xff0000);
    assert_eq!(lane_hue(&[rgb(0xff1000)], &[red]), None, "6 degrees off");
    assert_eq!(
        lane_hue(&[rgb(0xff1000), rgb(0x00ffff)], &[red]),
        Some(rgb(0x00ffff))
    );
    // A grey candidate has no hue to stand apart with; grey avoids don't count.
    let grey = rgb(0x808080);
    assert_eq!(lane_hue(&[grey], &[red]), None);
    assert_eq!(lane_hue(&[red], &[grey]), Some(red));
}
