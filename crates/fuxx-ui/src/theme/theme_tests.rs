use super::*;
use crate::theme::tokens::{contrast, hue};
use fuxx_base::config::Entry;
use std::path::{Path, PathBuf};

const MOCHA: &str = "palette = 1=#f38ba8\nbackground = #1e1e2e\nforeground = #cdd6f4\ncursor-color = #f5e0dc\nselection-background = #585b70\ntheme = Nested\nconfig-file = evil";
fn entries(text: &str) -> Vec<Entry> {
    fuxx_base::config::parse(text)
}
fn read(name: &str) -> Option<String> {
    (name == "Catppuccin Mocha").then(|| MOCHA.to_string())
}

/// Batch 3, chore 4: the menu's Move to Trash reads on the menu and on its lit row, on every
/// theme, and is the waiting colour's family (not the text).
#[test]
fn the_menus_danger_reads_on_the_menu_and_its_lit_row_on_every_theme() {
    for (name, theme) in every_theme() {
        let ui = theme.ui();
        for on in [ui.panel, ui.panel_hover] {
            assert!(
                contrast(ui.menu_danger, on) >= TEXT_MIN,
                "{name}: {:?} on {on:?}",
                ui.menu_danger
            );
        }
        assert_ne!(ui.menu_danger, ui.text, "{name}");
    }
}

/// Chore 2026-11-20 (your call: "give each theme its own chrome colours"): a theme sets its
/// chrome's accent, canvas and status colours with `chrome-*` keys; empty clears one.
#[test]
fn a_theme_can_set_its_own_chrome_colours() {
    let mut t = Theme::default();
    apply(
        &mut t,
        &entries(
            "chrome-accent = #cba6f7\nchrome-canvas = #11111b\nchrome-working = #fab387\n\
                 chrome-waiting = #f38ba8\nchrome-done = #a6e3a1",
        ),
    );
    assert_eq!(
        t.chrome,
        Chrome {
            accent: Some(hex(0xcba6f7)),
            canvas: Some(hex(0x11111b)),
            working: Some(hex(0xfab387)),
            waiting: Some(hex(0xf38ba8)),
            done: Some(hex(0xa6e3a1)),
        }
    );
    apply(&mut t, &entries("chrome-accent =\nchrome-done = nope"));
    assert_eq!(t.chrome.accent, None, "empty clears it");
    assert_eq!(t.chrome.done, Some(hex(0xa6e3a1)), "a bad value is skipped");
}

/// The chrome's own colours replace the derived ones (held to the same floors: these read).
#[test]
fn a_themes_chrome_colours_replace_the_derived_ones() {
    let mut t = Theme {
        background: hex(0x1e1e2e),
        foreground: hex(0xcdd6f4),
        ..Theme::default()
    };
    let derived = t.ui();
    t.chrome = Chrome {
        accent: Some(hex(0xcba6f7)),
        canvas: Some(hex(0x11111b)),
        working: Some(hex(0xfab387)),
        waiting: Some(hex(0xf38ba8)),
        done: Some(hex(0xa6e3a1)),
    };
    let ui = t.ui();
    assert_eq!(ui.sidebar_background, hex(0x11111b));
    assert_eq!(ui.accent, hex(0xcba6f7));
    assert_eq!(ui.ring_working, hex(0xfab387));
    assert_eq!(ui.ring_waiting, hex(0xf38ba8));
    assert_eq!(ui.ring_done, hex(0xa6e3a1));
    assert_ne!(ui.accent, derived.accent, "not the theme's blue");
}

/// Every built-in theme has its own chrome (2026-11-20), and its accent stands apart from
/// its status colours (one accent; colour otherwise means status).
#[test]
fn every_builtin_theme_has_its_own_chrome() {
    for (name, theme) in every_theme() {
        if name == "default" {
            continue;
        }
        let c = theme.chrome;
        let all = [c.accent, c.canvas, c.working, c.waiting, c.done];
        assert!(all.iter().all(Option::is_some), "{name}: {c:?}");
        let ui = theme.ui();
        for (what, status) in [
            ("working", ui.ring_working),
            ("waiting", ui.ring_waiting),
            ("done", ui.ring_done),
        ] {
            let d = (hue(ui.accent) - hue(status)).abs();
            let d = d.min(360.0 - d);
            assert!(d >= 25.0, "{name}: the accent {d}° from {what}");
        }
    }
}

/// M11ab rework: the card surface and the composer step up from the terminal background
/// (outer box, inner box, their edges, the inner box's top edge lightest), each apart from
/// the one below; text reads on every one of them, in every theme.
#[test]
fn the_composer_and_cards_step_up_and_text_reads() {
    for (name, theme) in every_theme() {
        let ui = theme.ui();
        let bg = theme.background;
        let steps = [
            ("outer", ui.composer_outer, bg),
            ("inner", ui.composer_inner, ui.composer_outer),
            ("outer edge", ui.composer_edge, ui.composer_outer),
            ("card edge", ui.card_edge, ui.card_surface),
        ];
        for (what, c, below) in steps {
            assert_ne!(c, below, "{name}: {what} stands apart");
        }
        // (A dark theme's lit top: `the_composer_is_raised`; a card is the panel since the
        // designer's call.)
        for (what, on) in [
            ("card surface", ui.card_surface),
            ("outer", ui.composer_outer),
            ("inner", ui.composer_inner),
        ] {
            for (ink, c) in [("text", ui.text), ("text_dim", ui.text_dim)] {
                let r = contrast(c, on);
                assert!(r >= TEXT_MIN, "{name}: {ink} on {what} is {r:.2}");
            }
        }
    }
}

/// The palette chore (your words: "learn this app's color palette", then "yes adapt it"):
/// what you work in on the panel is raised, lighter than the panel: the composer's outer box,
/// then its inner box; its edges lighter than its fill, the inner box's top the lightest.
#[test]
fn the_composer_is_raised() {
    // The designer's call (your words: "I'd go with that agent suggestion"): raised is
    // lighter on every theme, a light one's inner box near white like an input field; a
    // dark one's top edge lit, a light one's top edge its plain edge (a lit line vanishes
    // on white); its edges show on what they divide.
    for (name, theme) in every_theme() {
        let ui = theme.ui();
        let l = luminance;
        assert!(
            l(ui.composer_outer) > l(theme.background),
            "{name}: outer over the panel"
        );
        assert!(
            l(ui.composer_inner) > l(ui.composer_outer),
            "{name}: inner over the outer"
        );
        for (what, edge, on) in [
            ("outer edge", ui.composer_edge, theme.background),
            ("outer edge", ui.composer_edge, ui.composer_outer),
        ] {
            let r = contrast(edge, on);
            assert!(r >= SOFT_LINE_MIN, "{name}: {what} {r:.2}");
        }
    }
}

/// The designer's right-panel redesign: its tabs, header button and filter field are
/// neutral steps above the panel's `side` (hover 4 %, selected 8 %, the field 5 %), and text
/// reads on all of them.
#[test]
fn the_right_panel_steps_are_neutral() {
    for (name, theme) in every_theme() {
        let ui = theme.ui();
        let fg = theme.foreground;
        assert_eq!(ui.side_tab_hover, mix(ui.side, fg, 0.04), "{name}");
        assert_eq!(ui.side_tab_selected, mix(ui.side, fg, 0.08), "{name}");
        assert_eq!(ui.side_field, mix(ui.side, fg, 0.05), "{name}");
        for on in [ui.side_tab_hover, ui.side_tab_selected, ui.side_field] {
            for ink in [ui.text, ui.text_dim] {
                let r = contrast(ink, on);
                assert!(r >= TEXT_MIN, "{name}: {r:.2}");
            }
        }
    }
}

/// The folder-tab composer: the branch pill under the pointer is a step over the pills'
/// `composer_inner` (5 % toward the ink), and its text still reads.
#[test]
fn the_composer_pill_hover_is_a_step_over_the_pills() {
    for (name, theme) in every_theme() {
        let ui = theme.ui();
        assert_eq!(
            ui.composer_pill_hover,
            mix(ui.composer_inner, theme.foreground, 0.05)
        );
        let r = contrast(ui.text, ui.composer_pill_hover);
        assert!(r >= TEXT_MIN, "{name}: {r:.2}");
    }
}

/// The designer's call: a command card is the panel with a hairline edge (the reference's
/// edged cards), not a fill lighter than the composer you type in.
#[test]
fn cards_are_edged_not_filled() {
    for (name, theme) in every_theme() {
        let ui = theme.ui();
        assert_eq!(ui.card_surface, theme.background, "{name}");
        let r = contrast(ui.card_edge, ui.card_surface);
        assert!(r >= SOFT_LINE_MIN, "{name}: {r:.2}");
    }
}

/// The designer's call: selection is neutral (the reference's), the accent kept for the
/// 2 pt bar at the selected row's left; faint text is dim text (two greys, rank by size).
#[test]
fn selection_is_neutral_and_faint_is_dim() {
    for (name, theme) in every_theme() {
        let ui = theme.ui();
        let fg = theme.foreground;
        assert_eq!(
            ui.row_selected,
            mix(ui.sidebar_background, fg, 0.08),
            "{name}"
        );
        assert_eq!(ui.row_hover, mix(ui.sidebar_background, fg, 0.04), "{name}");
        assert_eq!(ui.tab_active, mix(ui.card, fg, 0.06), "{name}");
        assert_eq!(ui.text_faint, ui.text_dim, "{name}");
        // A lifted or pressed row (a dragged row's copy) stands clear of the selection.
        let r = contrast(ui.row_active, ui.row_selected);
        assert!(r >= 1.05, "{name}: row_active on the selection {r:.3}");
    }
}

/// The palette chore: a pressed or hovered title-bar button's fill (`panel_hover`) shows on
/// the panel it sits on in every theme (Latte's lighter panel had met it).
#[test]
fn panel_hover_shows_on_the_panel() {
    for (name, theme) in every_theme() {
        let ui = theme.ui();
        let r = contrast(ui.panel_hover, ui.card);
        assert!(r >= SOFT_LINE_MIN, "{name}: {r:.3}");
    }
}

/// The palette chore: the panel a quiet step below the window, as the reference app's
/// (`#23241f` in `#2a2b26`, 1.1:1), not a deep well.
#[test]
fn the_panel_is_a_small_step_below_the_window() {
    for (name, theme) in every_theme() {
        let r = contrast(theme.background, theme.ui().sidebar_background);
        assert!((1.05..=1.25).contains(&r), "{name}: {r:.2}");
    }
}

/// The palette chore: dim text keeps its distance from the full text (the reference app's
/// `#878781` under `#f7f7f0`), as far as reading on every surface allows: 1.5:1 or more in
/// every theme with the chrome text at 30 % (Mocha 1.98, Latte 1.64, Nord 1.56; Latte was
/// 1.12 before the palette chore).
#[test]
fn dim_text_keeps_its_distance() {
    for (name, theme) in every_theme() {
        let ui = theme.ui();
        let gap = contrast(ui.text, ui.text_dim);
        assert!(gap >= 1.5, "{name}: text to dim {gap:.2}");
    }
}

/// The dark-panel chore (your words: "It supposed to be darker in the floating panel and the
/// window background is ligher. Can we switch it?", then B): the panel (the terminal) is
/// the darker surface, the window (the sidebar) the lighter, in every theme.
#[test]
fn the_panel_is_darker_than_the_window() {
    for (name, theme) in every_theme() {
        let ui = theme.ui();
        assert!(
            luminance(theme.background) < luminance(ui.sidebar_background),
            "{name}: panel {:?} window {:?}",
            theme.background,
            ui.sidebar_background
        );
    }
}

/// The switch moves the two colours as they are: the theme's own canvas becomes the panel,
/// its background the window.
#[test]
fn mocha_and_latte_switch_their_two_colours() {
    let themes = every_theme();
    let named = |name: &str| themes.iter().find(|(n, _)| *n == name).unwrap().1;
    // The palette chore: the panel a quiet step from the window (dark 17 % toward black,
    // light 5 % toward the ink), not the theme's deep canvas.
    let mocha = named("Catppuccin Mocha");
    assert_eq!(mocha.background, mix(hex(0x1e1e2e), hex(0x000000), 0.22));
    assert_eq!(mocha.ui().sidebar_background, hex(0x1e1e2e));
    let latte = named("Catppuccin Latte");
    assert_eq!(latte.background, mix(hex(0xeff1f5), hex(0x4c4f69), 0.05));
    assert_eq!(latte.ui().sidebar_background, hex(0xeff1f5));
}

/// A theme with no canvas of its own: the panel is today's derived canvas (dark: 42 % toward
/// black), the window its background.
#[test]
fn a_theme_without_a_canvas_derives_its_panel() {
    let t = resolve(
        &fuxx_base::config::parse("background = #202020"),
        true,
        &|_| None,
    );
    assert_eq!(t.background, mix(hex(0x202020), hex(0x000000), 0.22));
    assert_eq!(t.ui().sidebar_background, hex(0x202020));
}

/// M11r's coloured avatars, back in part 10 of the chores after M11q (your words: "it has
/// colorful avatars, why we dont do that?"): each tile is a gradient of its colour whose
/// letters read on both ends, and it shows apart from the card.
#[test]
fn every_avatar_tile_is_coloured_and_its_letters_read() {
    for (name, theme) in every_theme() {
        let ui = theme.ui();
        for (c, (top, bottom, ink)) in TabColor::ALL.into_iter().zip(ui.avatars) {
            assert!(contrast(ink, top) >= TEXT_MIN, "{name} {c:?}: on its top");
            assert!(
                contrast(ink, bottom) >= TEXT_MIN,
                "{name} {c:?}: on its bottom"
            );
            assert_ne!(top, ui.card, "{name} {c:?}: a coloured tile");
        }
    }
}

/// Chore 2026-11-20, part 9 (your words: "make it darker all those borders"): on a dark theme
/// the card's border (the sidebar's lines and boxes, the hairlines in the card) sits closer to
/// what it's drawn on, yet still shows (`SOFT_LINE_MIN`).
#[test]
fn dark_theme_borders_are_darker_but_still_show() {
    for (name, theme) in every_theme() {
        if !theme.is_dark() {
            continue;
        }
        let ui = theme.ui();
        let on_card = contrast(ui.card_border, ui.card);
        let on_canvas = contrast(ui.card_border, ui.sidebar_background);
        // (Before: 1.48 to 1.76.) Quiet on the lighter surface, a little more apart on the
        // darker one: since the dark-panel chore the card is the darker (the bounds switched
        // with the two colours). 1.45 on the canvas since the panel's 22 % step (your call
        // on the designer's flag): held at 1.2 on the darker card, Nord's line sits at 1.41
        // on the lighter window.
        assert!(on_canvas < 1.45, "{name}: on the canvas {on_canvas:.2}");
        assert!(on_card <= 1.55, "{name}: on the card {on_card:.2}");
        for (what, on) in [
            ("canvas", ui.sidebar_background),
            ("card", ui.card),
            ("side", ui.side),
            ("raised", ui.raised),
        ] {
            let r = contrast(ui.card_border, on);
            assert!(r >= SOFT_LINE_MIN, "{name}: on {what} {r:.2}");
        }
    }
}

/// Chore 2026-11-20, part 8 (your words: "I meant this border … the window edge border and the
/// inside border (vertical)", almost the outer background): macOS's light rim adds light over
/// what is under it, so on a dark theme the line under it is black, the darkest the rim can
/// read; a light theme draws no line (the canvas itself).
#[test]
fn the_window_edge_is_black_on_dark_themes_and_absent_on_light() {
    for (name, theme) in every_theme() {
        let ui = theme.ui();
        let expected = if theme.is_dark() {
            Rgb { r: 0, g: 0, b: 0 }
        } else {
            ui.sidebar_background
        };
        assert_eq!(ui.window_edge, expected, "{name}");
    }
}

#[test]
fn ui_is_computed_once_per_theme() {
    let t = Theme::default();
    let t2 = Theme {
        background: hex(0xfdf6e3),
        foreground: hex(0x657b83),
        ..Theme::default()
    };
    // Whatever an earlier test on this thread left in the cache, start from a theme
    // neither `t` nor `t2` is, so the counts below don't depend on test order.
    Theme {
        background: hex(0x010203),
        ..Theme::default()
    }
    .ui();
    let base = ui_computations();
    let a = t.ui();
    assert_eq!(t.ui(), a);
    assert_eq!(ui_computations() - base, 1);
    let b = t2.ui();
    assert_eq!(ui_computations() - base, 2);
    assert_ne!(a, b);
    assert_eq!(t.ui(), a);
    assert_eq!(ui_computations() - base, 3);
    for (name, theme) in every_theme() {
        assert_eq!(theme.ui(), theme.ui_uncached(), "{name}");
        assert_eq!(theme.ui(), theme.ui_uncached(), "{name} (cached)");
    }
}

#[test]
fn ui_follows_a_live_edit_of_one_colour() {
    let mut t = Theme::default();
    let before = t.ui();
    // Same name-less theme, one field changed: the cache must not hand back the old chrome.
    t.background = hex(0x203040);
    assert_ne!(t.ui(), before);
    assert_eq!(t.ui(), t.ui_uncached());
    let mut u = t;
    u.palette[4] = hex(0x123456);
    assert_eq!(u.ui(), u.ui_uncached());
    let mut v = t;
    v.cursor = Some(hex(0xff0000));
    assert_eq!(v.ui(), v.ui_uncached());
}

#[test]
fn defaults_are_ghosttys() {
    let t = Theme::default();
    assert_eq!(
        (t.background, t.foreground),
        (
            parse_color("#282c34").unwrap(),
            parse_color("ffffff").unwrap()
        )
    );
    assert_eq!(t.palette[1], parse_color("cc6666").unwrap());
    assert_eq!(t.palette[15], parse_color("eaeaea").unwrap());
}

#[test]
fn a_named_theme_loads_and_user_values_override_it() {
    let t = resolve(
        &entries("theme = Catppuccin Mocha\nbackground = #000000"),
        true,
        &read,
    );
    assert_eq!(t.background, parse_color("000000").unwrap()); // the user's own value wins
    assert_eq!(t.foreground, parse_color("cdd6f4").unwrap()); // the theme fills in the rest
    assert_eq!(t.palette[1], parse_color("f38ba8").unwrap());
    assert_eq!(t.cursor, parse_color("f5e0dc"));
}

#[test]
fn light_dark_pair_picks_by_appearance() {
    let e = entries("theme = light:Nope,dark:Catppuccin Mocha");
    // Mocha's window is its background; its panel its canvas (the dark-panel chore).
    assert_eq!(
        resolve(&e, true, &read).chrome.canvas,
        parse_color("1e1e2e")
    );
    // "Nope" missing → defaults (settled: the dark panel, the one selection)
    assert_eq!(resolve(&e, false, &read), resolve(&[], false, &read));
}

#[test]
fn bad_values_are_skipped() {
    let t = resolve(
        &entries(
            "background = navy\nforeground = #12345\npalette = 300=#ffffff\npalette = x=#ffffff\npalette = 0x2=#010203\ncursor-color = cell-foreground",
        ),
        true,
        &read,
    );
    assert_eq!(
        (t.background, t.foreground),
        (
            Theme::default().with_dark_panel().background,
            Theme::default().foreground
        )
    );
    assert_eq!(t.palette[2], parse_color("010203").unwrap());
    assert_eq!(t.cursor, None);
}

#[test]
fn empty_value_resets_and_missing_theme_keeps_defaults() {
    let t = resolve(
        &entries("background = #000000\nbackground =\ntheme = Nope"),
        true,
        &read,
    );
    assert_eq!(t, resolve(&[], true, &read));
    let mut defaults = Theme::default().with_dark_panel();
    defaults.selection_background = t.selection_background;
    assert_eq!(t, defaults);
}

/// Your own `background` over a theme: the panel derives from it (dark: 42 % toward black),
/// your colour the window; the theme's canvas, picked for its own background, is dropped.
#[test]
fn your_own_background_makes_the_panel() {
    let t = resolve(
        &entries("theme = Catppuccin Mocha\nbackground = #303030"),
        true,
        &|n| builtin_theme(n).map(str::to_string),
    );
    assert_eq!(t.background, mix(hex(0x303030), hex(0x000000), 0.22));
    assert_eq!(t.chrome.canvas, Some(hex(0x303030)));
}

#[test]
fn user_theme_dir_is_fuxx_own() {
    assert_eq!(
        user_theme_dir(Path::new("/h"), None),
        PathBuf::from("/h/.config/fuxx/themes")
    );
    assert_eq!(
        user_theme_dir(Path::new("/h"), Some(Path::new("/x"))),
        PathBuf::from("/x/fuxx/themes")
    );
}

#[test]
fn builtin_themes_load_and_change_colors() {
    for name in BUILTIN_THEMES {
        let text = builtin_theme(name).unwrap_or_else(|| panic!("{name} missing"));
        let t = resolve(&entries(&format!("theme = {name}")), true, &|n| {
            builtin_theme(n).map(str::to_string)
        });
        assert_ne!(t, Theme::default(), "{name} changed nothing");
        assert!(text.contains("palette = 1="), "{name} has a palette");
    }
    assert_eq!(builtin_theme("catppuccin mocha"), None); // exact names only
    assert_eq!(builtin_theme("Nope"), None);
}

#[test]
fn every_builtin_theme_meets_the_floors() {
    let mut failures = vec![];
    for (name, theme) in every_theme() {
        for p in theme.drawn_pairs() {
            let ratio = contrast(p.fg, p.bg);
            if ratio < p.min {
                failures.push(format!(
                    "{name}: {} on {} is {ratio:.2}, needs {}",
                    p.fg_name, p.bg_name, p.min
                ));
            }
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

#[test]
fn text_on_the_accent_reads_in_every_theme() {
    for (name, theme) in every_theme() {
        let ui = theme.ui();
        let ratio = contrast(ui.on_accent, ui.accent);
        assert!(ratio >= TEXT_MIN, "{name}: on_accent is {ratio:.2}");
        // It is the drawn pair the contrast test and the swatch board know.
        assert!(
            theme
                .drawn_pairs()
                .iter()
                .any(|p| p.fg_name == "on_accent" && p.bg_name == "accent")
        );
    }
    // The theme's own ink, whichever reads better: dark ink on a light accent (Mocha's
    // blue), the light background on a dark one.
    let (dark, light) = (hex(0x1e1e2e), hex(0xeff1f5));
    assert_eq!(on_accent(hex(0x89b4fa), dark, hex(0xcdd6f4)), dark);
    assert_eq!(on_accent(hex(0x1e40af), light, hex(0x4c4f69)), light);
    // Short of 4.5:1 (Latte's blue on its own background is 4.35): pushed, hue kept.
    let latte_blue = hex(0x1e66f5);
    let out = on_accent(latte_blue, light, hex(0x4c4f69));
    assert!(contrast(light, latte_blue) < TEXT_MIN);
    assert!(contrast(out, latte_blue) >= TEXT_MIN, "{out:?}");
    // A mid-grey accent: still readable one way or the other.
    let grey = hex(0x777777);
    assert!(contrast(on_accent(grey, grey, grey), grey) >= TEXT_MIN);
}

/// Batch 3, chore 3 (your call, 2026-11-23: "should it be blue apply everywhere? because its
/// like a default color for text blocking"): one selection blue on every theme, whatever its
/// accent: macOS's own selection blue (dark #3f638b, light #b3d7ff), eased toward the card only
/// where a theme needs it for the text to read (4.5:1); always visible (1.25:1) on the page,
/// the box fill and the sidebar it is drawn over.
#[test]
fn the_selection_is_one_blue_on_every_theme() {
    let h = |c: Rgb| format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b);
    for (name, theme) in every_theme() {
        let ui = theme.ui();
        let s = ui.selection;
        assert!(
            s.b > s.r && s.b >= s.g,
            "{name}: the selection {} isn't blue",
            h(s)
        );
        let reads = contrast(ui.text, s);
        assert!(
            reads >= TEXT_MIN,
            "{name}: text on the selection {reads:.2}"
        );
        for (what, on) in [
            ("page", ui.card),
            ("box", ui.composer_inner),
            ("sidebar", ui.sidebar_background),
        ] {
            let shows = contrast(s, on);
            assert!(shows >= 1.25, "{name}: only {shows:.2} on the {what}");
        }
    }
    let get = |n: &str| every_theme().into_iter().find(|(k, _)| *k == n).unwrap().1;
    // The default dark theme (was #384451, a grey slate) and Latte (was mauve #c6b0eb).
    assert_eq!(h(get("default").ui().selection), "#3f638b");
    // Latte's page is so light the pale blue steps one 5 % deeper to show.
    assert_eq!(h(get("Catppuccin Latte").ui().selection), "#aad2ff");
    assert_eq!(h(get("Catppuccin Mocha").ui().selection), "#3f638b");
}

/// Batch 3, chore 3: the terminal's selection is the chrome's (`ui.selection`), its glyphs
/// kept (no `selection-foreground`), on every built-in theme; only a `selection-background`
/// in your own config wins.
#[test]
fn terminal_selection_is_the_chrome_selection_unless_you_set_one() {
    let read = |n: &str| builtin_theme(n).map(str::to_string);
    for name in BUILTIN_THEMES {
        let t = resolve(&parse(&format!("theme = {name}")), true, &read);
        assert_eq!(t.selection_background, Some(t.ui().selection), "{name}");
        assert_eq!(t.selection_foreground, None, "{name}");
    }
    let t = resolve(&[], true, &|_| None);
    assert_eq!(t.selection_background, Some(t.ui().selection), "default");
    let mine = resolve(
        &parse("theme = Catppuccin Mocha\nselection-background = #123456"),
        true,
        &read,
    );
    assert_eq!(mine.selection_background, Some(hex(0x123456)));
}

/// A plugin theme's own `selection-background` (a theme file, not your config) is replaced
/// by the one wash too.
#[test]
fn a_plugin_themes_selection_background_is_replaced() {
    let plugin = "background = #101010\nforeground = #e0e0e0\nselection-background = #ff00ff\nselection-foreground = #00ff00";
    let t = resolve(&parse("theme = Mine"), true, &|n| {
        (n == "Mine").then(|| plugin.to_string())
    });
    assert_ne!(t.selection_background, Some(hex(0xff00ff)));
    assert_eq!(t.selection_background, Some(t.ui().selection));
    assert_eq!(t.selection_foreground, None);
}

/// Batch 3, chore 3: a selected glyph keeps its colour where it reads (4.5:1) on the wash,
/// else it is drawn in the chrome's text.
#[test]
fn a_selected_glyph_keeps_its_colour_only_where_it_reads() {
    for (name, theme) in every_theme() {
        let ui = theme.ui();
        let bg = theme.selection_background.expect("set by resolve");
        for fg in theme.palette.iter().copied().chain([theme.foreground]) {
            let ink = fuxx_term::term_colors::selected_ink(&theme.term_colors(), fg);
            if contrast(fg, bg) >= TEXT_MIN {
                assert_eq!(ink, fg, "{name}: {fg:?} kept");
            } else {
                assert_eq!(ink, ui.text, "{name}: {fg:?} drawn in the text colour");
            }
        }
        // Any other colour (true colour) by the same rule.
        let odd = mix(bg, theme.foreground, 0.1);
        assert_eq!(
            fuxx_term::term_colors::selected_ink(&theme.term_colors(), odd),
            ui.text,
            "{name}"
        );
    }
}

#[test]
fn a_selection_shows_and_its_text_reads() {
    for (name, theme) in every_theme() {
        let ui = theme.ui();
        // The boxes are drawn on the sidebar colour.
        let shows = contrast(ui.selection, ui.sidebar_background);
        assert!(
            shows >= 1.25,
            "{name}: the selection is only {shows:.2} from its box"
        );
        let reads = contrast(ui.text, ui.selection);
        assert!(
            reads >= TEXT_MIN,
            "{name}: text on the selection is {reads:.2}"
        );
    }
}

#[test]
fn new_surfaces_keep_text_readable_on_every_theme() {
    let mut failures = vec![];
    for (name, theme) in every_theme() {
        let ui = theme.ui();
        let surfaces = [
            ("row_selected", ui.row_selected),
            ("card_selected", ui.card_selected),
            ("card_hover", ui.card_hover),
        ];
        for (token, fg) in [("text", ui.text), ("text_dim", ui.text_dim)] {
            for (surface, bg) in surfaces {
                let ratio = contrast(fg, bg);
                if ratio < TEXT_MIN {
                    failures.push(format!("{name}: {token} on {surface} is {ratio:.2}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

#[test]
fn card_edges_and_guides_are_quiet_but_visible() {
    let (_, mocha) = every_theme()
        .into_iter()
        .find(|(name, _)| *name == "Catppuccin Mocha")
        .expect("Mocha is built in");
    let ui = mocha.ui();
    for (what, ratio) in [
        (
            "card_border on the canvas",
            contrast(ui.card_border, ui.sidebar_background),
        ),
        (
            "card_border on the card",
            contrast(ui.card_border, mocha.background),
        ),
        // M11al Task 10: the tree's guides are drawn on the attached sidebar's fills.
        ("guide on side", contrast(ui.guide, ui.side)),
        ("guide on side_hover", contrast(ui.guide, ui.side_hover)),
        (
            "guide on side_selected",
            contrast(ui.guide, ui.side_selected),
        ),
    ] {
        // Mocha is dark: its card border is the softer one (part 9 of the chores).
        let min = if what.starts_with("card_border") {
            SOFT_LINE_MIN
        } else {
            QUIET_LINE_MIN
        };
        assert!(ratio >= min, "{what} is {ratio:.2}: invisible");
        assert!(ratio < MARK_MIN, "{what} is {ratio:.2}: too loud");
    }
    // The card is the terminal's own background.
    assert_eq!(ui.card, mocha.background);
}

#[test]
fn the_selection_shows_and_the_card_casts_no_shadow() {
    // (The selection was a tint of the accent until the designer's call made it neutral:
    // `selection_is_neutral_and_faint_is_dim`.)
    let themes = every_theme();
    let named = |name: &str| themes.iter().find(|(n, _)| *n == name).unwrap().1;
    let ui = named("Catppuccin Mocha").ui();
    assert_ne!(ui.row_selected, ui.sidebar_background);
    assert_ne!(ui.tab_active, ui.card);
    // None since the dark-panel chore: the window around the panel is the sidebar's colour.
    assert_eq!(ui.card_shadow_alpha, 0.0);
    assert_eq!(named("Catppuccin Latte").ui().card_shadow_alpha, 0.0);
}

#[test]
fn the_card_is_darkest_and_side_between() {
    // The dark-panel chore switched M11al's order: the card (the panel) darkest, the canvas
    // (the window) lightest, the attached sidebar between.
    for (name, theme) in every_theme() {
        let ui = theme.ui();
        let l = |c| relative_luminance_for_test(c);
        assert!(
            l(ui.card) < l(ui.side) && l(ui.side) < l(ui.sidebar_background),
            "{name}: canvas {:?}, side {:?}, card {:?}",
            ui.sidebar_background,
            ui.side,
            ui.card
        );
    }
}

fn relative_luminance_for_test(c: Rgb) -> f32 {
    // contrast against black is monotonic in luminance
    contrast(c, hex(0x000000))
}

#[test]
fn card_border_is_quiet_on_canvas_card_and_side() {
    for (name, theme) in every_theme() {
        let ui = theme.ui();
        // Softer on a dark theme (part 9 of the chores after M11q).
        let min = if theme.is_dark() {
            SOFT_LINE_MIN
        } else {
            QUIET_LINE_MIN
        };
        for (what, on) in [
            ("canvas", ui.sidebar_background),
            ("card", ui.card),
            ("side", ui.side),
        ] {
            let r = contrast(ui.card_border, on);
            assert!(r >= min, "{name}: card_border on {what} is {r:.2}");
        }
    }
}

#[test]
fn text_reads_on_the_new_surfaces() {
    for (name, theme) in every_theme() {
        let ui = theme.ui();
        for (sn, s) in [
            ("raised", ui.raised),
            ("side", ui.side),
            ("side_hover", ui.side_hover),
            ("side_selected", ui.side_selected),
            ("tab_active", ui.tab_active),
        ] {
            for (tn, t) in [
                ("text", ui.text),
                ("text_dim", ui.text_dim),
                ("text_faint", ui.text_faint),
            ] {
                let r = contrast(t, s);
                assert!(r >= TEXT_MIN, "{name}: {tn} on {sn} is {r:.2}");
            }
        }
    }
}

#[test]
fn marks_read_on_the_new_surfaces() {
    for (name, theme) in every_theme() {
        let ui = theme.ui();
        for (sn, s) in [
            ("tab_active", ui.tab_active),
            ("side", ui.side),
            ("card_lift", ui.card_lift),
        ] {
            for (mn, m) in [
                ("ring_working", ui.ring_working),
                ("ring_waiting", ui.ring_waiting),
                ("ring_done", ui.ring_done),
                ("accent", ui.accent),
            ] {
                let r = contrast(m, s);
                assert!(r >= MARK_MIN, "{name}: {mn} on {sn} is {r:.2}");
            }
        }
    }
}

#[test]
fn dim_and_faint_text_keep_todays_values() {
    // Read from master before M11al darkened the canvas (the text hierarchy must not drift);
    // moved on purpose 2026-11-20, when each theme got its own chrome: Mocha a step, Latte
    // three darker (its text must read on the mauve selection).
    // Moved again by the dark-panel chore (2026-11-21): the surfaces switched, the floors held;
    // and by the palette chore (dim half way down, the chrome's full text brighter): Latte's
    // dim and faint now meet at its floor.
    let themes = every_theme();
    let named = |name: &str| themes.iter().find(|(n, _)| *n == name).unwrap().1.ui();
    let mocha = named("Catppuccin Mocha");
    assert_eq!(mocha.text_dim, hex(0x9ea2ae));
    assert_eq!(mocha.text_faint, hex(0x9ea2ae));
    let latte = named("Catppuccin Latte");
    assert_eq!(latte.text_dim, hex(0x575761));
    assert_eq!(latte.text_faint, hex(0x575761));
}

#[test]
fn drop_tab_reads_on_the_card() {
    // M11al: the pane tab bars have no fill (the card shows through), so a tab under a
    // dragged block is the accent washed over the card (20 % or less, in 2 % steps), with
    // the words and the tab's marks at their floors on it.
    for (name, theme) in every_theme() {
        let ui = theme.ui();
        let washes: Vec<Rgb> = (0..=10)
            .map(|n| mix(ui.card, ui.accent, (0.20 - 0.02 * n as f32).max(0.0)))
            .collect();
        assert!(
            washes.contains(&ui.drop_tab),
            "{name}: drop_tab {:?} isn't the accent over the card {:?}",
            ui.drop_tab,
            ui.card
        );
        for (what, c, min) in [
            ("text", ui.text, TEXT_MIN),
            ("text_dim", ui.text_dim, TEXT_MIN),
            ("text_faint", ui.text_faint, TEXT_MIN),
            ("ring_working", ui.ring_working, MARK_MIN),
            ("ring_waiting", ui.ring_waiting, MARK_MIN),
            ("ring_done", ui.ring_done, MARK_MIN),
            ("accent", ui.accent, MARK_MIN),
        ] {
            let r = contrast(c, ui.drop_tab);
            assert!(r >= min, "{name}: {what} on drop_tab is {r:.2}");
        }
    }
}

#[test]
fn a_dragged_block_tints_its_drop_targets_in_every_theme() {
    // M11aa Task 11: the tints show (not stepped all the way back to the surface) and keep
    // their text readable (`drawn_pairs` checks the floors).
    for (name, theme) in every_theme() {
        let ui = theme.ui();
        assert_ne!(ui.drop_tab, ui.card, "{name}: drop_tab");
        assert_ne!(ui.drop_card, ui.card, "{name}: drop_card");
        assert!(contrast(ui.text_dim, ui.drop_tab) >= TEXT_MIN, "{name}");
        assert!(contrast(ui.text, ui.drop_card) >= TEXT_MIN, "{name}");
    }
}

#[test]
fn light_themes_get_light_chrome() {
    let plain = Theme {
        background: hex(0xffffff),
        foreground: hex(0x000000),
        ..Theme::default()
    };
    let (_, latte) = every_theme()
        .into_iter()
        .find(|(name, _)| *name == "Catppuccin Latte")
        .expect("Latte is built in");
    for (name, theme) in [("Catppuccin Latte", latte), ("plain light", plain)] {
        let ui = theme.ui();
        let l = luminance;
        assert!(
            l(ui.sidebar_background) > 0.5,
            "{name}: the sidebar is light"
        );
        // Hover and active darken the row (toward the ink), active more than hover.
        assert!(
            l(ui.row_hover) < l(ui.sidebar_background),
            "{name}: hover darkens"
        );
        assert!(
            l(ui.row_active) < l(ui.row_hover),
            "{name}: active is darker than hover"
        );
        // Overlays are raised: lighter than the sidebar, with a darker edge.
        assert!(
            l(ui.panel) > l(ui.sidebar_background),
            "{name}: the panel is raised"
        );
        assert!(
            l(ui.panel_border) < l(ui.panel),
            "{name}: the panel edge shows"
        );
        // Tints stay light; text stays dark.
        for (tint, c) in [("waiting", ui.waiting_tint), ("done", ui.done_tint)] {
            assert!(l(c) > 0.5, "{name}: the {tint} tint is light");
        }
        for (token, c) in [
            ("text", ui.text),
            ("dim", ui.text_dim),
            ("faint", ui.text_faint),
        ] {
            assert!(l(c) < 0.5, "{name}: {token} is dark ink");
        }
    }
}

#[test]
fn dark_and_light_themes_are_told_apart() {
    let themes = every_theme();
    let named = |name: &str| themes.iter().find(|(n, _)| *n == name).unwrap().1;
    assert!(named("Catppuccin Mocha").is_dark());
    assert!(!named("Catppuccin Latte").is_dark());
    assert!(Theme::default().is_dark());
}

#[test]
fn ui_colors_follow_light_and_dark_themes() {
    let dark = Theme::default();
    let ui = dark.ui();
    assert!(luminance(ui.sidebar_background) < luminance(dark.background));
    // Status colours keep their palette slot's hue; they may be lightened or darkened to read.
    for (ring, slot) in [
        (ui.ring_waiting, 1),
        (ui.ring_done, 2),
        (ui.ring_working, 3),
    ] {
        let d = (hue(ring) - hue(dark.palette[slot])).abs();
        assert!(
            d.min(360.0 - d) < 3.0,
            "ring for palette[{slot}] changed hue"
        );
    }

    let light = Theme {
        background: hex(0xffffff),
        foreground: hex(0x000000),
        ..Theme::default()
    };
    let ui = light.ui();
    assert_ne!(ui.text_dim, light.background);
    let l = luminance(ui.row_active);
    assert!(l > luminance(light.foreground) && l < luminance(light.background));
}

/// Your report (2026-11-22: "on light mode, inner box on chat, the top border is not
/// showing"): the inner box's top edge shows on it in every theme (the lead designer's call:
/// a lit line vanishes on white, so a light theme's is a plain edge).
#[test]
fn the_inner_box_s_top_edge_shows() {
    use crate::theme::tokens::{SOFT_LINE_MIN, contrast};
    for (name, theme) in every_theme() {
        let ui = theme.ui();
        let got = contrast(ui.composer_glow_top, ui.composer_inner);
        assert!(
            got >= SOFT_LINE_MIN - 0.01,
            "{name}: the top edge on the box {got:.2}"
        );
    }
}

/// Your reference (2026-11-21, "the FEELS"): the chat box sits in the dark, a whisper above
/// the page; the box you type in one step more; its edge lit from above (brightest along
/// the top); on a light theme the light still comes from above.
#[test]
fn the_box_steps_up_softly_and_is_lit_from_above() {
    use crate::theme::tokens::{contrast, relative_luminance as l};
    for (name, theme) in every_theme() {
        let ui = theme.ui();
        assert!(
            l(ui.composer_glow_top) > l(ui.composer_glow_bottom),
            "{name}: lit from above"
        );
        if theme.is_dark() {
            assert!(
                l(ui.card) < l(ui.composer_outer)
                    && l(ui.composer_outer) < l(ui.composer_inner)
                    && l(ui.composer_inner) < l(ui.composer_glow_bottom),
                "{name}: page < outer < inner < its edge"
            );
            let lift = contrast(ui.composer_outer, ui.card);
            assert!(
                lift < 1.15,
                "{name}: the outer box a whisper above the page ({lift:.2})"
            );
        }
    }
}

/// The model menu (the lead designer's spec, 2026-11-22): the current row's accent tint keeps
/// its words readable, and the accent (its bar and ✓) shows on it, in every theme.
#[test]
fn the_model_menus_rule_and_check_show() {
    // The lead designer's second pass (2026-11-22): a divider that shows on the menu's
    // fill, and a ✓ that shows on it and on a hovered row.
    use crate::theme::tokens::{MARK_MIN, SOFT_LINE_MIN, contrast};
    for (name, theme) in every_theme() {
        let ui = theme.ui();
        let got = contrast(ui.menu_rule, ui.composer_inner);
        assert!(got >= SOFT_LINE_MIN - 0.01, "{name}: rule {got:.2}");
        for on in [ui.composer_inner, ui.composer_pill_hover] {
            let got = contrast(ui.menu_check, on);
            assert!(got >= MARK_MIN - 0.01, "{name}: check {got:.2}");
        }
    }
}

#[test]
fn the_menus_current_row_stays_readable() {
    use crate::theme::tokens::{MARK_MIN, TEXT_MIN, contrast};
    for (name, theme) in every_theme() {
        let ui = theme.ui();
        for (what, on) in [
            ("current", ui.menu_current),
            ("hover", ui.composer_pill_hover),
        ] {
            for (ink, fg) in [("text", ui.text), ("dim", ui.text_dim)] {
                let got = contrast(fg, on);
                assert!(got >= TEXT_MIN - 0.01, "{name}: {ink} on {what} {got:.2}");
            }
        }
        let got = contrast(ui.accent, ui.menu_current);
        assert!(got >= MARK_MIN - 0.01, "{name}: accent on current {got:.2}");
    }
}

fn hex6(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

/// Pins file tabs' syntax colours (Arch 2a): the highlighter's move into its own crate (taking plain
/// colours instead of a `Theme`) must not change a single span.
#[test]
fn highlighted_spans_are_unchanged() {
    use fuxx_text::highlight::Highlighter;
    let rust = "/// Adds.\nfn add(a: u32, b: u32) -> u32 {\n    let s = \"sum\";\n    a + b // done\n}\nconst N: u8 = 7;\n";
    let md = "# Title\n\nSome *text* and `code`.\n- item\n";
    let dracula = every_theme()
        .into_iter()
        .find(|(name, _)| *name == "Dracula")
        .map(|(_, t)| t)
        .unwrap();
    let mut out = Vec::new();
    for (label, theme) in [("default", Theme::default()), ("Dracula", dracula)] {
        let h = Highlighter::load(&theme.code_colors());
        for (path, text) in [("x.rs", rust), ("x.md", md)] {
            let coloured = h.colour(Path::new(path), text);
            out.push(format!("{label} {path} named {:?}", coloured.named));
            for (n, spans) in coloured.spans.iter().enumerate() {
                let line: Vec<String> = spans
                    .iter()
                    .map(|(r, c)| format!("{}..{} {}", r.start, r.end, hex6(*c)))
                    .collect();
                out.push(format!("  {n}: {}", line.join(", ")));
            }
        }
    }
    insta::with_settings!({ prepend_module_to_snapshot => false }, {
        insta::assert_snapshot!("highlighted_spans", out.join("\n"));
    });
}

/// Pins a diff's dimmed (unchanged) row colours (Arch 2a), for the default theme's 16 colours.
#[test]
fn dimmed_diff_colours_are_unchanged() {
    let t = Theme::default();
    let out: Vec<String> = t
        .palette
        .iter()
        .map(|&c| {
            format!(
                "{} -> {}",
                hex6(c),
                hex6(fuxx_text::diff::rows::dim(c, t.background))
            )
        })
        .collect();
    insta::with_settings!({ prepend_module_to_snapshot => false }, {
        insta::assert_snapshot!("dimmed_diff_colours", out.join("\n"));
    });
}

/// Arch 2b: the terminal engine draws with `TermColors`, the theme's terminal colours; a selected
/// glyph that doesn't read on the selection takes the chrome's text colour.
#[test]
fn term_colors_match_the_theme() {
    let mut themes = every_theme();
    themes.push(("Theme::default", Theme::default()));
    for (name, theme) in themes {
        let c = theme.term_colors();
        assert_eq!(
            (c.foreground, c.background, c.palette),
            (theme.foreground, theme.background, theme.palette),
            "{name}"
        );
        assert_eq!(
            (c.cursor, c.cursor_text),
            (theme.cursor, theme.cursor_text),
            "{name}"
        );
        assert_eq!(
            (c.selection_background, c.selection_foreground),
            (theme.selection_background, theme.selection_foreground),
            "{name}"
        );
        assert_eq!(c.selection_text, theme.ui().text, "{name}");
    }
}

/// A terminal of `cols` x `rows` with `text` printed, for the colour tests below (Arch 2b: they
/// need the app's themes, so they live here, not with the grid).
fn term_with_text(
    cols: usize,
    rows: usize,
    text: &str,
) -> alacritty_terminal::term::Term<alacritty_terminal::event::VoidListener> {
    use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
    let mut term = alacritty_terminal::term::Term::new(
        alacritty_terminal::term::Config::default(),
        &fuxx_term::term_dims::TermDims { cols, rows },
        alacritty_terminal::event::VoidListener,
    );
    let mut processor: Processor<StdSyncHandler> = Processor::new();
    processor.advance(&mut term, text.as_bytes());
    term
}

/// A simple selection from `from` to `to` (line, column), as a drag makes it.
fn select(
    term: &mut alacritty_terminal::term::Term<alacritty_terminal::event::VoidListener>,
    from: (i32, usize),
    to: (i32, usize),
) {
    use alacritty_terminal::index::{Column, Line, Point, Side};
    use alacritty_terminal::selection::{Selection, SelectionType};
    let mut sel = Selection::new(
        SelectionType::Simple,
        Point::new(Line(from.0), Column(from.1)),
        Side::Left,
    );
    sel.update(Point::new(Line(to.0), Column(to.1)), Side::Right);
    term.selection = Some(sel);
}

/// Batch 3, chore 3: a settled theme's selection is the chrome's wash; selected text keeps
/// its colour where it reads on it, else it takes the chrome's text colour.
#[test]
fn selected_glyphs_keep_their_colour_only_where_it_reads() {
    let theme = crate::theme::resolve(&[], true, &|_| None);
    let ui = theme.ui();
    // White text (reads) then a dim palette colour (palette 8, #666666: it doesn't).
    let mut term = term_with_text(10, 3, "a\x1b[90mb");
    select(&mut term, (0, 0), (0, 1));
    let snap = fuxx_term::grid::snapshot(&term, &theme.term_colors());
    let (a, b) = (&snap.lines[0][0], &snap.lines[0][1]);
    assert_eq!((a.bg, b.bg), (ui.selection, ui.selection));
    assert_eq!(a.fg, theme.foreground, "white reads on the wash: kept");
    assert_eq!(b.fg, ui.text, "grey doesn't: the chrome's text");
}

/// Arch 2b pin: every cell's colours (foreground/background, as hex) of a small screen — plain
/// text, the 16 ANSI colours, bold, inverse, dim, a coloured background and a selection over
/// several of them — under the bare default theme, the default theme as fuxx resolves it and
/// one built-in light theme. The engine stops taking `Theme`; this must not move.
#[test]
fn terminal_cell_colours_are_unchanged() {
    let hex = |c: alacritty_terminal::vte::ansi::Rgb| format!("{:02x}{:02x}{:02x}", c.r, c.g, c.b);
    let mut screen = String::from("plain ");
    for code in 30..=37 {
        screen += &format!("\x1b[{code}mX");
    }
    screen += "\x1b[0m\r\n";
    for code in 90..=97 {
        screen += &format!("\x1b[{code}mX");
    }
    screen += "\x1b[0m\r\n\x1b[1mB\x1b[0m\x1b[7mI\x1b[0m\x1b[2mD\x1b[0m\x1b[41mr\x1b[0m\r\nend";
    let mut themes = vec![(
        "Theme::default",
        crate::theme::Theme::default().term_colors(),
    )];
    themes.extend(
        crate::theme::every_theme()
            .into_iter()
            .filter(|(name, _)| matches!(*name, "default" | "Catppuccin Latte"))
            .map(|(name, theme)| (name, theme.term_colors())),
    );
    let mut out = Vec::new();
    for (name, theme) in &themes {
        let mut t = term_with_text(16, 4, &screen);
        select(&mut t, (1, 0), (2, 4));
        out.push(format!("# {name}"));
        for line in &fuxx_term::grid::snapshot(&t, theme).lines {
            let cells: Vec<String> = line
                .iter()
                .map(|c| format!("{}:{}/{}", c.ch, hex(c.fg), hex(c.bg)))
                .collect();
            out.push(cells.join(" "));
        }
    }
    insta::with_settings!({ prepend_module_to_snapshot => false }, {
        insta::assert_snapshot!("terminal_cell_colours", out.join("\n"));
    });
}

/// The status bar's popovers (M11bo): the colours are the ones checked for colour blindness, and all of them show on the panel.
#[test]
fn workspace_colours_show_on_every_theme() {
    let hex = |c: Rgb| format!("{:02x}{:02x}{:02x}", c.r, c.g, c.b);
    for (name, theme) in every_theme() {
        let ui = theme.ui();
        let s = ui.spaces;
        let want = match theme.is_dark() {
            true => ["5b8def", "c9871f", "1fa08f", "a371f7"],
            false => ["1a56c9", "b8720a", "008c78", "8839ef"],
        };
        let [a, b, c] = s.three;
        assert_eq!([a, b, c, s.fuxx].map(hex), want, "{name}");
        for colour in [a, b, c, s.fuxx, s.grey] {
            let on = contrast(colour, ui.panel);
            assert!(on >= 3.0, "{name}: {} is {on}:1", hex(colour));
        }
        for (x, y) in [
            (s.other, s.empty),
            (s.other, ui.panel),
            (s.empty, ui.panel),
            (s.grey, s.other),
        ] {
            let apart = contrast(x, y);
            assert!(apart >= 1.2, "{name}: {} and {}: {apart}", hex(x), hex(y));
        }
    }
}

/// Every theme's full chrome colours, pinned (Arch 3a): `ui()` is mixed in one long pass, and
/// any change to how it's organised must leave every colour where it was.
#[test]
fn every_theme_chrome_colours() {
    let out: Vec<String> = every_theme()
        .iter()
        .map(|(name, theme)| format!("{name}: {:#?}", theme.ui_uncached()))
        .collect();
    insta::with_settings!({ prepend_module_to_snapshot => false }, {
        insta::assert_snapshot!("every_theme_chrome_colours", out.join("\n"));
    });
}
