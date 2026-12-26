//! The usage ping (M11bg, design 2026-12-10, layer 2): a bundled fuxx records each UTC day it is open and, on the
//! updater's timing, sends the days waiting (at most 30) with its version, macOS's and a random id. Nothing is
//! sent before you've seen the notice, and nothing while the switch is off. `host` (the state file, curl),
//! `schedule` (the record and send ticks), `notice` (the one-time notice, "Show what's sent"), `prefs_row` (its
//! Settings button). Must not: send anything but `fuxx_ping::PingBody`; run outside the
//! bundled app (never `cargo run`, tests or the screenshot scenes).

use std::time::Duration;

use gpui::App;

mod host;
mod notice;
mod prefs_row;
mod schedule;
mod settings;

pub use prefs_row::show_button;
pub use settings::{USAGE_PING, UsagePingSettings};

/// The first record soon after launch, then hourly (so a Mac left open past midnight records the new day).
const RECORD_FIRST: Duration = Duration::from_secs(5);
const RECORD_EVERY: Duration = Duration::from_secs(60 * 60);

/// Starts the record and send timers; all file and network work on the background executor.
pub fn start(cx: &mut App) {
    if !fuxx_ui::platform::native_notify::is_bundled() {
        return;
    }
    let Some(dir) = host::state_dir() else {
        return;
    };
    let executor = cx.background_executor().clone();
    let (record_dir, timers) = (dir.clone(), executor.clone());
    // Off records nothing: the switch is read on the main thread before each record, as before each send.
    cx.spawn(async move |cx| {
        timers.timer(RECORD_FIRST).await;
        loop {
            let on = cx.update(switch_on);
            let tick_dir = record_dir.clone();
            timers
                .spawn(async move { schedule::tick_record(&tick_dir, on, schedule::today()) })
                .await;
            timers.timer(RECORD_EVERY).await;
        }
    })
    .detach();
    // The switch is read on the main thread each time (turning it off in Settings stops the next send); the
    // notice, when still due, shows after a send tick, so the first ping goes a tick after you've seen it.
    cx.spawn(async move |cx| {
        executor.timer(crate::updater::FIRST_CHECK).await;
        loop {
            let on = cx.update(switch_on);
            let tick_dir = dir.clone();
            let notice = executor
                .spawn(async move {
                    schedule::tick_send(&tick_dir, on, schedule::today(), host::send);
                    on && host::notice_due(&tick_dir)
                })
                .await;
            if notice {
                let notice_dir = dir.clone();
                cx.update(|cx| notice::show_notice(notice_dir, cx));
            }
            executor.timer(crate::updater::EVERY).await;
        }
    })
    .detach();
}

/// Whether the switch (Settings › General › Usage ping) is on.
fn switch_on(cx: &mut App) -> bool {
    cx.try_global::<crate::usage_ping::UsagePingSettings>()
        .is_some_and(|a| a.on)
}

/// The switch went off (Settings): the days waiting are forgotten now, off the UI thread.
pub fn forget_days(cx: &App) {
    if let Some(dir) = host::state_dir() {
        cx.background_executor()
            .spawn(async move { host::forget_days(&dir) })
            .detach();
    }
}

#[cfg(test)]
mod tests;
