//! This run's notifications (M11b), for the 🔔 popover in the title area: every notification
//! fuxx raises (a terminal finished, or waits for you: the M4 rules; or a script's `fuxx notify`),
//! whether or not macOS showed it. Newest first, at most `MAX` (the oldest go). The ones raised since the popover was last
//! opened are unseen, and the 🔔 has a dot while there are any.
//!
//! A terminal closed since keeps its entries, greyed and not clickable (`shown`): terminal ids
//! are never reused, so an entry can't jump to another terminal. A script's notification is
//! about the terminal it ran in, if any (`scripted`); one from outside fuxx has none to go to. Pure; the popover is in
//! `title_area`.

use std::collections::VecDeque;
use std::time::Instant;

use fuxx_term::status::Status;

/// How many notifications the list keeps.
pub const MAX: usize = 50;

/// One notification as it was raised.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// The terminal it was about (`sN`): where a click goes. None: a script's notification
    /// from outside fuxx's terminals.
    pub terminal: Option<u64>,
    /// Its title: the name of the workspace it was in then, or the title a script gave.
    pub title: String,
    /// What the notification said under its title: a waiting terminal's question, how long a
    /// finished one worked, or a script's text.
    pub message: String,
    /// Done or Waiting; none for a script's notification.
    pub status: Option<Status>,
    /// A command that failed (M11q): its message is drawn in the failure colour. Never a
    /// script's or an agent's notification, nor a command stopped with ⌃C.
    pub failed: bool,
    pub at: Instant,
}

impl Entry {
    /// A script's notification (`fuxx notify`): `title` and `body` as it gave them, about the
    /// terminal it ran in (`caller`, its `FUXX_SESSION`) while that one is `open`.
    pub fn scripted(
        title: &str,
        body: &str,
        caller: Option<u64>,
        open: impl Fn(u64) -> bool,
        at: Instant,
    ) -> Entry {
        Entry {
            terminal: caller.filter(|&id| open(id)),
            title: title.into(),
            message: body.into(),
            status: None,
            failed: false,
            at,
        }
    }
}

/// The list: oldest first inside, newest first out.
#[derive(Default)]
pub struct NotificationList {
    entries: VecDeque<Entry>,
    unseen: usize,
}

impl NotificationList {
    /// A notification was raised: it goes first, unseen, and past `MAX` the oldest goes.
    pub fn push(&mut self, entry: Entry) {
        self.entries.push_back(entry);
        if self.entries.len() > MAX {
            self.entries.pop_front();
        }
        self.unseen = (self.unseen + 1).min(self.entries.len());
    }

    /// The entries, newest first.
    pub fn newest_first(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().rev()
    }

    /// How many were raised since the popover was last opened (still in the list).
    pub fn unseen(&self) -> usize {
        self.unseen
    }

    /// The popover opened (or is open as one arrives): everything in it has been seen.
    pub fn mark_seen(&mut self) {
        self.unseen = 0;
    }

    /// The entries newest first, each with whether its terminal is still open (`open`), so it
    /// can be clicked; a closed one's is drawn greyed.
    pub fn shown(&self, open: impl Fn(u64) -> bool) -> Vec<(&Entry, bool)> {
        self.newest_first()
            .map(|e| (e, e.terminal.is_some_and(&open)))
            .collect()
    }
}

#[cfg(test)]
#[path = "notification_list_tests.rs"]
mod tests;
