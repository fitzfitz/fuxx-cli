//! The theme every view draws with: one global, set by one writer (`set_theme`) and read as
//! `cx.theme()` (Arch 3a). Must not: read settings or files (the app resolves the theme).

use gpui::{App, Global};

use super::Theme;

/// The theme in use. `Theme` is `Copy`: a read is a borrow, a set a small copy.
#[derive(Clone, Copy, Debug, Default)]
pub struct GlobalTheme(pub Theme);

impl Global for GlobalTheme {}

/// Reading the theme: `cx.theme()` anywhere an `App` is at hand.
pub trait ActiveTheme {
    /// The theme in use (the default theme until one is set).
    fn theme(&self) -> &Theme;
}

impl ActiveTheme for App {
    fn theme(&self) -> &Theme {
        self.try_global::<GlobalTheme>().map_or(&DEFAULT, |g| &g.0)
    }
}

static DEFAULT: std::sync::LazyLock<Theme> = std::sync::LazyLock::new(Theme::default);

/// Sets the theme in use: the one writer. A change redraws every window (so a view that only
/// reads `cx.theme()` needs no subscription) and reaches `GlobalTheme`'s observers (views that
/// cache colours); the same theme again does nothing.
pub fn set_theme(cx: &mut App, theme: Theme) {
    if cx.try_global::<GlobalTheme>().is_some_and(|g| g.0 == theme) {
        return;
    }
    cx.set_global(GlobalTheme(theme));
    cx.refresh_windows();
}

#[cfg(test)]
#[path = "active_tests.rs"]
mod tests;
