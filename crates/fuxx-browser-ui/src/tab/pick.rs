//! A browser tab's picking (Browser 1): its button and ⇧⌘C start the picker in the page and end it; what it says reaches
//! the tab here. What is picked is looked up in your code at once (`source`); Ask waits a little for that and for its
//! picture, then whoever shows the tab is told (`BrowserTabEvent::Ask`).
//! Must not: know where Ask goes, only its words.

use std::path::PathBuf;
use std::time::Duration;

use futures::future::{self, Either};
use gpui::{BackgroundExecutor, Context, SharedString, Task, Window};
use serde_json::{Map, Value, json};

use alacritty_terminal::vte::ansi::Rgb;

use fuxx_browser::message::PagePart;
use fuxx_browser::pick::{self, Colors, Look, Picked, Said, Source};
use fuxx_ui::icons::Icon;
use fuxx_ui::platform::web_answer::within;
use fuxx_ui::theme::{ActiveTheme, UiColors};

use super::bar::BarButton;
use super::{BarState, BrowserTab, BrowserTabEvent, source};
use crate::engine::{Answer, World};

/// How long the picker may take to start before the button lets go again.
const START_LIMIT: Duration = Duration::from_secs(2);

/// How long Ask waits for the picture and for where the pick is in your code; then it goes without.
const ASK_LIMIT: Duration = Duration::from_secs(2);
/// How long looking for that may go on.
const LOOKUP_LIMIT: Duration = Duration::from_secs(20);

const TIP: &str = "Point or draw a box (⇧⌘C)";
const NO_AGENTS: &str = "Agent tabs can't run on this host";

/// The tab's picking.
#[derive(Default)]
pub(super) struct Picking {
    /// Whether the page is being picked from.
    on: bool,
    /// The Ask button's words; none: there is no one to ask here, and no picking.
    ask: Option<SharedString>,
    /// The folder your code is in; none: no file is named.
    folder: Option<PathBuf>,
    /// Where what is picked now is in your code, once found.
    lookup: Option<Task<Vec<Option<Source>>>>,
    /// Which start it was: an answer to an earlier one changes nothing.
    start: u64,
}

impl Picking {
    fn end(&mut self) {
        self.on = false;
        self.lookup = None;
    }
}

/// What `work` gives if it does before `limit`.
async fn before<T>(
    work: impl Future<Output = T> + Unpin,
    limit: Duration,
    ex: &BackgroundExecutor,
) -> Option<T> {
    match future::select(work, ex.timer(limit)).await {
        Either::Left((done, _)) => Some(done),
        Either::Right(_) => None,
    }
}

/// Whether the page went from `before` to another (or loads again): its picker went with it.
fn left(before: &BarState, after: &BarState) -> bool {
    after.loading && (!before.loading || before.url != after.url)
}

fn look(ask: &str, ui: &UiColors) -> Look {
    let channels = |c: Rgb| format!("{}, {}, {}", c.r, c.g, c.b);
    Look {
        ask: ask.to_string(),
        colors: Colors {
            accent: channels(ui.accent),
            on_accent: channels(ui.on_accent),
            panel: channels(ui.panel),
            hover: channels(ui.panel_hover),
            border: channels(ui.panel_border),
            text: channels(ui.text),
            dim: channels(ui.text_dim),
        },
    }
}

impl BrowserTab {
    /// Whether its page is being picked from.
    pub fn picking(&self) -> bool {
        self.picking.on
    }

    /// As if the page were being picked from (the UI screenshots).
    #[cfg(feature = "ui-shots")]
    pub fn show_picking(&mut self) {
        self.picking.on = true;
    }

    /// Who the button says Ask goes to (the UI screenshots).
    #[cfg(feature = "ui-shots")]
    pub fn asks(&self) -> Option<&SharedString> {
        self.picking.ask.as_ref()
    }

    /// Who Ask goes to, as its button says it (none: agent tabs can't run here), and the folder of your code.
    pub fn set_ask(
        &mut self,
        ask: Option<SharedString>,
        folder: Option<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        self.picking.folder = folder;
        if self.picking.ask == ask {
            return;
        }
        if self.picking.on {
            match &ask {
                Some(ask) => {
                    let args = Map::from_iter([("ask".to_string(), json!(ask.as_ref()))]);
                    self.tell_picker(pick::words_js(), &args);
                }
                None => self.stop_picking(cx),
            }
        }
        self.picking.ask = ask;
        cx.notify();
    }

    /// Whether there is a page to pick from, and someone to ask.
    fn can_pick(&self) -> bool {
        // The screenshots have no pages.
        (self.page().is_some() || cfg!(feature = "ui-shots"))
            && !self.shown.url.is_empty()
            && self.picking.ask.is_some()
    }

    /// The bar's button, or ⇧⌘C: start picking, or stop. From the address field, the field closes first.
    pub(super) fn toggle_pick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.picking.on {
            self.stop_picking(cx);
        } else if self.can_pick() {
            if self.editing.is_some() {
                self.stop_editing(cx);
            }
            self.focus.focus(window, cx);
            self.start_picking(cx);
        }
    }

    fn start_picking(&mut self, cx: &mut Context<Self>) {
        let (Some(page), Some(ask)) = (self.page(), &self.picking.ask) else {
            return;
        };
        let look = look(ask, &cx.theme().ui());
        let started = page.call(World::Fuxx, &pick::start_js(), &look.args());
        self.picking.on = true;
        self.picking.start += 1;
        // Esc and ⌘↵ are the page's to hear.
        self.wants_keyboard.set(true);
        cx.notify();
        let start = self.picking.start;
        cx.spawn(async move |this, cx| {
            let ex = cx.background_executor().clone();
            let Err(why) = within(started, START_LIMIT, &ex).await else {
                return;
            };
            eprintln!("[fuxx] browser: picking didn't start: {why}");
            // The tab may be gone.
            let _ = this.update(cx, |this, cx| {
                if this.picking.start == start {
                    this.stop_picking(cx);
                }
            });
        })
        .detach();
    }

    /// End it, in the page too.
    pub(super) fn stop_picking(&mut self, cx: &mut Context<Self>) {
        if self.picking.on {
            self.tell_picker(pick::stop_js(), &Map::new());
            self.picking.end();
            cx.notify();
        }
    }

    /// Run one of the picker's scripts, its answer unheard: a page that is gone has no picker either.
    fn tell_picker(&self, body: &str, args: &Map<String, Value>) {
        if let Some(page) = self.page() {
            drop(page.call(World::Fuxx, body, args));
        }
    }

    /// The bar goes from what it shows to `next`: a page that left took its picker along.
    pub(super) fn picking_follows(&mut self, next: &BarState) {
        if left(&self.shown, next) {
            self.picking.end();
        }
    }

    /// The page's picker said something.
    pub(super) fn on_said(&mut self, said: &Value, cx: &mut Context<Self>) {
        // What a page left behind says late isn't about the page there is now.
        if !self.picking.on {
            return;
        }
        match pick::parse(said) {
            Some(Said::Stopped) => {
                self.picking.end();
                cx.notify();
            }
            Some(Said::Selected(_)) => self.look_up(cx),
            Some(Said::Cleared) => self.picking.lookup = None,
            Some(Said::Ask(picked)) => self.ask(picked, cx),
            Some(Said::Comment(_)) => {}
            None => eprintln!("[fuxx] browser: the picker said something it doesn't say"),
        }
    }

    /// Look for what is picked now in your code, and say in the page where it is once found.
    fn look_up(&mut self, cx: &mut Context<Self>) {
        let folder = self.picking.folder.clone();
        self.picking.lookup = Some(cx.spawn(async move |this, cx| {
            let ex = cx.background_executor().clone();
            let app = cx.clone();
            let call = |world, body: &str, args: &Map<String, Value>| {
                this.read_with(&app, |tab, _| Some(tab.page()?.call(world, body, args)))
                    .ok()
                    .flatten()
            };
            let find = Box::pin(source::find(call, folder, &ex));
            let found = before(find, LOOKUP_LIMIT, &ex).await.unwrap_or_default();
            if let [Some(only)] = &found[..] {
                let args = Map::from_iter([("where".to_string(), json!(only.short()))]);
                // The tab may be gone.
                let _ = this.read_with(cx, |tab, _| tab.tell_picker(pick::where_js(), &args));
            }
            found
        }));
    }

    /// Ask was pressed: the picking ends, and the pick goes out with its picture and where it is in your code, as much of
    /// it as is there in `ASK_LIMIT`. (The picker hid itself before it said so: it isn't in the picture.)
    fn ask(&mut self, picked: Picked, cx: &mut Context<Self>) {
        let shot = self
            .page()
            .map(|page| page.screenshot(Some(picked.target.rect())));
        let lookup = self.picking.lookup.take();
        self.stop_picking(cx);
        self.send_out(picked, shot, lookup, cx);
    }

    fn send_out(
        &self,
        mut picked: Picked,
        shot: Option<Answer<Vec<u8>>>,
        lookup: Option<Task<Vec<Option<Source>>>>,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |this, cx| {
            let ex = cx.background_executor().clone();
            let png = async {
                match within(shot?, ASK_LIMIT, &ex).await {
                    Ok(png) => Some(png),
                    Err(why) => {
                        eprintln!("[fuxx] browser: no picture of what was picked: {why}");
                        None
                    }
                }
            };
            let sources = async { before(lookup?, ASK_LIMIT, &ex).await };
            let (png, sources) = future::join(png, sources).await;
            picked.set_sources(sources.unwrap_or_default());
            let part = PagePart::new(&picked, png);
            // The tab may be gone.
            let _ = this.update(cx, |_, cx| cx.emit(BrowserTabEvent::Ask(part)));
        })
        .detach();
    }

    /// The bar's button for it.
    pub(super) fn pick_button(&self) -> BarButton {
        BarButton {
            id: "browser-pick",
            kind: Icon::PointAt,
            tip: if self.picking.ask.is_some() {
                TIP
            } else {
                NO_AGENTS
            },
            enabled: self.can_pick(),
            on: self.picking.on,
        }
    }
}

#[cfg(test)]
#[path = "pick_tests.rs"]
mod tests;
