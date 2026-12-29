//! The tab's side of an agent that uses its page (Browser 2): how far its console and requests have been read.
//! Must not: act on the page.

use std::cell::{Cell, RefCell};

use fuxx_browser::drive::Seen;

use super::BrowserTab;

/// What fuxx keeps for the agents that use the page: how far they have read its console, and its scripts'
/// requests (`fuxx_browser::drive::recorded`).
#[derive(Default)]
pub struct Heard {
    pub console: Cell<u64>,
    pub requests: Cell<u64>,
    /// How the page was before the act that made it ask something (`crate::steps::Reach::keep`).
    pub before: RefCell<Option<Seen>>,
}

impl BrowserTab {
    pub fn heard(&self) -> &Heard {
        &self.heard
    }
}
