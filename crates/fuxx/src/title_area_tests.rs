use super::*;
use crate::sidebar::FOOTER;
use crate::sidebar_toggle::{lights_clear, open_button_x};
use fuxx_ui::theme::tokens::contrast;
use fuxx_ui::theme::tokens::size::STATUS_BAR;
use fuxx_ui::theme::tokens::size::{SIDEBAR_MAX_WIDTH, SIDEBAR_MIN_WIDTH};

/// M11q Task 8: a failed command's message is in the failure colour, held to the text floor
/// on the popover's fill, in every theme; a closed entry's faint ink wins.
#[test]
fn a_failed_entry_uses_the_failure_colour() {
    for (name, theme) in fuxx_ui::theme::every_theme() {
        let ui = theme.ui();
        let usual = message_ink(false, false, &ui);
        let failed = message_ink(true, false, &ui);
        assert_eq!(usual, ui.text_dim, "{name}: the usual ink");
        assert_ne!(failed, usual, "{name}: a failure reads differently");
        let got = contrast(failed, ui.panel);
        assert!(
            got >= TEXT_MIN - 0.01,
            "{name}: failed on the popover {got:.2}"
        );
        assert_eq!(
            message_ink(true, true, &ui),
            ui.text_faint,
            "{name}: closed"
        );
        assert_eq!(
            message_ink(false, true, &ui),
            ui.text_faint,
            "{name}: closed"
        );
    }
}

#[test]
fn the_footers_three_buttons_fit_the_narrowest_sidebar_and_keep_apart() {
    for width in [SIDEBAR_MIN_WIDTH, 240.0, 260.0, 340.0, SIDEBAR_MAX_WIDTH] {
        let [plus, bell, gear] = footer_buttons(width);
        assert_eq!(plus, FOOTER_SIDE, "the + at the footer's left inset");
        assert_eq!(
            gear + FOOTER_BUTTON + FOOTER_SIDE,
            width,
            "the gear at the footer's right inset (the sidebar has no edge since M11i)"
        );
        assert_eq!(
            plus,
            width - (gear + FOOTER_BUTTON),
            "width {width}: the + and the gear mirror each other"
        );
        assert_eq!(
            bell + FOOTER_BUTTON + BAND_GAP,
            gear,
            "the bell beside the gear"
        );
        assert!(
            plus + FOOTER_BUTTON + FOOTER_GAP <= bell,
            "width {width}: no overlap"
        );
    }
    // The lead designer's spec (2026-11-22): one 28 pt box each, 8 at least before the bell.
    assert_eq!(FOOTER_BUTTON, 28.0);
    assert_eq!(FOOTER_GAP, 8.0);
}

#[test]
fn the_popover_hangs_from_the_footers_right_buttons_over_the_sidebar() {
    use fuxx_ui::theme::tokens::size::SIDEBAR_DEFAULT_WIDTH;
    for width in [
        SIDEBAR_MIN_WIDTH,
        SIDEBAR_DEFAULT_WIDTH,
        260.0,
        SIDEBAR_MAX_WIDTH,
    ] {
        let (x, _) = popover_anchor(width, 600.0, STATUS_BAR);
        let (w, right) = (popover_width(width), x + popover_width(width));
        let [_, bell, gear] = footer_buttons(width);
        assert!(
            (POPOVER_MIN..=POPOVER_WIDTH).contains(&w),
            "width {width}: {w} wide"
        );
        assert!(
            x <= bell && bell + FOOTER_BUTTON <= right,
            "width {width}: over the bell"
        );
        if width - 2.0 * FOOTER_SIDE >= POPOVER_MIN {
            // Its right edge is the gear's, and it stays over the sidebar.
            assert_eq!(
                right,
                gear + FOOTER_BUTTON,
                "width {width}: the gear's edge"
            );
            assert!(x >= FOOTER_SIDE, "width {width}: inside the sidebar");
        } else {
            // Narrower than the panel's least: from the footer's left inset, as the + menu.
            assert_eq!((x, w), (FOOTER_SIDE, POPOVER_MIN), "width {width}");
        }
    }
    // At the default width it fills the sidebar inside the footer's insets.
    assert_eq!(
        popover_width(SIDEBAR_DEFAULT_WIDTH),
        SIDEBAR_DEFAULT_WIDTH - 2.0 * FOOTER_SIDE
    );
}

#[test]
fn the_popover_opens_upward_from_the_footer_clear_of_the_band() {
    for height in [300.0, 480.0, 600.0, 1000.0] {
        let (_, y) = popover_anchor(260.0, height, STATUS_BAR);
        // The footer sits on the status bar (M11i).
        assert_eq!(
            y,
            height - STATUS_BAR - FOOTER - POPOVER_DROP,
            "just above the footer"
        );
        // The fullest list: its panel (header, padding and edge included) stays under
        // the top band, where the traffic lights are.
        let panel = PANEL_CHROME + list_room(height, STATUS_BAR);
        assert!(
            y - panel >= TOP_BAND,
            "height {height}: {} vs {TOP_BAND}",
            y - panel
        );
    }
}

#[test]
fn an_entrys_place_is_counted_up_from_the_footer() {
    let (_, y) = popover_anchor(260.0, 600.0, STATUS_BAR);
    // The last of three ends one padding and the edge above the anchor.
    let last = entry_top(2, 3, 260.0, 600.0);
    assert_eq!(last + ENTRY, y - 1.0 - PADDING);
    assert_eq!(entry_top(1, 3, 260.0, 600.0) + ENTRY + ENTRY_GAP, last);
    // A list that scrolls fills `list_room`, whatever its length.
    let top = entry_top(0, 50, 260.0, 600.0);
    assert_eq!(top, y - 1.0 - PADDING - list_room(600.0, STATUS_BAR));
}

/// Critique issue 5 (2026-11-20): collapsed, there is no band over the card; the sidebar
/// button, the 🔔 and the ⚙ sit by the traffic lights in a row, in the top-left pane's bar,
/// whose tabs start `RESERVE_GAP` past the ⚙.
#[test]
fn collapsed_the_bands_buttons_sit_by_the_lights_and_the_tabs_start_after_them() {
    use crate::sidebar_toggle::lights_clear;
    assert_eq!(band_buttons(false), [84.0, 112.0, 140.0]);
    for fs in [false, true] {
        let [sidebar, bell, gear] = band_buttons(fs);
        assert_eq!(
            sidebar,
            lights_clear(fs),
            "{fs}: the sidebar button by the lights"
        );
        assert_eq!(bell, sidebar + HIT + BAND_GAP, "{fs}: the bell next");
        assert_eq!(gear, bell + HIT + BAND_GAP, "{fs}: then the gear");
        assert_eq!(
            band_reserve(fs),
            gear + HIT + RESERVE_GAP,
            "{fs}: the tabs' start"
        );
    }
    assert_eq!(band_reserve(false), 176.0);
}

#[test]
fn the_band_popover_drops_from_the_bell_inside_the_window() {
    for fs in [false, true] {
        let (l, t) = band_popover_anchor(fs);
        assert_eq!(l, band_buttons(fs)[1], "{fs}: its left edge the bell's");
        assert_eq!(t, TOP_BAND + POPOVER_DROP, "{fs}: just under the bars");
    }
    for w in [300.0, 360.0, 760.0, 960.0, 1600.0] {
        let pw = band_popover_width(w);
        assert!(
            (POPOVER_MIN..=POPOVER_WIDTH).contains(&pw),
            "width {w}: {pw} wide"
        );
    }
    assert_eq!(band_popover_width(1600.0), POPOVER_WIDTH);
    assert_eq!(band_popover_width(300.0), 300.0 - 2.0 * EDGE_MARGIN);
}

/// M11v part 3: with the status bar off, the footer sits on the window's bottom and the
/// popovers come down with it (no 22 pt gap); the band's list may reach lower.
#[test]
fn with_the_status_bar_off_the_popovers_use_its_room() {
    let (_, y) = popover_anchor(260.0, 600.0, 0.0);
    assert_eq!(y, 600.0 - FOOTER - POPOVER_DROP);
    assert_eq!(popover_anchor(260.0, 600.0, STATUS_BAR).1, y - STATUS_BAR);
    assert!(list_room(400.0, 0.0) >= list_room(400.0, STATUS_BAR));
    assert!(band_list_room(400.0, 0.0) >= band_list_room(400.0, STATUS_BAR));
}

#[test]
fn the_band_popovers_list_stops_above_the_status_bar() {
    for h in [300.0, 480.0, 600.0, 1000.0] {
        let (_, t) = band_popover_anchor(false);
        assert!(
            t + PANEL_CHROME + band_list_room(h, STATUS_BAR) <= h - STATUS_BAR - EDGE_MARGIN,
            "height {h}: {} vs {}",
            t + PANEL_CHROME + band_list_room(h, STATUS_BAR),
            h - STATUS_BAR - EDGE_MARGIN
        );
        assert!(
            band_list_room(h, STATUS_BAR) <= LIST_MAX,
            "height {h}: at most LIST_MAX"
        );
    }
    assert_eq!(band_list_room(100.0, STATUS_BAR), 0.0);
}

#[test]
fn a_band_entrys_place_is_counted_down_from_the_band() {
    assert_eq!(
        band_entry_top(0),
        TOP_BAND + POPOVER_DROP + 1.0 + PADDING + HEADER + PADDING
    );
    assert_eq!(band_entry_top(1), band_entry_top(0) + ENTRY + ENTRY_GAP);
}

#[test]
fn the_title_shows_where_it_fits() {
    assert!(
        shows_title(240.0, 960.0, false),
        "the default sidebar shows it"
    );
    assert!(
        !shows_title(180.0, 960.0, false),
        "too narrow beside the lights"
    );
    assert!(shows_title(180.0, 960.0, true), "no lights in full screen");
    let t = 2.0 * (84.0 + TITLE_ROOM / 2.0);
    assert!(shows_title(t, 960.0, false), "at the threshold {t}");
    assert!(
        !shows_title(t - 0.5, 960.0, false),
        "just under the threshold {t}"
    );
    assert_eq!(TITLE, "the Fuxx?");
}

#[test]
fn the_title_never_meets_the_lights_or_the_button() {
    for fs in [false, true] {
        let mut was = false;
        for k in 0..=440 {
            let w = 180.0 + k as f32 * 0.5;
            let shown = shows_title(w, w, fs);
            assert!(
                shown || !was,
                "full screen {fs}: shown, then not at {w} (not monotonic)"
            );
            was = shown;
            if shown {
                assert!(
                    w / 2.0 - TITLE_ROOM / 2.0 >= lights_clear(fs),
                    "full screen {fs}, width {w}: over the lights"
                );
                assert!(
                    w / 2.0 + TITLE_ROOM / 2.0 + TITLE_GAP <= open_button_x(w),
                    "full screen {fs}, width {w}: into the button"
                );
            }
        }
    }
}

#[test]
fn in_a_window_narrower_than_the_sidebar_the_title_keeps_clear_of_the_button() {
    use crate::sidebar_toggle::open_button_at;
    use fuxx_ui::theme::tokens::size::{SIDEBAR_MAX_WIDTH, SIDEBAR_MIN_WIDTH};
    // 240 pt sidebar, 200 pt window: the button comes in to 168, the title (88..152, 8 short
    // of it) still fits; at 180 pt the button (148) would meet it, so it goes.
    assert!(shows_title(240.0, 200.0, false));
    assert!(!shows_title(240.0, 180.0, false));
    for fs in [false, true] {
        let mut s = SIDEBAR_MIN_WIDTH;
        while s <= SIDEBAR_MAX_WIDTH {
            for k in 0..=220 {
                let w = 60.0 + k as f32 * 2.0;
                if shows_title(s, w, fs) {
                    let (left, right) = (s / 2.0 - TITLE_ROOM / 2.0, s / 2.0 + TITLE_ROOM / 2.0);
                    assert!(
                        left >= lights_clear(fs),
                        "full screen {fs}, sidebar {s}, window {w}: over the lights"
                    );
                    assert!(
                        right + TITLE_GAP <= open_button_at(s, w),
                        "full screen {fs}, sidebar {s}, window {w}: into the button"
                    );
                }
                // A window at least as wide as the sidebar changes nothing.
                if w >= s {
                    assert_eq!(shows_title(s, w, fs), shows_title(s, s, fs));
                }
            }
            s += 5.0;
        }
    }
}
