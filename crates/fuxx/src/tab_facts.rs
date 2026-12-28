//! What the chrome shows for a tab (Arch 3b): its title, icon, mark and tooltip, and what the chrome may do with it
//! (the palette's rows, the right sidebar's follow, the pane menu's rows), as its kind answers through the tab registry
//! (`Kind::facts`), computed when asked, never kept. In the app, not the shell: its icon names an agent's logo. Must not: be stored; nothing reads a stale one.

use std::time::Instant;

use gpui::SharedString;

use crate::palette_items::Focused;
use crate::right_sidebar::Follow;
use crate::tab_bar::TabIcon;
use fuxx_term::status::Status;

/// What is said of a finished agent tab with `n` things still running (M11bl): the sidebar's line two, the status bar and
/// the tab's tooltip.
pub(crate) fn running_words(n: usize) -> String {
    format!("{n} running")
}

#[derive(Clone, Debug, PartialEq)]
pub struct TabFacts {
    /// Its handle (an agent tab's, M11bf), shown before its title.
    pub handle: Option<SharedString>,
    pub title: SharedString,
    pub icon: TabIcon,
    /// Its mark (Idle for a page or a file).
    pub status: Status,
    /// What its tooltip says of it: `status`, but Idle for an agent asleep (M11ba).
    pub worded: Status,
    /// How many things a finished agent tab still runs (M11bl): its tooltip says them in place of `worded`.
    pub running: usize,
    /// Since when it has had `status` (none: no age to tell).
    pub since: Option<Instant>,
    /// Its whole tooltip when its kind says it (a file: its path); none: the title, then its words and age.
    pub tip: Option<String>,
    /// A line under its tooltip (a fork's "Forked from …").
    pub note: Option<String>,
    /// The palette's rows that apply while it has the focus.
    pub scope: Focused,
    /// What the right sidebar follows while it has the focus.
    pub follow: Follow,
    /// Its menu's Pop Out (a page into its own window).
    pub pops_out: bool,
    /// Its menu's Open in Classic View (an agent's conversation in its own terminal): none, no such row; else whether
    /// it can be chosen (with a conversation).
    pub classic: Option<bool>,
    /// Its mark's place and id in the marks' clock (an agent's `aN`); none: no mark of its own.
    pub mark: Option<(&'static str, u64)>,
    /// It takes what is dragged onto its pill (a command block, paths) into its prompt (an agent's).
    pub attachable: bool,
    /// Its own close question says it is at work (an agent's; a terminal's only counts when several close at once).
    pub says_busy: bool,
    /// A double click on its pill renames it (a terminal's); else it keeps a preview.
    pub click_renames: bool,
}

impl TabFacts {
    /// An idle tab titled `title` with `icon` and the palette's `scope` rows (a page, a file): no mark, nothing more
    /// in its menu, the right sidebar keeping what it followed.
    pub fn idle(title: SharedString, icon: TabIcon, scope: Focused) -> Self {
        Self {
            handle: None,
            title,
            icon,
            status: Status::Idle,
            worded: Status::Idle,
            running: 0,
            since: None,
            tip: None,
            note: None,
            scope,
            follow: Follow::Keep,
            pops_out: false,
            classic: None,
            mark: None,
            attachable: false,
            says_busy: false,
            click_renames: false,
        }
    }
}

#[cfg(test)]
#[path = "tab_facts_tests.rs"]
mod tests;
