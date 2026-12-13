//! The app's one edit ledger (Arch 2a): the GPUI global that holds `edit_ledger::Ledger`, the way to
//! update and read it, and the mark an agent's edits are drawn with (asked of the providers). The
//! ledger's rules stay GPUI-free in `edit_ledger`.

use std::time::Instant;

use gpui::{App, BorrowAppContext, Global};

use fuxx_text::edit_ledger::Ledger;
use fuxx_text::live_lines::{AgentMark, letter_of};

/// The app-wide ledger.
#[derive(Default)]
struct LedgerGlobal(Ledger);

impl Global for LedgerGlobal {}

/// Starts the app with an empty ledger.
pub fn init(cx: &mut App) {
    cx.set_global(LedgerGlobal::default());
}

/// The app's ledger, if anything has recorded into it yet.
pub fn ledger(cx: &App) -> Option<&Ledger> {
    cx.try_global::<LedgerGlobal>().map(|g| &g.0)
}

/// Runs `f` on the app's ledger at the present time, then prunes it. A scene that never set the
/// global gets an empty ledger.
pub fn update(cx: &mut gpui::App, f: impl FnOnce(&mut Ledger, Instant)) {
    if !cx.has_global::<LedgerGlobal>() {
        cx.set_global(LedgerGlobal::default());
    }
    cx.update_global::<LedgerGlobal, _>(|LedgerGlobal(ledger), _| {
        let now = Instant::now();
        f(ledger, now);
        ledger.prune(now);
    });
}

/// The mark drawn for agent program `name`: a provider fuxx knows has its own colour; any other
/// agent is drawn grey (`rgb: None`).
pub fn agent_mark_for(name: &str) -> AgentMark {
    match fuxx_agent::providers::by_name(name) {
        Some(p) => {
            let info = p.info();
            AgentMark {
                name: info.name.into(),
                letter: letter_of(info.name),
                rgb: Some(info.badge_rgb),
            }
        }
        None => AgentMark {
            name: name.into(),
            letter: letter_of(name),
            rgb: None,
        },
    }
}

#[cfg(test)]
#[path = "edit_ledger_global_tests.rs"]
mod tests;
