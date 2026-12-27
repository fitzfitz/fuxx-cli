//! What the window keeps of its browser tabs (Arch 3d): their titles and uses, the windows popped out of them, and whether
//! saved browser data waits to be deleted. Must not: hold a page (the tab's view does) or touch one (`workspace_browser`).

use std::collections::HashMap;

use fuxx_workspace::model::TabId;

use crate::workspace_browser::Browsers;
use fuxx_browser_ui::window::Browser;

pub(crate) struct BrowserTabs {
    /// Each tab's title as its page last said (for the tab bar and a workspace's name).
    titles: HashMap<TabId, String>,
    /// Counts the tabs' uses (`BrowserTab::last_used`).
    uses: u64,
    /// The one focused as of the last frame (it counts as used when it becomes so).
    focused: Option<TabId>,
    /// Tabs popped out into windows of their own (M10c's).
    popped: Browsers,
    last_popped: u64,
    /// Whether the 500 ms check of those windows is running (only while one is open).
    ticking: bool,
    /// The saved browser data may hold something (a window was opened with `browser-keep-data` on): kept in the sessions
    /// file until it has been deleted.
    data_kept: bool,
    /// Deleting it is under way.
    wiping: bool,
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
    /// As its page last said; none: it said nothing yet.
    pub(crate) fn title(&self, tab: TabId) -> Option<&str> {
        self.titles.get(&tab).map(String::as_str)
    }

    pub(crate) fn set_title(&mut self, tab: TabId, title: String) {
        self.titles.insert(tab, title);
    }

    pub(crate) fn keep_titles(&mut self, is_browser: impl Fn(TabId) -> bool) {
        self.titles.retain(|tab, _| is_browser(*tab));
    }

    /// Quitting ended every session: the popped-out windows close.
    pub(crate) fn clear(&mut self) {
        self.titles.clear();
        self.popped = Browsers::new();
    }

    /// Whether `focused` is another tab than last frame.
    pub(crate) fn focus_moved(&mut self, focused: Option<TabId>) -> bool {
        std::mem::replace(&mut self.focused, focused) != focused
    }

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

    pub(crate) fn popped(&self) -> &Browsers {
        &self.popped
    }

    pub(crate) fn popped_mut(&mut self) -> &mut Browsers {
        &mut self.popped
    }

    /// True: the windows' check starts now (one is open, and it wasn't running).
    pub(crate) fn start_check(&mut self) -> bool {
        !self.ticking && self.check_goes_on()
    }

    /// Whether it runs again; if not, it has stopped.
    pub(crate) fn check_goes_on(&mut self) -> bool {
        self.ticking = !self.popped.is_empty();
        self.ticking
    }

    pub(crate) fn data_kept(&self) -> bool {
        self.data_kept
    }

    pub(crate) fn set_data_kept(&mut self, kept: bool) {
        self.data_kept = kept;
    }

    pub(crate) fn wiping(&self) -> bool {
        self.wiping
    }

    pub(crate) fn set_wiping(&mut self, wiping: bool) {
        self.wiping = wiping;
    }
}
