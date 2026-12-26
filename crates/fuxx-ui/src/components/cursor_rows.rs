//! The cursor settings on the settings page (`cursor_prefs` reads them).

use super::cursor_prefs::{CursorFun, CursorPrefs, CursorShapeSetting};
use crate::settings::row::{Options, SettingRow};

pub const STYLE: SettingRow = SettingRow::choice(
    "cursor-style",
    "Style",
    "Programs that set their own cursor (vim, for example) still choose their shape.",
    &Options {
        all: &CursorShapeSetting::ALL,
        label: CursorShapeSetting::label,
        value: CursorShapeSetting::value,
        now: |cx| CursorPrefs::get(cx).shape,
        always_written: false,
    },
)
.named("Cursor style")
.found_by(&["bar", "block", "underline"]);

pub const GLIDE: SettingRow = SettingRow::switch(
    "cursor-glide",
    "Glide",
    "Slides to where you type instead of jumping.",
    |cx| CursorPrefs::get(cx).glide,
)
.named("Cursor glide");

pub const GLOW: SettingRow = SettingRow::switch(
    "cursor-glow",
    "Breathing glow",
    "A soft pulse while the terminal waits.",
    |cx| CursorPrefs::get(cx).glow,
)
.named("Cursor breathing glow")
.found_by(&["blink"]);

/// On is `cursor-color = status` (the default), off `theme`.
pub const COLOR: SettingRow = SettingRow::switch(
    "cursor-color",
    "Colour follows the agent",
    "Tinted by what the agent is doing.",
    |cx| CursorPrefs::get(cx).follows_status,
)
.writing(|on| {
    if on {
        vec![]
    } else {
        vec!["theme".to_string()]
    }
})
.named("Cursor colour follows the agent")
.found_by(&["color"]);

pub const FUN: SettingRow = SettingRow::choice(
    "cursor-fun",
    "Fun",
    "A little extra as you type.",
    &Options {
        all: &CursorFun::ALL,
        label: CursorFun::label,
        value: CursorFun::value,
        now: |cx| CursorPrefs::get(cx).fun,
        always_written: false,
    },
)
.named("Cursor fun")
.found_by(&["trail", "sparks"]);
