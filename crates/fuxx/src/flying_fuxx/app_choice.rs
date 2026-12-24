//! Settings → Remote's chat app (M11bi): choosing Telegram or Discord (asking first while paired, since one app is
//! paired at a time), switching (what ran for the other stops; the chosen app's kept token is loaded), and the host's
//! words that name the app.

use super::host::{self, PairingState};
use super::{Flying, files};
use fuxx_remote::ChatKind;
use gpui::App;

/// The clipboard held no token for `app`.
pub(super) fn not_a_token(app: ChatKind) -> &'static str {
    match app {
        ChatKind::Telegram => {
            "The clipboard doesn't hold a bot token. Copy the one @BotFather gave you, then try again."
        }
        ChatKind::Discord => {
            "The clipboard doesn't hold a bot token. Copy it from the Bot page in the Discord Developer Portal, then try again."
        }
    }
}

/// A tab's thread couldn't be made.
pub(super) fn no_thread(app: ChatKind) -> &'static str {
    match app {
        ChatKind::Telegram => "✈ Telegram didn't make this tab's topic, so remote is off.",
        ChatKind::Discord => "✈ Discord didn't make this tab's thread, so remote is off.",
    }
}

/// What choosing an app in Settings does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum AppChoice {
    /// It is the one in use.
    Same,
    /// Paired with the other: ask first (the question).
    Ask(String),
    Switch,
    /// A token check or pairing is running: nothing changes until it ends.
    Wait,
}

/// Choosing `wanted` while `current` is in use, Flying fuxx is in `state`, and a check is running (`busy`).
pub(super) fn app_choice(
    state: &PairingState,
    current: ChatKind,
    wanted: ChatKind,
    busy: bool,
) -> AppChoice {
    match state {
        _ if busy && wanted != current => AppChoice::Wait,
        _ if wanted == current => AppChoice::Same,
        PairingState::Paired { group, .. } => {
            AppChoice::Ask(format!("Unpair from {group} to use {}?", wanted.label()))
        }
        _ => AppChoice::Switch,
    }
}

/// Settings' app switch: the other app (asking first while paired).
pub(crate) fn choose_app(wanted: ChatKind, cx: &mut App) {
    let f = cx.global::<Flying>();
    match app_choice(&f.state, f.kind(), wanted, f.busy) {
        AppChoice::Same | AppChoice::Wait => {}
        AppChoice::Ask(_) => cx.global_mut::<Flying>().asking = Some(wanted),
        AppChoice::Switch => switch_app(wanted, cx),
    }
}

/// The question's answer: unpair and switch (`yes`), or stay.
pub(crate) fn answer_app_question(yes: bool, cx: &mut App) {
    let Some(wanted) = cx.global_mut::<Flying>().asking.take() else {
        return;
    };
    if yes {
        host::unpair(cx);
        switch_app(wanted, cx);
    }
}

/// Uses `app` from now on: what ran for the other stops, and `app`'s kept token (if any) is loaded.
fn switch_app(app: ChatKind, cx: &mut App) {
    let f = cx.global_mut::<Flying>();
    let _ = files::save_app(&f.dir, app);
    (f.app, f.asking, f.note) = (app, None, None);
    (f.bot, f.link, f.remote, f.state) = (None, None, None, PairingState::NoToken);
    host::load(cx);
}
