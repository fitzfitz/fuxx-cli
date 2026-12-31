//! The settings browser tabs own (Arch 3d): the address bar, whether pages keep their data, where a clicked link opens, and
//! the engine pages are on. Must not: open anything, or get an engine.

use std::path::PathBuf;

use fuxx_base::config::{Entry, choice_from_entries, switch_from_entries};
use fuxx_ui::settings::Setting;
use fuxx_ui::settings::row::{Options, SettingRow};
use gpui::Global;

mod engine;

pub use engine::{CHROMIUM_APP_KEY, ENGINE, ENGINE_KEY, EngineChoice};

/// `open-links-in = split|tab|browser` (batch 3, chore 6): where a clicked link opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum OpenLinksIn {
    /// A browser split on the right (reused once there).
    #[default]
    Split,
    /// A new tab in the pane you clicked in.
    ThisPane,
    /// Your default browser.
    Browser,
}

impl OpenLinksIn {
    /// In Preferences' order.
    pub const ALL: [OpenLinksIn; 3] = [
        OpenLinksIn::Split,
        OpenLinksIn::ThisPane,
        OpenLinksIn::Browser,
    ];

    /// As written in the settings file.
    pub fn value(self) -> &'static str {
        match self {
            OpenLinksIn::Split => "split",
            OpenLinksIn::ThisPane => "tab",
            OpenLinksIn::Browser => "browser",
        }
    }

    /// As Preferences shows it.
    pub fn label(self) -> &'static str {
        match self {
            OpenLinksIn::Split => "Split on the right",
            OpenLinksIn::ThisPane => "Tab in this pane",
            OpenLinksIn::Browser => "Default browser",
        }
    }
}

/// How browser tabs and windows work.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserSettings {
    /// `browser-address-bar`: the address field (default on).
    pub address_bar: bool,
    /// `browser-keep-data`: pages opened from now on keep cookies, logins and site data on disk between runs (default
    /// off: each run starts from nothing).
    pub keep_data: bool,
    /// `open-links-in`: where a clicked link opens (batch 3, chore 6; a browser split by default).
    pub open_links_in: OpenLinksIn,
    /// `browser-tools`: agent tabs started from now on get the browser tools (default on).
    pub agent_tools: bool,
    /// `browser-engine`; none: you were never asked, so WebKit, and Chromium is offered.
    pub engine: Option<EngineChoice>,
    /// `browser-chromium-app`: which Chrome on this Mac Chromium is, its program; none: the first found.
    pub browser: Option<PathBuf>,
}

impl Global for BrowserSettings {}

impl Setting for BrowserSettings {
    const KEYS: &'static [&'static str] = &[
        "browser-address-bar",
        "browser-keep-data",
        "open-links-in",
        "browser-tools",
        ENGINE_KEY,
        CHROMIUM_APP_KEY,
    ];

    fn from_entries(entries: &[Entry]) -> (Self, Vec<String>) {
        let (address_bar, mut warnings) = switch_from_entries(entries, "browser-address-bar", true);
        let (keep_data, w) = switch_from_entries(entries, "browser-keep-data", false);
        warnings.extend(w);
        let (open_links_in, w) = choice_from_entries(
            entries,
            "open-links-in",
            OpenLinksIn::default(),
            &OpenLinksIn::ALL,
            OpenLinksIn::value,
        );
        warnings.extend(w);
        let (agent_tools, w) = switch_from_entries(entries, "browser-tools", true);
        warnings.extend(w);
        let (engine, browser, w) = engine::read(entries);
        warnings.extend(w);
        let read = Self {
            address_bar,
            keep_data,
            open_links_in,
            agent_tools,
            engine,
            browser,
        };
        (read, warnings)
    }
}

pub const OPEN_LINKS: SettingRow = SettingRow::choice(
    "open-links-in",
    "Open links in",
    "Links you click in terminals, files and the agent chat.",
    &Options {
        all: &OpenLinksIn::ALL,
        label: OpenLinksIn::label,
        value: OpenLinksIn::value,
        now: |cx| BrowserSettings::get(cx).open_links_in,
        always_written: false,
    },
)
.found_by(&["link", "url", "split"]);

pub const ADDRESS_BAR: SettingRow = SettingRow::switch(
    "browser-address-bar",
    "Show address bar",
    "The bar with the address, back and reload above each page.",
    |cx| BrowserSettings::get(cx).address_bar,
);

pub const KEEP_DATA: SettingRow = SettingRow::switch(
    "browser-keep-data",
    "Keep history and data",
    "Turning this off deletes saved browser data. Applies to browser windows opened after the change.",
    |cx| BrowserSettings::get(cx).keep_data,
)
.off_by_default();

pub const AGENT_TOOLS: SettingRow = SettingRow::switch(
    "browser-tools",
    "Browser tools in agent tabs",
    "Agents can open pages here and use them while you watch. Applies to agent tabs opened after the change.",
    |cx| BrowserSettings::get(cx).agent_tools,
)
.found_by(&["agent", "mcp", "tool"]);

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
