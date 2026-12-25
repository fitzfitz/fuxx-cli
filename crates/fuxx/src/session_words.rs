//! The words and the urgency the chrome gives terminal sessions: what a workspace is called after its terminal, the
//! program's own title when it says more, and which status shows for several (M7, M11c). Pure, so the rules are
//! unit-tested. Must not: know about groups or the layout (`fuxx_workspace::model`).

use fuxx_term::session_name::DEFAULT_NAME;
use fuxx_term::status::Status;

/// A workspace's name while its terminal has only the default one (2026-11-10, your call).
pub const NEW_WORKSPACE_NAME: &str = "New Fuxxpace";

/// A workspace named after its terminal: that terminal's name, unless it is only the default
/// `╭∩╮` (the terminal's tab keeps that).
pub fn workspace_name(terminal: &str) -> &str {
    if terminal == DEFAULT_NAME {
        NEW_WORKSPACE_NAME
    } else {
        terminal
    }
}

/// The program's title, when it says something `name` doesn't (shown under the name in a
/// tooltip); none when it is blank or the same.
pub fn extra_title<'a>(name: &str, title: Option<&'a str>) -> Option<&'a str> {
    title.filter(|t| !t.trim().is_empty() && t.trim() != name.trim())
}

/// How much a status needs you, for roll-ups: Waiting > Working > Done > Idle. (Your report,
/// 2026-11-21: a workspace still working shows it, not a finished tab's ✓ beside it; was
/// Waiting > Done > Working since M7. The closed group header already ranked so.)
pub fn urgency(status: Status) -> u8 {
    match status {
        Status::Idle => 0,
        Status::Done => 1,
        Status::Working => 2,
        Status::Waiting => 3,
    }
}

/// The most urgent status of a group: Waiting > Working > Done > Idle.
pub fn rolled_up(statuses: impl IntoIterator<Item = Status>) -> Status {
    statuses
        .into_iter()
        .max_by_key(|s| urgency(*s))
        .unwrap_or(Status::Idle)
}

#[cfg(test)]
#[path = "session_words_tests.rs"]
mod tests;
