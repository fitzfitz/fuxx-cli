//! How a browser window's top bar looks: the theme's light or dark and accent, and whether the address field shows.

use alacritty_terminal::vte::ansi::Rgb;
use fuxx_ui::theme::Theme;

/// How a browser window's top bar looks: `dark` (the fuxx theme is), the loading line's colour,
/// and whether the address field shows (`browser-address-bar`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarLook {
    pub dark: bool,
    pub accent: Rgb,
    pub address_bar: bool,
}

/// The browsers' top bar for the fuxx theme and the `browser-address-bar` setting: dark with a
/// dark theme, its loading line in the theme's accent.
pub fn bar_look(theme: &Theme, address_bar: bool) -> BarLook {
    BarLook {
        dark: theme.is_dark(),
        accent: theme.ui().accent,
        address_bar,
    }
}

#[cfg(test)]
#[path = "look_tests.rs"]
mod tests;
