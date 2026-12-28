//! The windows popped out of browser tabs (M10c's): the open ones with their titles, how often they are looked at, and when
//! closing the last ends fuxx. Must not: quit fuxx or draw a window.

use std::collections::HashMap;
use std::time::Duration;

use crate::window::Browser;

/// How often the popped-out windows' titles and top bars are brought up to date and closed
/// windows noticed; more often while a page loads, so the loading line moves smoothly.
const BROWSER_TICK: Duration = Duration::from_millis(500);
pub const BROWSER_TICK_LOADING: Duration = Duration::from_millis(100);

/// A popped-out window's title: its page's title, else "Browser".
pub fn popped_title(page: &str) -> String {
    match page.trim() {
        "" => "Browser".to_string(),
        page => page.to_string(),
    }
}

/// The wait before the next browser check, from each browser's (loading, window can be seen):
/// shorter only while a page loads in a window someone can see (a hidden one's loading line
/// needn't move, and the check costs battery).
pub fn tick_interval(browsers: impl IntoIterator<Item = (bool, bool)>) -> Duration {
    let mut browsers = browsers.into_iter();
    if browsers.any(|(loading, seen)| loading && seen) {
        BROWSER_TICK_LOADING
    } else {
        BROWSER_TICK
    }
}

/// Whether fuxx's work is all gone, so its window closes (and fuxx quits): no terminal, no
/// workspace, and no popped-out browser window still open (Pop Out of the last tab keeps fuxx).
pub fn nothing_left(terminals: usize, workspaces: usize, popped_open: usize) -> bool {
    terminals == 0 && workspaces == 0 && popped_open == 0
}

/// Whether closing `closed` popped-out windows (the user closed them) leaves nothing (see
/// `nothing_left`), so fuxx quits now: the last tab popped out, then its window closed. With
/// none closed, an empty window stays (the first run's, before any workspace).
pub fn quits_after_closing(
    closed: usize,
    terminals: usize,
    workspaces: usize,
    popped_open: usize,
) -> bool {
    closed > 0 && nothing_left(terminals, workspaces, popped_open)
}

/// What `Browsers` needs of a browser: whether the user closed its window, and its title.
pub trait BrowserWindow {
    fn is_closed(&self) -> bool;
    fn set_title(&self, title: &str);
}

impl BrowserWindow for Browser {
    fn is_closed(&self) -> bool {
        Browser::is_closed(self)
    }

    fn set_title(&self, title: &str) {
        Browser::set_title(self, title)
    }
}

/// The popped-out browser windows, by a number of their own, each with the title its window
/// shows. Dropping a browser closes its window.
pub struct Browsers<B = Browser> {
    open: HashMap<u64, (B, String)>,
}

impl<B: BrowserWindow> Default for Browsers<B> {
    fn default() -> Self {
        Self::new()
    }
}

impl<B: BrowserWindow> Browsers<B> {
    pub fn new() -> Self {
        Self {
            open: HashMap::new(),
        }
    }

    #[cfg(test)]
    pub fn get(&self, id: u64) -> Option<&B> {
        self.open.get(&id).map(|(b, _)| b)
    }

    /// Keep `browser` as window `id`, titled `title`.
    pub fn insert(&mut self, id: u64, browser: B, title: String) {
        self.open.insert(id, (browser, title));
    }

    /// Drop the browsers whose window the user closed; how many.
    pub fn forget_closed(&mut self) -> usize {
        let before = self.open.len();
        self.open.retain(|_, (browser, _)| !browser.is_closed());
        before - self.open.len()
    }

    /// Give each window the title `title_for` its browser, when that changed.
    pub fn retitle(&mut self, title_for: impl Fn(&B) -> String) {
        for (browser, shown) in self.open.values_mut() {
            let title = title_for(browser);
            if *shown != title {
                browser.set_title(&title);
                *shown = title;
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.open.is_empty()
    }

    /// Every open browser.
    pub fn iter(&self) -> impl Iterator<Item = &B> {
        self.open.values().map(|(b, _)| b)
    }
}

#[cfg(test)]
#[path = "windows_tests.rs"]
mod tests;
