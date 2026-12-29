//! The tab's side of an agent that uses its page (Browser 2): how far its console and requests have been read.
//! Must not: act on the page.

use std::cell::Cell;

use super::BrowserTab;

/// How far an agent has read the page's console, and its scripts' requests (`fuxx_browser::drive::recorded`).
#[derive(Default)]
pub struct Heard {
    pub console: Cell<u64>,
    pub requests: Cell<u64>,
}

impl BrowserTab {
    pub fn heard(&self) -> &Heard {
        &self.heard
    }
}
