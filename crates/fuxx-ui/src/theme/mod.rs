//! The theme (moved from the app in Arch 3a): terminal and chrome colours from fuxx's settings,
//! the `Theme` struct, colour parsing, theme file resolution, the tokens and tab colours.
//!
//! Pure: no filesystem access here. `resolve` takes a `read_theme` closure and `user_theme_dir`
//! only builds a path. The rules come from Ghostty 1.3.1: theme files are plain config files (their
//! `theme` and `config-file` keys are ignored), the user's own values override the theme's, an
//! empty value resets a key, and `palette = N=COLOR` takes a decimal or `0x`/`0o`/`0b` index.

use alacritty_terminal::vte::ansi::Rgb;
use fuxx_base::config::{Entry, parse};
pub use fuxx_term::term_colors::parse_color;
use fuxx_term::term_colors::{
    DEFAULT_BACKGROUND, DEFAULT_FOREGROUND, DEFAULT_PALETTE, TermColors, hex,
};
pub use fuxx_text::color::mix;
use fuxx_text::highlight::CodeColors;
use std::cell::Cell;
use std::path::{Path, PathBuf};
use tab_color::TabColor;
use tokens::{MARK_MIN, QUIET_LINE_MIN, SOFT_LINE_MIN, TEXT_MIN, contrast, ensure_contrast};

mod active;
mod chrome;
mod colors;
#[cfg(any(test, feature = "ui-shots"))]
mod drawn;
mod hsla;
mod mixing;
mod resolve;
pub mod tab_color;
pub mod tokens;

pub use active::{ActiveTheme, GlobalTheme, set_theme};
pub use colors::*;
#[cfg(any(test, feature = "ui-shots"))]
pub use drawn::*;
pub use hsla::hsla;
pub use resolve::*;

#[cfg(test)]
#[path = "theme_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "theme_code_tests.rs"]
mod code_tests;
