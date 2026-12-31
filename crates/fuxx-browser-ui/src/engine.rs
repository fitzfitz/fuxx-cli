//! What fuxx drives a page through, whatever draws it (Browser 1, design 2026-12-10 §1): `webkit` is the engine built in,
//! `chromium` the one a plugin brings. How a page is shown in its tab is `crate::surface`'s. Must not: name an engine, or know who asked for the page.

use futures::channel::oneshot;
use serde_json::{Map, Value, json};

use fuxx_browser::device::Device;
use fuxx_browser::dialog::{Dialog, Reply};
use fuxx_browser::drive::Request;
use fuxx_browser::pick::PageRect;
use fuxx_wire::scripting::ApiError;

/// What a page answers later. It never times out by itself: the caller limits the wait (`web_answer::within`). A page
/// closed meanwhile answers `browser closed`.
pub type Answer<T> = oneshot::Receiver<Result<T, String>>;

/// What only Chromium can do, asked of a page on WebKit.
pub const NOT_ON_WEBKIT: &str = "not on WebKit: choose Chromium in Settings \u{2192} Browser";

fn not_on_webkit<T>() -> Answer<T> {
    let (tx, rx) = oneshot::channel();
    let _ = tx.send(Err(NOT_ON_WEBKIT.to_string()));
    rx
}

/// The error for a picture of a part of the page that isn't on screen.
pub(crate) const OFF_SCREEN: &str = "that part of the page isn't on screen";

/// Whose JavaScript a script runs beside. Both see the same page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum World {
    /// The page's own: its variables, and whatever it has replaced. Its answers are the page's word.
    Page,
    /// fuxx's: the page can neither see nor change what is there.
    Fuxx,
}

/// What a page tells whoever shows it.
#[derive(Clone, Debug, PartialEq)]
pub enum EngineEvent {
    /// The person clicked in it (they mean to type there).
    Clicked,
    /// A navigation started, arrived, finished or failed (its address, title and buttons may have changed).
    Changed,
    /// It asks something, or what it asked has been answered (`Engine::dialog`).
    Asked,
    /// fuxx's own script in it said this (`World::Fuxx`; the page can't).
    Said(Value),
}

/// What a browser shows. `url` and `title` are empty until there is a page with them; once
/// nothing is loading, `error` is `the page failed to load: <reason>` if the last navigation
/// failed (the engine's reason, or the address when a `load` never left the blank page).
#[derive(Debug, Clone, PartialEq)]
pub struct PageState {
    pub url: String,
    pub title: String,
    pub loading: bool,
    pub error: Option<String>,
}

/// A page and what can be done with it.
pub trait Engine {
    /// Go to `url` (already normalised to http or https). Returns at once; `state` tells when
    /// the page has loaded, or that it failed to.
    fn load(&self, url: &str);
    /// Go to `url`, a page on disk, and read it and what it uses afresh, even when it is the page already shown.
    fn show_again(&self, url: &str);
    /// Go back a page (nothing happens on the first page).
    fn back(&self);
    /// Go forward a page (nothing happens on the last one).
    fn forward(&self);
    /// Load the page again.
    fn reload(&self);
    /// Stop loading.
    fn stop(&self);

    /// What the page asks, if it does: until `reply` nothing runs in it, and no script or screenshot answers. Going
    /// somewhere else says No.
    fn dialog(&self) -> Option<Dialog>;
    /// Answer it (nothing asked: nothing happens).
    fn reply(&self, reply: Reply);

    /// Where the page is and whether it is still loading. Polled: once loading stops, `error`
    /// tells whether the last navigation failed (connection refused, unknown host and so on).
    fn state(&self) -> PageState;
    /// Whether the page can go back, and forward.
    fn can_go(&self) -> (bool, bool);
    /// The address the last `load` asked for (the address field shows it until a page comes).
    fn requested(&self) -> Option<String>;
    /// Whether it was made with `browser-keep-data` on, so it uses the saved data store.
    fn keeps_data(&self) -> bool;
    /// The page's zoom (1.0: actual size), kept for the run through every navigation.
    fn zoom(&self) -> f64;
    fn set_zoom(&self, zoom: f64);

    /// Run `js` in the page's world and answer with its value as JSON (`undefined` as `null`; what
    /// JSON can't hold, such as functions and DOM nodes, as `null` or `{}`), or what it threw as
    /// `the script failed: <error>`. It runs as one expression (on any page); when that doesn't
    /// parse, as statements through `eval`, which some pages' Content-Security-Policy forbids.
    fn eval(&self, js: &str) -> Answer<Value>;
    /// Run `body`, the body of an async function whose parameters are `args`' names, in `world`; what it returns once
    /// it is done, answered like `eval`. It runs exactly once, so a click can't happen twice.
    fn call(&self, world: World, body: &str, args: &Map<String, Value>) -> Answer<Value>;
    /// A PNG of `rect` of the page (none: all of it that is on screen), at its window's backing scale (2× on Retina),
    /// without what fuxx draws over it.
    fn screenshot(&self, rect: Option<PageRect>) -> Answer<Vec<u8>>;

    /// The page's requests that began or ended after number `after`, as the browser itself tells of them, and the number to
    /// ask from next. None: only the page's own recorder knows of them.
    fn requests(&self, _after: u64) -> Option<(u64, Vec<Request>)> {
        None
    }
    /// The request `number` of those in full (`fuxx_browser::drive::Exchange`).
    fn request(&self, _number: u64) -> Answer<Value> {
        not_on_webkit()
    }
    /// Show the page as on `device`; none: as large as its tab again. It answers which.
    fn device(&self, _device: Option<Device>) -> Answer<Value> {
        not_on_webkit()
    }
}

/// Once the page has stopped loading: its address and title, or why it failed to load.
pub fn settled(state: &PageState) -> Option<Result<Value, ApiError>> {
    if state.loading {
        return None;
    }
    Some(match &state.error {
        Some(error) => Err(ApiError::refused(error.clone())),
        None => Ok(json!({ "url": state.url, "title": state.title })),
    })
}

#[cfg(test)]
#[path = "engine_tests.rs"]
mod tests;
