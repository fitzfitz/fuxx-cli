//! A person's keys in a Chromium page: which of fuxx's own names for them go to the page as what, and which are the Mac's
//! clipboard's. fuxx's shortcuts are taken before any of this (its key bindings), so what is left is the page's.
//! Must not: send anything, or know the page.

use gpui::{Keystroke, Modifiers};

use fuxx_browser::cdp::input::{self, Call, Mods};

/// What a key pressed in the page does.
#[derive(Debug, PartialEq)]
pub(super) enum Does {
    /// The page's, as these calls.
    Goes(Vec<Call>),
    /// The page hears of the key first, then the clipboard is used.
    Copies(Vec<Call>),
    Cuts(Vec<Call>),
    Pastes(Vec<Call>),
    /// The Mac's own: another window of fuxx.
    Stays,
}

pub(super) fn mods(held: Modifiers) -> Mods {
    Mods {
        cmd: held.platform,
        ctrl: held.control,
        alt: held.alt,
        shift: held.shift,
    }
}

/// `key` went down; `again`: it is held, and this is a repeat.
pub(super) fn down(key: &Keystroke, again: bool) -> Does {
    let held = mods(key.modifiers);
    if held.cmd && key.key == "`" {
        return Does::Stays;
    }
    let mut press = input::key(&key.key, key.key_char.as_deref(), held, true);
    if again {
        press.params["autoRepeat"] = true.into();
    }
    let mut calls = vec![press];
    if held.cmd {
        // macOS never says that a key held with ⌘ went up.
        calls.push(up(key));
    }
    let plain = held.cmd && !held.ctrl && !held.alt && !held.shift;
    match key.key.as_str() {
        "c" if plain => Does::Copies(calls),
        "x" if plain => Does::Cuts(calls),
        "v" if held.cmd && !held.ctrl && !held.alt => Does::Pastes(calls),
        _ => Does::Goes(calls),
    }
}

pub(super) fn up(key: &Keystroke) -> Call {
    let held = mods(key.modifiers);
    input::key(&key.key, None, held, false)
}

/// ⇧, ⌃, ⌥ and ⌘ themselves went down or up.
pub(super) fn held(before: Modifiers, now: Modifiers) -> Vec<Call> {
    let each = [
        ("shift", before.shift, now.shift),
        ("control", before.control, now.control),
        ("alt", before.alt, now.alt),
        ("platform", before.platform, now.platform),
    ];
    let changed = each.into_iter().filter(|(_, before, now)| before != now);
    changed
        .map(|(name, _, down)| input::key(name, None, mods(now), down))
        .collect()
}

#[cfg(test)]
#[path = "keys_tests.rs"]
mod tests;
