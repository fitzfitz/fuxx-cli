//! When the bundled app checks by itself: soon after launch, then daily.

use super::news::{Again, read_again};
use super::{Why, check};
use crate::agent_settings::AgentSettings;
use gpui::App;
use std::time::Duration;

/// After fuxx's own check, so launch isn't crowded.
const FIRST_CHECK: Duration = Duration::from_secs(30);

/// Whether Settings → Agents → "Update agents automatically" is on.
pub(super) fn switched_on(cx: &App) -> bool {
    cx.try_global::<AgentSettings>().is_some_and(|a| a.updates)
}

/// Starts the daily check; from the app bundle only, never `cargo run`.
pub(crate) fn start(cx: &mut App) {
    if !fuxx_ui::platform::native_notify::is_bundled() {
        return;
    }
    let executor = cx.background_executor().clone();
    cx.spawn(async move |cx| {
        executor.timer(FIRST_CHECK).await;
        loop {
            cx.update(|cx| check(Why::Schedule, cx));
            executor.timer(crate::updater::EVERY).await;
            // Not at launch: the tabs that open read them.
            cx.update(|cx| read_again(Again::Daily, cx));
        }
    })
    .detach();
}
