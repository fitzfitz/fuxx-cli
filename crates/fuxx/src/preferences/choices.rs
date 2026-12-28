//! The theme, font, size and ligature rows' choices: what the lists show and which lines get written.
//!
//! Pure functions, no GPUI types, so they are unit-tested. The window feeds its state in.

use alacritty_terminal::vte::ansi::Rgb;

use fuxx_base::config::Entry;
use fuxx_ui::theme::{self, BUILTIN_THEMES, Theme};
use fuxx_ui::typeface;

pub use fuxx_base::config::DEFAULT_CHOICE;

/// Sort case-insensitively (stable), drop case-variants (first spelling wins) and any `Default`,
/// then put `DEFAULT_CHOICE` first.
fn finish(mut names: Vec<String>) -> Vec<String> {
    names.retain(|n| !n.eq_ignore_ascii_case(DEFAULT_CHOICE));
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup_by_key(|n| n.to_lowercase());
    names.insert(0, DEFAULT_CHOICE.to_string());
    names
}

/// `Default`, then user, plugin and built-in theme names, sorted case-insensitively.
/// Case-variants collapse to one row and the user's spelling wins (user themes are listed first,
/// then plugin themes, which `plugin_themes::list` already told apart from the others).
pub fn theme_choices(user_themes: &[String], plugin_themes: &[String]) -> Vec<String> {
    finish(
        user_themes
            .iter()
            .chain(plugin_themes)
            .cloned()
            .chain(BUILTIN_THEMES.iter().map(|s| s.to_string()))
            .collect(),
    )
}

/// `Default`, then installed monospace families (system-private `.` names skipped) and `current`.
/// `current` matches an installed family regardless of case; the installed spelling wins.
pub fn font_choices(
    installed: &[String],
    is_mono: &dyn Fn(&str) -> bool,
    current: Option<&str>,
) -> Vec<String> {
    let mut names: Vec<String> = installed
        .iter()
        .filter(|n| !n.starts_with('.') && is_mono(n))
        .cloned()
        .collect();
    names.extend(current.map(str::to_string));
    finish(names)
}

/// A font is monospace when a narrow glyph ("i") and a wide one ("m") advance equally.
pub fn is_monospace(i_advance: f32, m_advance: f32) -> bool {
    (i_advance - m_advance).abs() < 0.01 && m_advance > 0.0
}

/// Change the font size by `delta` points from the rounded size, within 4 to 200.
pub fn step_size(size: f32, delta: i32) -> f32 {
    (size.round() + delta as f32).clamp(4.0, 200.0)
}

/// The View menu's font size items.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontStep {
    /// One point bigger (`step_size`).
    Bigger,
    /// One point smaller.
    Smaller,
    /// Back to the default size.
    ActualSize,
}

/// The font size after `step` from `size`.
pub fn font_size_for(size: f32, step: FontStep) -> f32 {
    match step {
        FontStep::Bigger => step_size(size, 1),
        FontStep::Smaller => step_size(size, -1),
        FontStep::ActualSize => typeface::DEFAULT_SIZE,
    }
}

/// Ligatures are on unless the last `calt` entry is 0.
pub fn ligatures_on(features: &[(String, u32)]) -> bool {
    features
        .iter()
        .rev()
        .find(|(tag, _)| tag == "calt")
        .is_none_or(|(_, v)| *v != 0)
}

/// `font-feature` values to write: every non-`calt` feature, then `-calt` when ligatures are off.
pub fn feature_lines(features: &[(String, u32)], ligatures: bool) -> Vec<String> {
    let mut lines: Vec<String> = features
        .iter()
        .filter(|(tag, _)| tag != "calt")
        .map(|(tag, v)| format!("{tag}={v}"))
        .collect();
    if !ligatures {
        lines.push("-calt".to_string());
    }
    lines
}

/// The theme a list choice stands for, on its own (without the user's other colour lines):
/// the defaults for `Default`, otherwise the named theme read with `read_theme`.
pub fn choice_theme(name: &str, read_theme: &dyn Fn(&str) -> Option<String>) -> Theme {
    if name == DEFAULT_CHOICE {
        // The defaults as the app settles them (the dark-panel chore).
        return theme::resolve(&[], true, read_theme);
    }
    let entry = Entry {
        key: "theme".into(),
        value: name.into(),
    };
    // A plain name reads the same in dark and light mode.
    theme::resolve(&[entry], true, read_theme)
}

/// A theme row's swatch: the background, the foreground, then palette 1 to 6 (red, green,
/// yellow, blue, magenta, cyan).
pub fn swatch(theme: &Theme) -> [Rgb; 8] {
    let p = &theme.palette;
    [
        theme.background,
        theme.foreground,
        p[1],
        p[2],
        p[3],
        p[4],
        p[5],
        p[6],
    ]
}

#[cfg(test)]
#[path = "choices_tests.rs"]
mod tests;
