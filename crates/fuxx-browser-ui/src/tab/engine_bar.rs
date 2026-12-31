//! The bar about the browser's engine (Browser 3, design 2026-12-10 §6): fuxx's one offer of Chromium, how far its
//! download is, why it didn't finish. There is one for all of fuxx ([`EngineBar`]): every tab draws the same, above a page
//! that stays usable, and so does Settings. Only a tab whose own Chromium stopped says so by itself.
//! Must not: decide what a button does but Reload; the app does (`BrowserTabEvent::Engine`).

use gpui::{
    AnyElement, App, ClickEvent, Context, Div, Global, Window, div, prelude::*, px, relative,
};

use fuxx_browser::getting::{Failed, part};
use fuxx_ui::components::figures::tabular;
use fuxx_ui::theme::{UiColors, hsla};

use super::strip::{WORDS_W, choice, strip_row};
use super::{BrowserTab, BrowserTabEvent};
use crate::chromium::{Chromium, ChromiumPage};
use crate::engine::Engine;

const METER_W: f32 = 140.0;
const METER_H: f32 = 4.0;

/// Where getting Chromium is.
#[derive(Clone, Debug, PartialEq)]
pub enum Getting {
    /// It was never asked for or turned down.
    Offer,
    /// Its plugin is on its way, or a Chrome is looked for.
    Plugin,
    /// A Chrome is.
    Chrome {
        at: u64,
        of: u64,
    },
    /// Why, as the plugins say it.
    PluginFailed(String),
    ChromeFailed(Failed),
    /// It is chosen, and isn't there.
    NotYet,
    /// The Chrome of this tab is gone.
    Stopped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Enable,
    KeepWebKit,
    Cancel,
    TryAgain,
    Download,
    Reload,
}

impl Button {
    pub fn label(self) -> &'static str {
        match self {
            Button::Enable => "Enable Chromium",
            Button::KeepWebKit => "Keep WebKit",
            Button::Cancel => "Cancel",
            Button::TryAgain => "Try again",
            Button::Download => "Download",
            Button::Reload => "Reload",
        }
    }

    fn id(self) -> &'static str {
        match self {
            Button::Enable => "engine-enable",
            Button::KeepWebKit => "engine-keep",
            Button::Cancel => "engine-cancel",
            Button::TryAgain => "engine-again",
            Button::Download => "engine-download",
            Button::Reload => "engine-reload",
        }
    }

    /// It gets on with Chromium.
    fn is_main(self) -> bool {
        !matches!(self, Button::KeepWebKit | Button::Cancel)
    }
}

/// What is said of it, and what can be done.
fn line(getting: &Getting) -> (String, &'static [Button]) {
    use Button::*;
    const DOWNLOADING: &str = "Downloading Chromium\u{2026}";
    const FAILED: &str = "Chromium didn't download:";
    const AGAIN: &[Button] = &[TryAgain, KeepWebKit];
    match getting {
        Getting::Offer => (
            "Chromium: a better browser, and Playwright tests in fuxx.".to_string(),
            &[Enable, KeepWebKit],
        ),
        Getting::Plugin => (DOWNLOADING.to_string(), &[Cancel]),
        Getting::Chrome { at, of } => (format!("{DOWNLOADING} {}", part(*at, *of)), &[Cancel]),
        Getting::PluginFailed(why) => (format!("{FAILED} {why}"), AGAIN),
        Getting::ChromeFailed(failed) => (format!("{FAILED} {}.", failed.why()), AGAIN),
        Getting::NotYet => (
            "Chromium isn't downloaded yet.".to_string(),
            &[Download, KeepWebKit],
        ),
        Getting::Stopped => ("Chromium stopped.".to_string(), &[Reload]),
    }
}

/// What fuxx says of Chromium now, the same everywhere. The app sets it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EngineBar {
    pub shows: Option<Getting>,
    /// Tabs are on Chromium already: what is on its way is an update, or another browser.
    pub in_use: bool,
    /// Whether there is a Chrome is being found out: a new tab waits for that, and gets its page then.
    pub looks: bool,
}

impl Global for EngineBar {}

impl EngineBar {
    pub fn says(&self) -> Option<(String, Vec<Button>)> {
        let (words, buttons) = line(self.shows.as_ref()?);
        let stays = |b: &Button| match b {
            Button::KeepWebKit if self.in_use => Button::Cancel,
            b => *b,
        };
        Some((words, buttons.iter().map(stays).collect()))
    }

    /// How much of it is here, from 0 to 1.
    fn done(&self) -> Option<f32> {
        match self.shows {
            Some(Getting::Chrome { at, of }) if of > 0 => Some((at as f32 / of as f32).min(1.0)),
            _ => None,
        }
    }
}

/// `row` with the line `says`, its buttons at the right, or under it where there is no room beside it.
fn engine_line(
    row: Div,
    (words, buttons): (String, Vec<Button>),
    done: Option<f32>,
    ui: UiColors,
    press: impl Fn(Button, &mut Window, &mut App) + Clone + 'static,
) -> Div {
    let meter = done.map(|done| {
        div()
            .flex_none()
            .w(px(METER_W))
            .h(px(METER_H))
            .rounded(px(METER_H / 2.0))
            .bg(hsla(ui.divider))
            .child(
                div()
                    .h_full()
                    .w(relative(done))
                    .rounded(px(METER_H / 2.0))
                    .bg(hsla(ui.accent)),
            )
    });
    let buttons = buttons.into_iter().map(|button| {
        let press = press.clone();
        choice(button.id(), button.label(), button.is_main(), ui)
            .on_click(move |_: &ClickEvent, window, cx| press(button, window, cx))
    });
    row.child(
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(12.0))
            .gap_y(px(6.0))
            .flex_grow(1.0)
            .flex_basis(px(WORDS_W))
            .min_w(px(0.0))
            .font_features(tabular())
            .child(div().min_w(px(0.0)).child(words))
            .children(meter),
    )
    .child(
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(9.0))
            .ml_auto()
            .children(buttons),
    )
}

/// The same for Settings: what fuxx says of Chromium in `row`, unless it is only the offer (the Engine row is that there).
pub fn engine_line_in_settings(
    row: Div,
    ui: UiColors,
    cx: &App,
    press: impl Fn(Button, &mut Window, &mut App) + Clone + 'static,
) -> Option<Div> {
    let bar = cx.try_global::<EngineBar>()?;
    if bar.shows == Some(Getting::Offer) {
        return None;
    }
    Some(engine_line(row, bar.says()?, bar.done(), ui, press))
}

impl BrowserTab {
    /// What this tab's bar says: its own Chromium stopped, or what fuxx says everywhere.
    pub fn engine_says(&self, cx: &App) -> Option<(String, Vec<Button>)> {
        if self.chromium_stopped() {
            let (words, buttons) = line(&Getting::Stopped);
            return Some((words, buttons.to_vec()));
        }
        cx.try_global::<EngineBar>()?.says()
    }

    fn chromium_stopped(&self) -> bool {
        let page = self.surface.clone().and_then(|s| s.drawn());
        page.is_some_and(|page| page.chrome_is_gone())
    }

    pub(super) fn engine_bar(&self, ui: UiColors, cx: &mut Context<Self>) -> Option<AnyElement> {
        let says = self.engine_says(cx)?;
        let done = (!self.chromium_stopped())
            .then(|| cx.try_global::<EngineBar>()?.done())
            .flatten();
        let this = cx.weak_entity();
        let press = move |button, _: &mut Window, cx: &mut App| {
            let pressed = this.update(cx, |this, cx| match button {
                Button::Reload => this.reload(true, cx),
                button => cx.emit(BrowserTabEvent::Engine(button)),
            });
            // A tab that just closed has nothing to press.
            let _ = pressed;
        };
        Some(engine_line(strip_row(ui), says, done, ui, press).into_any_element())
    }

    /// The page again: in a new Chrome when its own stopped, or on the engine tabs get now if that isn't this one.
    pub fn reload(&mut self, by_person: bool, cx: &mut Context<Self>) {
        if !self.leaves_a_gone_chrome(cx) {
            self.go(|page| page.reload(), by_person, cx);
            return;
        }
        match self.shown.url.clone() {
            url if url.is_empty() => self.ensure_page(cx),
            url => self.load(&url, by_person, cx),
        }
        cx.notify();
    }

    /// Have the page go to `url`; one that isn't there yet, or whose Chrome is no more, is made for it.
    pub(super) fn goes(&mut self, url: &str, how: fn(&dyn Engine, &str), cx: &mut Context<Self>) {
        self.leaves_a_gone_chrome(cx);
        match self.page() {
            Some(page) => how(page, url),
            None => {
                self.pending = Some(url.to_string());
                self.ensure_page(cx);
            }
        }
    }

    /// Let go of a page whose Chrome is gone and isn't what tabs get now (its plugin was uninstalled, WebKit was chosen):
    /// it can't come back there. `ensure_page` makes the next one. Whether it did.
    fn leaves_a_gone_chrome(&mut self, cx: &App) -> bool {
        let page = self.surface.clone().and_then(|s| s.drawn());
        let now = cx.try_global::<Chromium>();
        let stays =
            |page: &ChromiumPage| !page.chrome_is_gone() || now.is_some_and(|now| page.is_on(now));
        if page.is_none_or(|page| stays(&page)) {
            return false;
        }
        if let Some(gone) = self.surface.take() {
            gone.remove();
        }
        self.view = None;
        true
    }
}

#[cfg(test)]
#[path = "engine_bar_tests.rs"]
mod tests;
