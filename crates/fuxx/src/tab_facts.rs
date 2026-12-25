//! What the chrome shows for a tab (Arch 3b): its title, icon, mark and tooltip, as its kind answers through the tab
//! registry (`Kind::facts`), computed when drawn, never kept. In the app until the tab bar moves to the shell (Arch
//! 3c): its icon names an agent's logo. Must not: be stored; nothing reads a stale one.

use std::time::Instant;

use gpui::SharedString;

use crate::tab_bar::TabIcon;
use fuxx_term::status::Status;

#[derive(Clone, Debug, PartialEq)]
pub struct TabFacts {
    pub title: SharedString,
    pub icon: TabIcon,
    /// Its mark (Idle for a page or a file).
    pub status: Status,
    /// Since when it has had `status` (none: no age to tell).
    pub since: Option<Instant>,
    /// Its whole tooltip when its kind says it (a file: its path); none: the title and status.
    pub tip: Option<String>,
}
