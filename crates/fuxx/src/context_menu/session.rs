//! A session's menu in the right sidebar's Agents panel (chore 2026-12-19; redesigned 2026-12-21): by what the
//! right-click is on — a closed session, an open one, or one of several picked.

use super::{Entry, MenuAction, MenuItem, item};

/// What a session's right-click is on (the redesign, chore 2026-12-21).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionCase {
    /// Not open in a tab; `picked`: in the pick.
    Closed { picked: bool },
    /// Open in a tab (or a classic view of this run).
    Open,
    /// A picked row while this many are picked (two or more).
    #[cfg_attr(not(test), expect(dead_code))] // made from Task 3 of the redesign plan
    Picked(usize),
}

/// A red item (Delete…).
fn danger(label: String, enabled: bool, action: MenuAction) -> Entry {
    Entry::Item(MenuItem {
        label,
        keys: None,
        enabled,
        danger: true,
        action,
    })
}

/// A session's menu in the right sidebar's Agents panel, by `case`.
pub fn session_menu(case: SessionCase) -> Vec<Entry> {
    let classic = || {
        item(
            "Open in Classic View",
            None,
            true,
            MenuAction::ClassicSession,
        )
    };
    let delete = |enabled| danger("Delete\u{2026}".into(), enabled, MenuAction::DeleteSession);
    match case {
        SessionCase::Closed { picked } => vec![
            item("Resume", None, true, MenuAction::ResumeSession),
            classic(),
            item(
                if picked { "Deselect" } else { "Select" },
                None,
                true,
                MenuAction::SelectSession,
            ),
            Entry::Separator,
            delete(true),
        ],
        SessionCase::Open => vec![
            item("Go to Tab", None, true, MenuAction::GoToSession),
            classic(),
            Entry::Separator,
            delete(false),
        ],
        SessionCase::Picked(n) => vec![
            danger(
                format!("Delete {n} Sessions\u{2026}"),
                true,
                MenuAction::DeletePicked,
            ),
            item("Clear Selection", None, true, MenuAction::ClearSessions),
        ],
    }
}
