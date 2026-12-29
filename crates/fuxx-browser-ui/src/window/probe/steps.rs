//! What every step of the self-test uses: run a script and wait, within the self-test's limits.

use fuxx_ui::platform::web_answer::within;
use std::fmt::Debug;
use std::time::{Duration, Instant};

use gpui::BackgroundExecutor;
use objc2::rc::Retained;
use objc2_web_kit::WKWebsiteDataStore;
use serde_json::Value;

use crate::engine::{Engine, PageState, World};
use crate::window::Browser;
use fuxx_browser::drive::{self, Ref, Script};
use fuxx_browser::scripts::Snapshot;

/// How often the probe looks at the page while it waits for something.
pub(super) const LOAD_POLL: Duration = Duration::from_millis(50);
/// How long the probe waits for a page to settle.
pub(super) const SETTLE_LIMIT: Duration = Duration::from_secs(5);
/// How long the probe lets a script or screenshot take (its own limit, as callers apply one).
pub(super) const PROBE_ANSWER_LIMIT: Duration = Duration::from_secs(2);
/// `Err` naming `what` and showing `got` unless `ok`.
pub(super) fn check(ok: bool, what: &str, got: &impl Debug) -> Result<(), String> {
    if ok {
        Ok(())
    } else {
        Err(format!("{what}: got {got:?}"))
    }
}

/// The data store `b`'s web view was made with.
pub(super) fn store_of(b: &Browser) -> Retained<WKWebsiteDataStore> {
    // SAFETY: main thread (a `Browser` never leaves it); plain property reads.
    unsafe { b.page.view.configuration().websiteDataStore() }
}

/// `js`'s value once `done` says so (polled), within the settle limit.
pub(super) async fn settle_value(
    b: &Browser,
    ex: &BackgroundExecutor,
    js: &str,
    done: impl Fn(&Value) -> bool,
) -> Result<Value, String> {
    let deadline = Instant::now() + SETTLE_LIMIT;
    loop {
        let value = ask(b, ex, js).await?;
        if done(&value) {
            return Ok(value);
        }
        if Instant::now() > deadline {
            return Err(format!("{js}: still {value}"));
        }
        ex.timer(LOAD_POLL).await;
    }
}

/// `js`'s value within the probe's limit.
pub(super) async fn ask(b: &Browser, ex: &BackgroundExecutor, js: &str) -> Result<Value, String> {
    within(b.eval(js), PROBE_ANSWER_LIMIT, ex).await
}

/// One of fuxx's own page scripts' value within the probe's limit.
pub(super) async fn run(
    b: &Browser,
    ex: &BackgroundExecutor,
    script: &Script,
) -> Result<Value, String> {
    let answer = b.page.call(World::Fuxx, &script.body, &script.args);
    within(answer, PROBE_ANSWER_LIMIT, ex).await
}

/// The page's snapshot.
pub(super) async fn take_snapshot(
    b: &Browser,
    ex: &BackgroundExecutor,
) -> Result<Snapshot, String> {
    let value = run(b, ex, &drive::outline()).await?;
    serde_json::from_value(value).map_err(|e| format!("the snapshot didn't parse: {e}"))
}

/// The window title once it is no longer `before` and has stayed put for a moment (so a second
/// change would show).
pub(super) async fn settled_title(
    b: &Browser,
    ex: &BackgroundExecutor,
    before: &str,
) -> Result<String, String> {
    settle(b, ex, |s| s.title != before).await?;
    ex.timer(Duration::from_millis(300)).await;
    Ok(b.state().title)
}

/// The ref of the control with this role and name.
pub(super) fn find_ref(snapshot: &Snapshot, role: &str, name: &str) -> Result<Ref, String> {
    snapshot
        .nodes
        .iter()
        .find(|n| n.role == role && n.name == name)
        .and_then(|n| n.r#ref.as_deref())
        .ok_or_else(|| format!("no {role} {name:?} in {snapshot:?}"))?
        .parse()
}

/// The browser's state once `done` holds (polled), or an error after `SETTLE_LIMIT`.
pub(super) async fn settle(
    b: &Browser,
    ex: &BackgroundExecutor,
    done: impl Fn(&PageState) -> bool,
) -> Result<PageState, String> {
    let deadline = Instant::now() + SETTLE_LIMIT;
    loop {
        let state = b.state();
        if done(&state) {
            return Ok(state);
        }
        check(Instant::now() < deadline, "the page never settled", &state)?;
        ex.timer(LOAD_POLL).await;
    }
}
