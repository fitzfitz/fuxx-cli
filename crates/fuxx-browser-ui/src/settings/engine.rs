//! The browser engine's settings (Browser 3): which one new tabs are on, and which Chrome is Chromium. Must not: get one.

use std::path::PathBuf;

use fuxx_base::config::{Entry, choice_from_entries};
use fuxx_ui::settings::Setting;
use fuxx_ui::settings::row::{Options, SettingRow};

use super::BrowserSettings;

/// `browser-engine = webkit|chromium` (Browser 3): what tabs opened from now on are on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum EngineChoice {
    #[default]
    WebKit,
    Chromium,
}

impl EngineChoice {
    pub const ALL: [EngineChoice; 2] = [EngineChoice::WebKit, EngineChoice::Chromium];

    /// As written in the settings file.
    pub fn value(self) -> &'static str {
        match self {
            EngineChoice::WebKit => "webkit",
            EngineChoice::Chromium => "chromium",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            EngineChoice::WebKit => "WebKit",
            EngineChoice::Chromium => "Chromium",
        }
    }
}

/// The key of `BrowserSettings::engine`.
pub const ENGINE_KEY: &str = "browser-engine";
/// The key of `BrowserSettings::browser`.
pub const CHROMIUM_APP_KEY: &str = "browser-chromium-app";

/// `BrowserSettings::engine` and `browser`, with a warning per value that can't be read.
pub(super) fn read(entries: &[Entry]) -> (Option<EngineChoice>, Option<PathBuf>, Vec<String>) {
    let (engine, warnings) = choice_from_entries(
        entries,
        ENGINE_KEY,
        None,
        &EngineChoice::ALL.map(Some),
        |choice| choice.unwrap_or_default().value(),
    );
    let app = entries.iter().rfind(|e| e.key == CHROMIUM_APP_KEY);
    let app = app.map(|e| e.value.trim()).filter(|v| !v.is_empty());
    (engine, app.map(PathBuf::from), warnings)
}

pub const ENGINE: SettingRow = SettingRow::choice(
    ENGINE_KEY,
    "Engine",
    "Chromium comes as a plugin, and is downloaded when you have no Chrome. Applies to tabs opened after the change. Logins don't move between engines.",
    &Options {
        all: &EngineChoice::ALL,
        label: EngineChoice::label,
        value: EngineChoice::value,
        now: |cx| BrowserSettings::get(cx).engine.unwrap_or_default(),
        // No line is never asked.
        always_written: true,
    },
)
.named("Browser engine")
.found_by(&["chromium", "chrome", "webkit", "playwright"]);
