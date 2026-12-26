//! What the window keeps of its browser tabs (Arch 3d): their titles and uses, the windows popped out of them, and whether
//! saved browser data waits to be deleted. Must not: hold a page (the tab's view does) or touch one (`workspace_browser`).

use std::collections::HashMap;

use fuxx_workspace::model::TabId;

use crate::browser::Browser;
use crate::workspace_browser::Browsers;

pub(crate) struct BrowserTabs {
    /// Each tab's title as its page last said (for the tab bar and a workspace's name).
    pub(crate) titles: HashMap<TabId, String>,
    /// Counts the tabs' uses (`BrowserTab::last_used`).
    uses: u64,
    /// The one focused as of the last frame (it counts as used when it becomes so).
    pub(crate) focused: Option<TabId>,
    /// Tabs popped out into windows of their own (M10c's).
    pub(crate) popped: Browsers,
    last_popped: u64,
    /// Whether the 500 ms check of those windows is running (only while one is open).
    pub(crate) ticking: bool,
    /// The saved browser data may hold something (a window was opened with `browser-keep-data` on): kept in the sessions
    /// file until it has been deleted.
    pub(crate) data_kept: bool,
    /// Deleting it is under way.
    pub(crate) wiping: bool,
}

impl Default for BrowserTabs {
    fn default() -> Self {
        Self {
            titles: HashMap::new(),
            uses: 0,
            focused: None,
            popped: Browsers::new(),
            last_popped: 0,
            ticking: false,
            data_kept: false,
            wiping: false,
        }
    }
}

impl BrowserTabs {
    /// The number of a use now: higher than any before.
    pub(crate) fn next_use(&mut self) -> u64 {
        self.uses += 1;
        self.uses
    }

    /// `browser` is a window of its own now, titled `title`.
    pub(crate) fn pop_out(&mut self, browser: Browser, title: String) {
        self.last_popped += 1;
        self.popped.insert(self.last_popped, browser, title);
    }
}
