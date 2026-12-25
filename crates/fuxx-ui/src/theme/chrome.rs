//! How a theme's chrome colours are mixed (`Theme::ui`, cached per thread). Must not: read
//! settings or files.

#[allow(unused_imports)]
use super::*;

impl Theme {
    /// Whether the background is dark (the chrome, and the browser windows, go dark with it).
    pub fn is_dark(&self) -> bool {
        luminance(self.background) < 0.5
    }

    /// The window's canvas: the theme's own `chrome-canvas`, else derived: a dark one sinks well
    /// below the background; a light one dips toward the theme's own ink (black would turn it
    /// grey).
    pub(super) fn window_canvas(&self) -> Rgb {
        let (bg, fg) = (self.background, self.foreground);
        // A quiet step (the palette chore, after the reference app's 1.1:1): dark 22 % toward
        // black (17 % until you agreed with the designer's flag: its edge got lost on a dim
        // display), light 5 % toward the ink (M11al sank it 42 % / 8 %).
        self.chrome.canvas.unwrap_or(if self.is_dark() {
            mix(bg, hex(0x000000), 0.22)
        } else {
            mix(bg, fg, 0.05)
        })
    }

    /// The dark-panel chore (B, 2026-11-21): the floating panel (the terminal) is the darker
    /// surface and the window the lighter: the window's canvas becomes the background and the
    /// theme's background the canvas. `resolve` applies it once (twice would switch back).
    pub fn with_dark_panel(mut self) -> Theme {
        let window = self.background;
        self.background = self.window_canvas();
        self.chrome.canvas = Some(window);
        self
    }

    /// The chrome colours. Surfaces are mixed from the theme; everything drawn on them is then
    /// pushed (hue kept) to the contrast floors in `tokens`, so light themes read as well as
    /// dark ones (the mixing itself: `mixing`).
    pub fn ui(&self) -> UiColors {
        // The contrast math is about 8 % of a frame and `ui()` runs many times per render, so the
        // last theme's result is kept. The key is the whole `Theme` value, not a name, so a switch,
        // a light/dark change, a reload or a live edit of one colour all recompute.
        UI_CACHE.with(|cache| {
            if let Some((theme, ui)) = cache.get()
                && theme == *self
            {
                return ui;
            }
            let ui = self.ui_uncached();
            cache.set(Some((*self, ui)));
            ui
        })
    }
}
