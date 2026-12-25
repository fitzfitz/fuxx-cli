//! Flying fuxx (M11bh, design 2026-12-10): agent tabs you turn remote with `/flying-fuxx`, reached from your own
//! Telegram bot in a private group with a topic per tab. The bundled app only. `files` (the pairing, the topics left
//! open), `link` (the poll and send threads), `host` (pairing, the threads' events, Settings' actions, quitting),
//! `page` (Settings → Remote), `guide` (the setup guide), `tabs` (the agent tabs' side). While any tab is remote the
//! Mac is kept from idle-sleeping (`caffeinate -i -w`, closing the lid still sleeps it). Must not: put the token
//! anywhere but the Keychain; reach a tab that isn't remote; run outside the bundled app.

use futures::StreamExt;
use futures::channel::mpsc::unbounded;
use fuxx_remote::{ChatApp, ChatKind, Remote};
use gpui::{App, Global};
use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How often the typing sign is looked at (a sign goes at the app's `fuxx_remote::Limits::typing_every_ms`).
const TICK: Duration = Duration::from_secs(1);

mod app_choice;
mod files;
mod guide;
mod host;
mod link;
mod page;
mod page_app;
mod pairing;
mod tabs;

pub(crate) use host::{PairingState, with_remote};
pub(crate) use page::RemotePage;

/// Flying fuxx's state, one per app.
pub(crate) struct Flying {
    state: PairingState,
    /// The last problem with a pasted token.
    note: Option<String>,
    /// A check with Telegram is running.
    busy: bool,
    /// The chat app chosen in Settings (M11bi).
    app: ChatKind,
    /// The other app, while Settings asks whether to unpair for it.
    asking: Option<ChatKind>,
    /// The core, while paired.
    remote: Option<Remote>,
    bot: Option<Arc<dyn ChatApp>>,
    /// The threads, while pairing or paired.
    link: Option<link::Link>,
    /// `caffeinate`, while a tab is remote.
    awake: Option<Child>,
    dir: PathBuf,
    /// How far Telegram's clock is ahead of the Mac's (seconds).
    clock_offset: i64,
    events: link::Events,
    /// The running link's generation: events from an older one are dropped.
    link_gen: u64,
}

impl Global for Flying {}

impl Flying {
    /// The chat app in use (Settings' choice).
    pub(super) fn kind(&self) -> ChatKind {
        self.app
    }
}

/// Starts Flying fuxx in the bundled app: the token and pairing are read off the UI thread, and a paired fuxx polls.
pub fn start(cx: &mut App) {
    if !fuxx_ui::platform::native_notify::is_bundled() {
        return;
    }
    let Some(dir) = files::state_dir() else {
        return;
    };
    let (events, mut arriving) = unbounded();
    cx.set_global(Flying {
        state: PairingState::NoToken,
        note: None,
        busy: false,
        app: files::load_app(&dir),
        asking: None,
        remote: None,
        bot: None,
        link: None,
        awake: None,
        dir,
        clock_offset: 0,
        events,
        link_gen: 0,
    });
    cx.spawn(async move |cx| {
        while let Some((of, event)) = arriving.next().await {
            cx.update(|cx| host::on_event(of, event, cx));
        }
    })
    .detach();
    // The typing sign: once a second, each working remote tab's topic gets one when due (every 4 s).
    cx.spawn(async move |cx| {
        let started = Instant::now();
        loop {
            cx.background_executor().timer(TICK).await;
            let now_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
            cx.update(|cx| host::typing_tick(cx, now_ms));
        }
    })
    .detach();
    cx.on_app_quit(|cx| {
        host::quit(cx);
        async {}
    })
    .detach();
    host::load(cx);
}

/// Whether fuxx is paired with a group (so `/flying-fuxx` can turn a tab remote).
pub(crate) fn paired(cx: &App) -> bool {
    cx.try_global::<Flying>()
        .is_some_and(|f| f.remote.is_some())
}

/// The screenshot scenes' Flying fuxx: shown as `state`, with nothing running.
#[cfg(feature = "ui-shots")]
pub(crate) fn shown_as(state: PairingState, app: ChatKind, cx: &mut App) {
    let (events, _) = unbounded();
    cx.set_global(Flying {
        state,
        note: None,
        busy: false,
        app,
        asking: None,
        remote: None,
        bot: None,
        link: None,
        awake: None,
        dir: PathBuf::new(),
        clock_offset: 0,
        events,
        link_gen: 0,
    });
}

/// The screenshot scenes' check: the state and app Settings → Remote shows.
#[cfg(feature = "ui-shots")]
pub(crate) fn shown_state(cx: &mut App) -> (PairingState, ChatKind) {
    let f = cx.global::<Flying>();
    (f.state.clone(), f.kind())
}

/// Keeps the Mac from idle-sleeping while `on` (a tab is remote); lets it sleep again when not.
pub(crate) fn hold_awake(cx: &mut App, on: bool) {
    if !cx.has_global::<Flying>() {
        return;
    }
    let f = cx.global_mut::<Flying>();
    match (on, f.awake.as_mut()) {
        (true, None) => {
            let mut caffeinate = Command::new("/usr/bin/caffeinate");
            caffeinate.args(["-i", "-w", &std::process::id().to_string()]);
            f.awake = fuxx_base::proc::spawn_held(caffeinate);
        }
        (false, Some(held)) => {
            let _ = held.kill();
            let _ = held.wait();
            f.awake = None;
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests;
