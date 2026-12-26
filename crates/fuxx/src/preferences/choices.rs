//! Preferences window choices: what the lists show and which settings lines get written.
//!
//! Pure functions, no GPUI types, so they are unit-tested. The window feeds its state in.

use alacritty_terminal::vte::ansi::Rgb;

use crate::browser_settings::OpenLinksIn;
use crate::fonts;
use fuxx_base::config::Entry;
use fuxx_ui::components::cursor_prefs::{CursorFun, CursorShapeSetting};
use fuxx_ui::theme::{self, BUILTIN_THEMES, Theme};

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
        FontStep::ActualSize => fonts::DEFAULT_SIZE,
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

/// `persistent-sessions` values to write: `on`, or nothing (off is the default, so no line).
pub fn persistence_values(on: bool) -> Vec<String> {
    if on { vec!["on".to_string()] } else { vec![] }
}

/// `animations` values to write: nothing when on (the default, so no line), `off` otherwise.
pub fn animations_values(on: bool) -> Vec<String> {
    if on { vec![] } else { vec!["off".to_string()] }
}

/// `browser-address-bar` values to write: nothing when on (the default, so no line), `off`
/// otherwise.
pub fn browser_address_bar_values(on: bool) -> Vec<String> {
    if on { vec![] } else { vec!["off".to_string()] }
}

/// `status-bar` values to write: nothing when on (the default, so no line), `off` otherwise.
pub fn status_bar_values(on: bool) -> Vec<String> {
    if on { vec![] } else { vec!["off".to_string()] }
}

/// `agent-sweep` values to write: nothing when on (the default, so no line), `off` otherwise.
pub fn agent_sweep_values(on: bool) -> Vec<String> {
    if on { vec![] } else { vec!["off".to_string()] }
}

/// `festive` values to write: nothing when on (the default, so no line), `off` otherwise.
pub fn festive_values(on: bool) -> Vec<String> {
    if on { vec![] } else { vec!["off".to_string()] }
}

/// `agent-suggestions` values to write: nothing when on (the default, so no line), `off`
/// otherwise.
pub fn agent_suggestions_values(on: bool) -> Vec<String> {
    if on { vec![] } else { vec!["off".to_string()] }
}

/// `agent-protocol` values to write (M11av): the choice, always as a line — a default left as no line would lose
/// to an old v0.13.17 `agent-protocol.<agent> = acp` line. Writes `native` (M11ax).
pub fn agent_protocol_values(protocol: fuxx_agent::providers::Protocol) -> Vec<String> {
    vec![protocol.value().to_string()]
}

/// `browser-keep-data` values to write: `on`, or nothing (off is the default, so no line).
pub fn browser_keep_data_values(on: bool) -> Vec<String> {
    if on { vec!["on".to_string()] } else { vec![] }
}

/// `check-updates` values to write: nothing when on (the default, so no line), `off` otherwise.
pub fn check_updates_values(on: bool) -> Vec<String> {
    if on { vec![] } else { vec!["off".to_string()] }
}

/// `agent-updates` values to write (M11bk): nothing when on (the default, so no line), `off` otherwise.
pub fn agent_updates_values(on: bool) -> Vec<String> {
    if on { vec![] } else { vec!["off".to_string()] }
}

/// `usage-ping` values to write (M11bg): nothing for on (the default, so no line), `off` for off.
pub fn usage_ping_values(on: bool) -> Vec<String> {
    if on { vec![] } else { vec!["off".to_string()] }
}

/// `cursor-style` values to write: nothing for bar (the default, so no line), else its name.
pub fn cursor_style_values(style: CursorShapeSetting) -> Vec<String> {
    if style == CursorShapeSetting::default() {
        vec![]
    } else {
        vec![style.value().to_string()]
    }
}

/// `cursor-glide` values to write: nothing when on (the default, so no line), `off` otherwise.
pub fn cursor_glide_values(on: bool) -> Vec<String> {
    if on { vec![] } else { vec!["off".to_string()] }
}

/// `shell-cards` values to write (M11ab): nothing when on (the default, so no line), `off`
/// otherwise.
pub fn shell_cards_values(on: bool) -> Vec<String> {
    if on { vec![] } else { vec!["off".to_string()] }
}

/// `command-blocks` values to write: nothing when on (the default, so no line), `off`
/// otherwise.
pub fn command_blocks_values(on: bool) -> Vec<String> {
    if on { vec![] } else { vec!["off".to_string()] }
}

/// `confirm-close` values to write: nothing when on (the default, so no line), `off` otherwise
/// ("Don't Ask Again", the 2026-11-24 chores).
pub fn confirm_close_values(on: bool) -> Vec<String> {
    if on { vec![] } else { vec!["off".to_string()] }
}

/// `cursor-glow` values to write: nothing when on (the default, so no line), `off` otherwise.
pub fn cursor_glow_values(on: bool) -> Vec<String> {
    if on { vec![] } else { vec!["off".to_string()] }
}

/// `cursor-color` values to write: nothing when following the status (the default, so no
/// line), `theme` otherwise.
pub fn cursor_color_values(follows_status: bool) -> Vec<String> {
    if follows_status {
        vec![]
    } else {
        vec!["theme".to_string()]
    }
}

/// `cursor-fun` values to write: nothing for off (the default, so no line), else its name.
pub fn cursor_fun_values(fun: CursorFun) -> Vec<String> {
    if fun == CursorFun::default() {
        vec![]
    } else {
        vec![fun.value().to_string()]
    }
}

/// `open-links-in` values to write: nothing for a split (the default, so no line), else its
/// name.
pub fn open_links_values(choice: OpenLinksIn) -> Vec<String> {
    if choice == OpenLinksIn::default() {
        vec![]
    } else {
        vec![choice.value().to_string()]
    }
}

/// `temp-files-keep` values to write: nothing for 7 days (the default), else its value.
pub fn temp_files_keep_values(choice: crate::temp_files::Keep) -> Vec<String> {
    if choice == crate::temp_files::Keep::default() {
        vec![]
    } else {
        vec![choice.value().to_string()]
    }
}

/// `agent-sessions-keep` values to write: nothing for Off (the default), else its value.
pub fn agent_sessions_keep_values(choice: crate::agent_sessions::Keep) -> Vec<String> {
    if choice == crate::agent_sessions::Keep::default() {
        vec![]
    } else {
        vec![choice.value().to_string()]
    }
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
