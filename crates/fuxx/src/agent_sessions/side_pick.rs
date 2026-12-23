//! The Agents panel's row and pick rules, without drawing (the redesign, chore 2026-12-21): what a row's click does,
//! what the pick holds, what Clean up… takes, which menu a row gets, and when an open question goes.

use std::collections::HashSet;

use super::side::SideChange;
use super::tidy::ListRow;

/// What a row's own click does: an open session's goes to its tab, another's resumes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowClick {
    GoTo,
    Resume,
}

/// The click for a row open (or not) in a tab.
pub(crate) fn row_click(open: bool) -> RowClick {
    if open {
        RowClick::GoTo
    } else {
        RowClick::Resume
    }
}

/// ⌘-click or the menu's Select on `row`: in the pick or out of it; an open row is never picked. Whether it's picked now.
pub(crate) fn pick_toggle(pick: &mut HashSet<String>, row: &ListRow) -> bool {
    if row.open {
        return false;
    }
    if pick.remove(&row.id) {
        false
    } else {
        pick.insert(row.id.clone());
        true
    }
}

/// The pick holds only rows you can see: shown and not open (one opened since drops out).
pub(crate) fn trim_pick(pick: &mut HashSet<String>, shown: &[&ListRow]) {
    pick.retain(|id| shown.iter().any(|r| &r.id == id && !r.open));
}

/// This project's Clean up…: the listed rows (the rules of what goes still decide).
pub(crate) fn clean_ids(shown: &[&ListRow]) -> Vec<String> {
    shown.iter().map(|r| r.id.clone()).collect()
}

/// The right-click's menu for a row: open → Open; picked while two or more are → Picked; else Closed.
pub(crate) fn menu_case(
    open: bool,
    picked: bool,
    n_picked: usize,
) -> crate::context_menu::SessionCase {
    use crate::context_menu::SessionCase;
    match (open, picked) {
        (true, _) => SessionCase::Open,
        (false, true) if n_picked >= 2 => SessionCase::Picked(n_picked),
        (false, picked) => SessionCase::Closed { picked },
    }
}

/// Whether an open Delete or Clean question stays through `change`: only when nothing shown changed (the review's
/// finding 1: a question about one folder or scope must never be answered under another).
pub(crate) fn question_survives(change: SideChange) -> bool {
    change == SideChange::Same
}

/// Whether a question naming `asked` stays once a fold hides `folded`: not when it names any of them.
pub(crate) fn question_survives_fold(asked: &[String], folded: &[String]) -> bool {
    !asked.iter().any(|id| folded.contains(id))
}
