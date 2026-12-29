use fuxx_term::term_colors::hex;
use fuxx_text::color::contrast;
use fuxx_ui::theme::every_theme;

use super::super::draw::THIN;
use super::*;

/// The built-in themes, and two made up whose accent is their background.
fn themes() -> Vec<(&'static str, Theme)> {
    let mut all = every_theme();
    for name in ["Catppuccin Mocha", "Catppuccin Latte"] {
        let (_, mut theme) = *all.iter().find(|(n, _)| *n == name).expect("a theme");
        theme.chrome.accent = Some(theme.background);
        all.push(("its accent is its background", theme));
    }
    all
}

/// How light `c` is.
fn light(c: Rgb) -> f32 {
    contrast(c, hex(0x000000))
}

#[test]
fn the_ranges_can_be_told_apart() {
    for (name, theme) in themes() {
        let c = SceneColors::of(&theme);
        let [far, mid, near] = c.hills.map(|(lit, _)| lit);
        for (a, b) in [(c.page, far), (far, mid), (mid, near)] {
            assert!(contrast(a, b) > 1.04, "{name}: {a:?} {b:?}");
        }
        for other in [c.page, far, mid] {
            assert!(
                light(near) < light(other),
                "{name}: the near one is the darkest"
            );
        }
        for (lit, shaded) in c.hills {
            assert_ne!(lit, shaded, "{name}");
        }
    }
}

#[test]
fn the_sun_shows_on_the_sky() {
    for (name, theme) in themes() {
        let c = SceneColors::of(&theme);
        for light in [c.sun, c.moon] {
            for sky in [c.page, c.glow] {
                assert!(contrast(light, sky) > 1.5, "{name}: {light:?} on {sky:?}");
            }
        }
    }
}

#[test]
fn words_stay_readable_over_it() {
    for (name, theme) in themes() {
        let c = SceneColors::of(&theme);
        let words = theme.ui().text_dim;
        let least = contrast(words, c.page).min(4.5);
        let hills = c.hills.iter().flat_map(|&(lit, shaded)| [lit, shaded]);
        for color in [c.glow, c.sun, c.rim, c.moon, c.stars, c.lake]
            .into_iter()
            .chain(hills)
        {
            let behind = mix(c.page, color, THIN);
            let got = contrast(words, behind);
            assert!(got >= least, "{name}: {got} on {behind:?}, not {least}");
        }
    }
}
