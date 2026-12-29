//! The landscape's colours, worked out from the theme so every one gets a landscape. Must not: draw.

pub use alacritty_terminal::vte::ansi::Rgb;
use fuxx_text::color::{ensure_contrast, mix};
use fuxx_ui::theme::Theme;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneColors {
    /// The page's own: what a cell with nothing in it is.
    pub page: Rgb,
    /// The sky around the sun or the moon.
    pub glow: Rgb,
    pub sun: Rgb,
    pub rim: Rgb,
    pub moon: Rgb,
    pub stars: Rgb,
    pub lake: Rgb,
    /// Far to near, each lit and shaded.
    pub hills: [(Rgb, Rgb); 3],
    pub dark: bool,
}

/// The sun stands out from the page at least this much, whatever a theme's accent is.
const SUN_MIN: f32 = 2.0;
const BLACK: Rgb = Rgb { r: 0, g: 0, b: 0 };
const WHITE: Rgb = Rgb {
    r: 255,
    g: 255,
    b: 255,
};

impl SceneColors {
    pub fn of(theme: &Theme) -> Self {
        let ui = theme.ui();
        let (page, text, dark) = (ui.card, ui.text, theme.is_dark());
        let sun = ensure_contrast(ui.accent, page, SUN_MIN);
        let warm = |t| mix(page, sun, t);
        // Far to near: in a dark theme from the light of the sky into the dark, in a light one into the ink.
        let (glow, lake, rim, moon, stars, hills) = if dark {
            (
                warm(0.16),
                warm(0.10),
                mix(sun, page, 0.30),
                mix(sun, WHITE, 0.45),
                mix(page, ui.text_dim, 0.60),
                [warm(0.28), warm(0.13), mix(page, BLACK, 0.12)],
            )
        } else {
            (
                warm(0.22),
                warm(0.14),
                mix(sun, page, 0.35),
                mix(sun, text, 0.15),
                warm(0.60),
                [warm(0.32), warm(0.55), mix(warm(0.80), text, 0.30)],
            )
        };
        let shaded = |lit| {
            if dark {
                mix(lit, BLACK, 0.12)
            } else {
                mix(lit, text, 0.10)
            }
        };
        Self {
            page,
            glow,
            sun,
            rim,
            moon,
            stars,
            lake,
            hills: hills.map(|lit| (lit, shaded(lit))),
            dark,
        }
    }
}

#[cfg(test)]
#[path = "colors_tests.rs"]
mod tests;
