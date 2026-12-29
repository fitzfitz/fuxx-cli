//! The keyboard in a popover (M11bo): what the cursor can stand on, what each key does there, and where the cursor goes when
//! its row does. Pure. Must not: do it (`status_bar::keyboard` does), or draw the cursor.

use fuxx_ui::components::list::{CLAMP, step};
use gpui::Keystroke;

use super::state::{Fold, Folds, Sort};

/// What the cursor can stand on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Spot {
    /// A gauge.
    Sort(Sort),
    /// A title, a tab, a quiet line.
    Fold(Fold),
    Port(u16),
}

/// What a key asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Does {
    Move(i32),
    /// As a click on the row.
    Press,
    Open(bool),
    GoToTab,
}

/// What that comes to where the cursor stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Act {
    Stand(Spot),
    Sort(Sort),
    Toggle(Fold),
    OpenPort(u16),
    GoTo(Spot),
}

/// ↑ ↓, ↩ and space, → and ←, ⌘↩. (Esc closes any popover of the bar, `Workspace::close_status_popovers`.)
pub(crate) fn does(keystroke: &Keystroke) -> Option<Does> {
    let held = keystroke.modifiers;
    let plain = !(held.platform || held.control || held.alt || held.shift);
    let command = held.platform && !(held.control || held.alt || held.shift);
    match &*keystroke.key {
        "down" if plain => Some(Does::Move(1)),
        "up" if plain => Some(Does::Move(-1)),
        "enter" | "space" if plain => Some(Does::Press),
        "right" if plain => Some(Does::Open(true)),
        "left" if plain => Some(Does::Open(false)),
        "enter" if command => Some(Does::GoToTab),
        _ => None,
    }
}

/// What `does` comes to with the `cursor` on one of `spots`, all there are in drawn order; none: nothing.
pub(crate) fn act(does: Does, cursor: Option<Spot>, spots: &[Spot], folds: &Folds) -> Option<Act> {
    let at = cursor.and_then(|c| spots.iter().position(|s| *s == c));
    if let Does::Move(by) = does {
        return step(at, spots.len(), by, &CLAMP).map(|to| Act::Stand(spots[to]));
    }
    let at = at?;
    match (does, spots[at]) {
        (Does::Press, Spot::Sort(sort)) => Some(Act::Sort(sort)),
        (Does::Press, Spot::Fold(fold)) => Some(Act::Toggle(fold)),
        (Does::Press, Spot::Port(port)) => Some(Act::OpenPort(port)),
        // The gauges stand side by side.
        (Does::Open(second), Spot::Sort(_)) => {
            let to = if second { Sort::Second } else { Sort::First };
            Some(Act::Stand(Spot::Sort(to)))
        }
        (Does::Open(open), Spot::Fold(fold)) if open != folds.is_open(fold) => {
            Some(Act::Toggle(fold))
        }
        (Does::Open(false), spot) => title_of(spot, &spots[..at]).map(Act::Stand),
        (Does::GoToTab, spot @ (Spot::Fold(Fold::Tab(_)) | Spot::Port(_))) => Some(Act::GoTo(spot)),
        _ => None,
    }
}

/// The title `spot` is under, of those drawn `above` it.
fn title_of(spot: Spot, above: &[Spot]) -> Option<Spot> {
    let inside = matches!(
        spot,
        Spot::Fold(Fold::Tab(_) | Fold::QuietTabs(_)) | Spot::Port(_)
    );
    let title = |s: &&Spot| matches!(s, Spot::Fold(Fold::Workspace(_) | Fold::OwnPorts));
    above.iter().rev().find(title).copied().filter(|_| inside)
}

/// Where the cursor stands once `now` is drawn in the place of `before`: on its row; that gone, the next one that is still
/// there, else the one before.
pub(crate) fn settle(cursor: Option<Spot>, before: &[Spot], now: &[Spot]) -> Option<Spot> {
    let cursor = cursor?;
    let at = before.iter().position(|s| *s == cursor)?;
    let still = |s: &&Spot| now.contains(s);
    let after = before[at..].iter().find(still);
    after.or(before[..at].iter().rev().find(still)).copied()
}

#[cfg(test)]
#[path = "keys_tests.rs"]
mod tests;
