//! The usage ping (M11bg, design 2026-12-10, layer 2): a bundled fuxx records each UTC day it is open and, on the
//! updater's timing, sends the days waiting (at most 30) with its version, macOS's and a random id. Nothing is
//! sent before you've seen the notice, and nothing while the switch is off. `host` (the state file, curl),
//! `schedule` (the record and send ticks). Must not: send anything but `fuxx_ping::PingBody`; run outside the
//! bundled app (never `cargo run`, tests or the screenshot scenes).

use std::time::Duration;

use gpui::App;

mod host;
mod schedule;

/// The first record soon after launch, then hourly (so a Mac left open past midnight records the new day).
const RECORD_FIRST: Duration = Duration::from_secs(5);
const RECORD_EVERY: Duration = Duration::from_secs(60 * 60);

/// Starts the record and send timers; all file and network work on the background executor.
pub fn start(cx: &mut App) {
    if !crate::native_notify::is_bundled() {
        return;
    }
    let Some(dir) = host::state_dir() else {
        return;
    };
    let executor = cx.background_executor().clone();
    let (record_dir, timers) = (dir.clone(), executor.clone());
    executor
        .spawn(async move {
            timers.timer(RECORD_FIRST).await;
            loop {
                schedule::tick_record(&record_dir, schedule::today());
                timers.timer(RECORD_EVERY).await;
            }
        })
        .detach();
    let timers = executor.clone();
    executor
        .spawn(async move {
            timers.timer(crate::updater::FIRST_CHECK).await;
            loop {
                // The switch arrives in Task 3; until then nothing is sent anyway (no notice has been shown).
                schedule::tick_send(&dir, true, schedule::today(), host::send);
                timers.timer(crate::updater::EVERY).await;
            }
        })
        .detach();
}

#[cfg(test)]
mod tests;
