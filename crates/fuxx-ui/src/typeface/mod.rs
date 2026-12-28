//! The font fuxx draws code and terminals in (Arch 4b: every feature's, so the kit's): the settings that choose it, and
//! the one in use (`Typeface`, a global the app sets as it reads the settings file). `from_entries` and `parse_feature`
//! are pure; `gpui_font` skips families that aren't installed; `bundled` makes the bundled fonts visible to CoreText:
//! JetBrains Mono becomes the default family (ligatures work with nothing installed) and the icon font is the fallback
//! for private-use glyphs (Nerd Font icons). Must not: read the settings file.
//!
//! The icon font is licensed under `assets/fonts/LICENSE-NerdFonts.txt`; the icon sets inside it
//! carry their own licences, listed in `assets/fonts/NOTICE-NerdFonts-IconSets.md`. JetBrains Mono
//! (v2.304) is under the SIL OFL, in `assets/fonts/LICENSE-JetBrainsMono-OFL.txt`.

mod bundled;

use std::sync::Arc;

use fuxx_base::config::Entry;
use gpui::{App, Font, FontFallbacks, FontFeatures, Global, SharedString};

pub use bundled::register_bundled_fonts;

pub const DEFAULT_SIZE: f32 = 13.0;
pub const SYMBOLS_FAMILY: &str = "Symbols Nerd Font Mono";

/// The font in use.
#[derive(Clone, Debug, PartialEq)]
pub struct Typeface {
    pub font: Font,
    /// In points, used as pixels as-is (as Ghostty does).
    pub size: f32,
    /// What the settings file asked for.
    pub settings: FontSettings,
}

impl Global for Typeface {}

impl Typeface {
    pub fn get(cx: &App) -> &Self {
        cx.global::<Self>()
    }

    /// The font the settings file's `entries` ask for, the bundled ones known to CoreText first.
    pub fn read(cx: &App, entries: &[Entry]) -> Self {
        // Register first, so the bundled fonts are known to CoreText before any text is shaped. The
        // list from before registering lets it skip JetBrains Mono when the user has their own. It
        // logs its own failure; the font still names the symbols font as last fallback either way.
        register_bundled_fonts(&cx.text_system().all_font_names());
        let settings = from_entries(entries);
        // Listed again: the bundled JetBrains Mono only shows up after registering.
        let font = gpui_font(&settings, &cx.text_system().all_font_names());
        Self {
            font,
            size: settings.size,
            settings,
        }
    }
}

/// The font choices from the config: families in priority order, size in points, OpenType features.
#[derive(Clone, Debug, PartialEq)]
pub struct FontSettings {
    pub families: Vec<String>,
    pub size: f32,
    pub features: Vec<(String, u32)>,
}

/// Sizes outside this range (in points) are ignored: tiny ones give a zero-height line and huge
/// ones exhaust memory when rasterising.
const MIN_SIZE: f32 = 4.0;
const MAX_SIZE: f32 = 200.0;

/// Fold `font-family`, `font-size` and `font-feature` entries, in order. Families and features
/// accumulate and an empty value clears them; the last valid size wins and an empty one resets it.
pub fn from_entries(entries: &[Entry]) -> FontSettings {
    let mut s = FontSettings {
        families: vec![],
        size: DEFAULT_SIZE,
        features: vec![],
    };
    for e in entries {
        match e.key.as_str() {
            "font-family" if e.value.is_empty() => s.families.clear(),
            "font-family" => s.families.push(e.value.clone()),
            "font-size" if e.value.is_empty() => s.size = DEFAULT_SIZE,
            "font-size" => match e.value.parse::<f32>() {
                Ok(v) if (MIN_SIZE..=MAX_SIZE).contains(&v) => s.size = v,
                _ => eprintln!(
                    "[fuxx] config: ignoring bad font-size {:?} (use {MIN_SIZE}-{MAX_SIZE})",
                    e.value
                ),
            },
            "font-feature" if e.value.is_empty() => s.features.clear(),
            "font-feature" => {
                for item in e.value.split(',') {
                    match parse_feature(item) {
                        Some(f) => s.features.push(f),
                        None => {
                            eprintln!("[fuxx] config: ignoring bad font-feature {:?}", item.trim())
                        }
                    }
                }
            }
            _ => {}
        }
    }
    s
}

/// Parse one OpenType feature: `tag`, `+tag`, `-tag`, `tag on|off`, `tag=N`; the tag may be
/// quoted and must be exactly 4 ASCII alphanumerics.
pub fn parse_feature(s: &str) -> Option<(String, u32)> {
    let s = s.trim();
    let (sign, rest) = match s.as_bytes().first()? {
        b'+' => (Some(1), &s[1..]),
        b'-' => (Some(0), &s[1..]),
        _ => (None, s),
    };
    let (tag, value) = if let Some((tag, v)) = rest.split_once('=') {
        (tag, Some(v.trim().parse::<u32>().ok()?))
    } else if let Some((tag, word)) = rest.split_once(char::is_whitespace) {
        let v = match word.trim() {
            "on" => 1,
            "off" => 0,
            _ => return None,
        };
        (tag, Some(v))
    } else {
        (rest, None)
    };
    // A sign prefix and an explicit value together are ambiguous: reject.
    let value = match (sign, value) {
        (Some(_), Some(_)) => return None,
        (Some(v), None) | (None, Some(v)) => v,
        (None, None) => 1,
    };
    let tag = tag.trim().trim_matches('"');
    (tag.len() == 4 && tag.bytes().all(|b| b.is_ascii_alphanumeric()))
        .then(|| (tag.to_string(), value))
}

/// Build the GPUI font: the first configured family that is installed (else JetBrains Mono, else
/// Menlo), the other installed ones as fallbacks, then the bundled symbols font.
pub fn gpui_font(s: &FontSettings, installed: &[String]) -> Font {
    for f in s.families.iter().filter(|f| !installed.contains(f)) {
        eprintln!("[fuxx] config: font-family {f:?} is not installed, skipping");
    }
    let mut kept = s.families.iter().filter(|f| installed.contains(f)).cloned();
    let primary = kept.next().unwrap_or_else(|| {
        let jb = "JetBrains Mono";
        if installed.iter().any(|f| f == jb) {
            jb
        } else {
            "Menlo"
        }
        .to_string()
    });
    let mut fallbacks: Vec<String> = kept.collect();
    fallbacks.push(SYMBOLS_FAMILY.to_string());
    Font {
        family: SharedString::from(primary),
        features: FontFeatures(Arc::new(s.features.clone())),
        fallbacks: Some(FontFallbacks::from_fonts(fallbacks)),
        ..gpui::font("Menlo")
    }
}

#[cfg(test)]
mod tests;
