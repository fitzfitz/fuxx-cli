//! Pairing, on the UI thread: Settings' Pair (a new code, and a link polling for it) and Cancel, and the code
//! arriving — refused with why (Topics off), or its group checked off the UI thread (the bot an admin with Manage
//! topics, nobody else in it) and then paired. A refusal is said in Settings and in that group.

use super::host::{self, PairingState};
use super::{Flying, files};
use fuxx_remote::{ChatId, ChatKind, Incoming, PairCode, Pairing, RemoteError, try_pair};
use gpui::App;

/// Said where you paired.
fn paired_words(app: ChatKind) -> &'static str {
    match app {
        ChatKind::Telegram => {
            "fuxx is paired with this group. At the Mac, type /flying-fuxx in an agent tab to reach it from here."
        }
        ChatKind::Discord => {
            "fuxx is paired with this server. At the Mac, type /flying-fuxx in an agent tab to reach it from here."
        }
    }
}

/// What a message means while pairing.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum PairStep {
    Ignore,
    Refused(RemoteError),
    Check(Pairing),
}

pub(super) fn pair_step(code: &PairCode, msg: &Incoming, now: u64) -> PairStep {
    match try_pair(code, msg, now) {
        None => PairStep::Ignore,
        Some(Err(e)) => PairStep::Refused(e),
        Some(Ok(pairing)) => PairStep::Check(pairing),
    }
}

/// Pairing refused for `e`: the code stays up, with why (in `kind`'s words).
pub(super) fn refused(bot: &str, code: PairCode, e: &RemoteError, kind: ChatKind) -> PairingState {
    PairingState::Pairing {
        bot: bot.into(),
        code,
        problem: Some(e.words(kind)),
    }
}

/// Settings' Pair (or Pair again): a new code, and a new link polling for it.
pub(crate) fn pair(cx: &mut App) {
    let now = host::now(cx);
    let Some(bot) = cx.global::<Flying>().bot.clone() else {
        return;
    };
    let code = PairCode::new(fuxx_base::os::random_bytes::<2>().unwrap_or_default(), now);
    let f = cx.global_mut::<Flying>();
    f.state = PairingState::Pairing {
        bot: f.state.bot().into(),
        code,
        problem: None,
    };
    host::start_link(cx, bot, None);
}

/// Settings' Cancel while pairing.
pub(crate) fn cancel_pairing(cx: &mut App) {
    let f = cx.global_mut::<Flying>();
    f.link = None;
    f.state = PairingState::Unpaired {
        bot: f.state.bot().into(),
    };
}

/// A message while pairing.
pub(super) fn arrived(code: &PairCode, msg: Incoming, now: u64, cx: &mut App) {
    match pair_step(code, &msg, now) {
        PairStep::Ignore => {}
        PairStep::Refused(e) => {
            let f = cx.global::<Flying>();
            let state = refused(f.state.bot(), *code, &e, f.kind());
            refuse(msg.chat, state, cx);
        }
        PairStep::Check(pairing) => check(pairing, *code, cx),
    }
}

/// The code came from a group that can't pair: `state` says why, in Settings, and the group hears it too.
fn refuse(chat: ChatId, state: PairingState, cx: &mut App) {
    let PairingState::Pairing {
        problem: Some(why), ..
    } = &state
    else {
        return;
    };
    let tell = host::post(why);
    let f = cx.global_mut::<Flying>();
    f.state = state;
    if let Some(link) = &f.link {
        link.send(chat, vec![tell]);
    }
}

/// The code came from `pairing`'s group: its bot rights and members checked off the UI thread.
fn check(pairing: Pairing, code: PairCode, cx: &mut App) {
    let Some(bot) = cx.global::<Flying>().bot.clone() else {
        return;
    };
    cx.global_mut::<Flying>().busy = true;
    let task = cx.background_executor().spawn(async move {
        bot.check_place(pairing.chat)?;
        bot.place_name(pairing.chat)
    });
    cx.spawn(async move |cx| {
        let result = task.await;
        cx.update(|cx| {
            cx.global_mut::<Flying>().busy = false;
            match result {
                Ok(group) => paired(pairing, group, cx),
                Err(e) => {
                    let f = cx.global::<Flying>();
                    let state = refused(f.state.bot(), code, &e, f.kind());
                    refuse(pairing.chat, state, cx);
                }
            }
        });
    })
    .detach();
}

fn paired(pairing: Pairing, group: String, cx: &mut App) {
    let f = cx.global_mut::<Flying>();
    // The pairing is the chosen app's.
    let pairing = Pairing {
        app: f.kind(),
        ..pairing
    };
    if let Some(bot) = &f.bot {
        let _ = bot.set_pairing(Some(pairing));
    }
    let _ = files::save_pairing(&f.dir, &pairing, &group);
    f.remote = Some(host::new_remote(pairing));
    f.state = PairingState::Paired {
        bot: f.state.bot().into(),
        group,
    };
    if let Some(link) = &f.link {
        link.set_paired(Some(pairing.chat));
        link.send(pairing.chat, vec![host::post(paired_words(pairing.app))]);
    }
    host::menu(cx, pairing.chat, true);
}
