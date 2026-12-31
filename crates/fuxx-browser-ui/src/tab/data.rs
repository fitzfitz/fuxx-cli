//! The browser tab in the layout (Arch 3b): its data (the address a restore reopens), and how the shell draws and closes
//! it (its view is kept until the workspace takes its page out of the window). Must not: drive the page.

use fuxx_workspace::model::{Model, TabId};
use fuxx_workspace::tab::{Close, RenderPolicy, TabData, TabItem, data_as};
use serde::{Deserialize, Serialize};

use super::BrowserTab;

/// A browser tab's title until it shows a page.
pub const BROWSER_TITLE: &str = "New tab";

/// A browser tab's data: the address to open (none: a blank page), saved only once it has one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowserData {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// The page another program opened in fuxx's Chrome, by Chrome's name for it: the tab is that one's.
    #[serde(skip)]
    pub guest: Option<String>,
}

// Another program's page is gone when fuxx starts again.
fuxx_workspace::serde_tab_data!(BrowserData, BrowserTab::KIND, saved: |data| data.guest.is_none());

impl BrowserData {
    pub fn new(url: Option<String>) -> Self {
        Self { url, guest: None }
    }

    /// For the page another program opened as `target`.
    pub fn of_guest(target: String) -> Self {
        Self {
            url: None,
            guest: Some(target),
        }
    }

    /// The layout's data for a browser tab opening this.
    pub fn boxed(self) -> Box<dyn TabData> {
        Box::new(self)
    }
}

impl TabItem for BrowserTab {
    const KIND: &'static str = "browser";

    /// Drawn each frame: its page sits over it and follows where it's drawn.
    fn render_policy(&self) -> RenderPolicy {
        RenderPolicy::Live
    }

    /// Its page leaves the window only when the workspace says (`close_browser_pages`, which also wipes saved data
    /// that no open page needs).
    const CLOSE: Close = Close::KeepAlive;
}

/// The browser tab data `data` opens, if it's a browser tab's.
pub fn browser_of(data: &dyn TabData) -> Option<&BrowserData> {
    data_as::<BrowserData>(data)
}

/// Whether `data` is a browser tab's.
pub fn is_browser(data: &dyn TabData) -> bool {
    browser_of(data).is_some()
}

/// Browser tab `tab`'s page is at `url` now: kept as the address it reopens (not a blank page). Whether that changed
/// it (false for an unknown tab or one not a browser's).
pub fn follow_page(model: &mut Model, tab: TabId, url: &str) -> bool {
    let now = Some(url).filter(|u| !u.is_empty() && *u != "about:blank");
    let Some(data) = model.data_of_mut::<BrowserData>(tab) else {
        return false;
    };
    if now.is_none() || data.url.as_deref() == now {
        return false;
    }
    data.url = now.map(str::to_string);
    true
}

/// A saved browser tab (the tests' shorthand).
#[cfg(any(test, feature = "test-support"))]
pub fn saved(url: Option<String>) -> fuxx_workspace::tab::SavedTab {
    use fuxx_workspace::tab::SavedTab;
    SavedTab::from_data(
        &BrowserData::new(url),
        &mut fuxx_workspace::tab::SaveSink::default(),
    )
    .expect("a page saves")
}

#[cfg(test)]
#[path = "data_tests.rs"]
mod tests;
