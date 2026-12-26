//! The settings browser tabs own (Arch 3d): the address bar, whether pages keep their data, and where a clicked link
//! opens. Must not: open anything.

use fuxx_base::config::{Entry, choice_from_entries, switch_from_entries};
use fuxx_ui::settings::Setting;
use gpui::Global;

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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BrowserSettings {
    /// `browser-address-bar`: the address field (default on).
    pub address_bar: bool,
    /// `browser-keep-data`: pages opened from now on keep cookies, logins and site data on disk between runs (default
    /// off: each run starts from nothing).
    pub keep_data: bool,
    /// `open-links-in`: where a clicked link opens (batch 3, chore 6; a browser split by default).
    pub open_links_in: OpenLinksIn,
}

impl Global for BrowserSettings {}

impl Setting for BrowserSettings {
    const KEYS: &'static [&'static str] =
        &["browser-address-bar", "browser-keep-data", "open-links-in"];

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
        let read = Self {
            address_bar,
            keep_data,
            open_links_in,
        };
        (read, warnings)
    }
}

#[cfg(test)]
#[path = "browser_settings_tests.rs"]
mod tests;
