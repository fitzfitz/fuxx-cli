//! Another program on fuxx's Chromium (Browser 3): `browser.cdp` tells an agent where a Playwright test can connect, and
//! each page that test opens gets a tab beside the one that was asked, to be watched: it takes no focus, isn't saved, and
//! goes with its page. Must not: open the door unasked, or drive a test's page.

use std::rc::Rc;
use std::time::Duration;

use futures::StreamExt;
use gpui::{App, Context, Window};
use objc2::MainThreadMarker;
use serde_json::json;

use fuxx_browser_ui::chromium::{Chromium, ChromiumPage, Guest};
use fuxx_browser_ui::engine::NOT_ON_WEBKIT;
use fuxx_browser_ui::state::{BrowserPlace, add_beside};
use fuxx_browser_ui::tab::{BrowserData, EngineBar, Getting};
use fuxx_ui::platform::web_answer::within;
use fuxx_wire::scripting::ApiError;
use fuxx_workspace::model::{Model, TabId};

use super::commands::{Answered, Caller};
use crate::workspace::Workspace;

/// How many of a test's pages have a tab at once; more are there, unseen.
const MOST: usize = 10;
/// How long Chrome may take to open its door.
const DOOR_LIMIT: Duration = Duration::from_secs(10);

/// Why there is no door: no tab of the agent's workspace is on Chromium. `has_tab`: it has one on WebKit.
fn no_chromium(bar: &EngineBar, has_tab: bool, caller: Caller) -> ApiError {
    if bar.looks {
        return ApiError::refused("Chromium isn't ready yet: try again in a moment");
    }
    if bar.in_use {
        return match has_tab {
            true => ApiError::refused(
                "this browser tab is on WebKit: open another, which is on Chromium (fuxx browser new-tab)",
            ),
            false => caller.no_browser(),
        };
    }
    match (&bar.shows, bar.says()) {
        (None | Some(Getting::Offer), _) | (_, None) => ApiError::refused(NOT_ON_WEBKIT),
        (_, Some((words, _))) => ApiError::refused(words),
    }
}

/// The tabs that show other programs' pages, with those.
fn guests(model: &Model) -> impl Iterator<Item = (TabId, &str)> {
    let tabs = model.workspaces().iter().flat_map(|w| model.tabs_of(w.id));
    tabs.filter_map(|tab| Some((tab, model.data_of::<BrowserData>(tab)?.guest.as_deref()?)))
}

/// A tab beside `beside` for the page a test opened as `target`; none when there are enough.
fn seats(model: &mut Model, beside: TabId, target: &str) -> Option<TabId> {
    let shown = guests(model).any(|(_, t)| t == target);
    if shown || guests(model).count() >= MOST {
        return None;
    }
    add_beside(model, beside, BrowserData::of_guest(target.to_string()))
}

impl Workspace {
    /// `browser.cdp`: the address of the Chromium the agent's workspace has a tab on.
    pub(super) fn browser_door(
        &mut self,
        caller: Caller,
        place: Option<BrowserPlace>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<Answered, ApiError> {
        let tabs = caller.browser_tabs(&self.model);
        let used = match place {
            Some(BrowserPlace::Reuse(tab)) => Some(tab),
            _ => None,
        };
        let mut order = used.into_iter().chain(tabs.iter().copied());
        let on = order.find_map(|tab| Some((tab, self.chromium_page(tab, cx)?)));
        let Some((tab, page)) = on else {
            let bar = cx.try_global::<EngineBar>().cloned().unwrap_or_default();
            return Err(no_chromium(&bar, !tabs.is_empty(), caller));
        };
        if page.chrome_is_gone() {
            return Err(ApiError::refused("Chromium stopped."));
        }
        let chromium = page.chromium().clone();
        self.browsers.set_door(tab, chromium.clone());
        self.hears_of_guests(&chromium, window, cx);
        let door = page.door();
        let executor = cx.background_executor().clone();
        Ok(Answered::Later(cx.spawn(async move |_, _| {
            let address = within(door, DOOR_LIMIT, &executor).await;
            let address = address.map_err(ApiError::refused)?;
            Ok(json!({ "address": address }))
        })))
    }

    /// Tabs come and go with the pages others have in `chromium`, from now on.
    fn hears_of_guests(
        &mut self,
        chromium: &Chromium,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(mut told) = chromium.guests() else {
            return;
        };
        cx.spawn_in(window, async move |this, cx| {
            while let Some(guest) = told.next().await {
                let heard = this.update_in(cx, |this, window, cx| match guest {
                    Guest::Came(target) => this.guest_comes(&target, window, cx),
                    Guest::Went(target) => this.guest_goes(&target, window, cx),
                });
                if heard.is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    fn guest_comes(&mut self, target: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some((asked, chromium)) = self.browsers.door().cloned() else {
            return;
        };
        // The tab that was asked may be closed by now: any other on that Chromium.
        let on_it = |tab: &TabId| {
            let page = self.chromium_page(*tab, cx);
            page.is_some_and(|page| page.is_on(&chromium))
        };
        let others = self.browser_views().map(|(tab, _)| tab);
        let beside = [asked].into_iter().chain(others).find(on_it);
        let seated = beside.and_then(|beside| seats(&mut self.model, beside, target));
        if seated.is_none() {
            return;
        }
        self.sync();
        self.make_missing_views(window, cx);
        cx.notify();
    }

    fn guest_goes(&mut self, target: &str, window: &mut Window, cx: &mut Context<Self>) {
        let tab = guests(&self.model).find(|(_, t)| *t == target);
        let Some((tab, _)) = tab else { return };
        if let Some(view) = self.browser_tab(tab) {
            view.read(cx).guest_went();
        }
        self.close_browser_tab(tab, window, cx);
    }

    /// The page a test opened as `target`, to show in a tab; none when it is gone already.
    pub(super) fn guest_page(&self, target: &str) -> Option<ChromiumPage> {
        let (_, chromium) = self.browsers.door()?;
        let mtm = MainThreadMarker::new().expect("GPUI's App lives on the main thread");
        ChromiumPage::of_guest(chromium.clone(), target, mtm)
    }

    /// Whether browser tab `tab` shows another program's page.
    pub(super) fn is_guest(&self, tab: TabId) -> bool {
        let data = self.model.data_of::<BrowserData>(tab);
        data.is_some_and(|data| data.guest.is_some())
    }

    fn chromium_page(&self, tab: TabId, cx: &App) -> Option<Rc<ChromiumPage>> {
        self.browser_tab(tab)?.read(cx).chromium_page()
    }
}

#[cfg(test)]
#[path = "guests_tests.rs"]
mod tests;
