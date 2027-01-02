//! A browser tab (M11b): a GPUI bar over its page — back, forward, reload / stop and a rounded
//! address field (with "Show address bar" off, the page's title in its place) — and the page
//! itself, a native web view placed over the rest of the tab every frame (`crate::webkit`).
//!
//! Typing in the field opens suggestions under it: visited pages (`crate::history`, kept only
//! with "Keep history and data" on), then "Search Google for “…”". They are one of fuxx's
//! overlays: the page hides while they are open. Enter opens the chosen row, else what was typed
//! (an address by the http/https rule, or a search), and the page takes the keyboard.
//!
//! While the tab has fuxx's focus (its page has the keyboard, or the tab or its field has it),
//! ⌘R, ⌘[ / ⌘] and ⌘= / ⌘- / ⌘0 are the page's (`page_bindings`): reload, back / forward, and
//! its zoom (`zoomed`, kept by the web view for the run). Everywhere else they stay fuxx's.
//!
//! `bar` draws the bar, `suggest` the rows under the field, `pick` points at parts of the page and `source` finds them
//! in your code, `comments` keeps what you write on them, `strip` asks what the page asks, `driven` says which agent uses it, `engine_bar` what is said of Chromium, `guest` is another program's page, `zoom` is the page's zoom steps, `data` what the layout
//! keeps of the tab. Must not: know the workspace; it is told by `BrowserTabEvent`.

use fuxx_ui::theme::ActiveTheme;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use futures::StreamExt;
use futures::channel::mpsc::{self, UnboundedSender};
use gpui::{
    App, Bounds, Context, Entity, EventEmitter, FocusHandle, Focusable, KeyBinding, Pixels, Point,
    Subscription, Task, Window, actions, canvas, div, prelude::*, px,
};
use objc2::MainThreadMarker;

use crate::chromium::{Chromium, ChromiumPage, PageView};
use crate::engine::{Engine, EngineEvent};
use crate::history::{self, BrowserHistory, enter_target};
use crate::settings::BrowserSettings;
use crate::showing::{Showing, page_hidden};
use crate::surface::Surface;
use crate::webkit::{NativeWindow, Page, PaneWebView};
use fuxx_browser::message::PagePart;
use fuxx_ui::components::name_input::{NameInput, NameInputEvent};
use fuxx_ui::theme::hsla;
use fuxx_workspace::model::TabId;

mod bar;
mod comments;
mod data;
mod drawn;
mod driven;
mod engine_bar;
mod guest;
mod pick;
mod source;
mod strip;
mod suggest;
mod zoom;

pub use comments::{PageSend, SendTo};
#[cfg(any(test, feature = "test-support"))]
pub use data::saved;
pub use data::{BROWSER_TITLE, BrowserData, browser_of, follow_page, is_browser};
pub use driven::{Agent, MARK, Read};
pub use engine_bar::{Button, EngineBar, Getting, engine_line_in_settings};
pub use pick::Asks;
pub use source::find as find_source;
pub use suggest::Suggestion;
pub use zoom::{Zoom, zoomed};

// Bound in main.rs: ⌘L in a browser tab; ↑ / ↓ in its address field.
actions!(browser_tab, [FocusAddress, SuggestPrev, SuggestNext]);

// A browser tab's page keys (`page_bindings`): reload, back, forward, the page's zoom, and point or draw a box.
actions!(
    browser_tab,
    [
        Reload, GoBack, GoForward, ZoomIn, ZoomOut, ResetZoom, PointAt
    ]
);

/// A browser tab's title: the page's, else its address's host, else "New tab".
pub(crate) fn browser_tab_title(url: &str, title: &str) -> String {
    let title = title.trim();
    if !title.is_empty() {
        return title.to_string();
    }
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if host.is_empty() || url.starts_with("about:") {
        BROWSER_TITLE.to_string()
    } else {
        host.to_string()
    }
}

/// While a browser tab has fuxx's focus (its page has the keyboard, or the tab, or its address
/// field): ⌘R, ⌘[ / ⌘], ⌘= (and ⌘+) / ⌘- / ⌘0 act on its page. Elsewhere they are fuxx's
/// (rename, previous / next pane, the terminal font size).
///
/// They are bound for the tab and again for the field's box: GPUI runs the binding found in the
/// deepest key context first, and the box's (`NameInput`) is deeper than the tab's, as deep as a
/// context-free binding of fuxx's. Bound after those (`main`), so they win the tie.
pub fn page_bindings() -> Vec<KeyBinding> {
    ["BrowserTab", "BrowserTab > NameInput"]
        .into_iter()
        .flat_map(|context| {
            let context = Some(context);
            [
                KeyBinding::new("cmd-r", Reload, context),
                KeyBinding::new("cmd-[", GoBack, context),
                KeyBinding::new("cmd-]", GoForward, context),
                KeyBinding::new("cmd-=", ZoomIn, context),
                KeyBinding::new("cmd-+", ZoomIn, context),
                KeyBinding::new("cmd--", ZoomOut, context),
                KeyBinding::new("cmd-0", ResetZoom, context),
                KeyBinding::new("cmd-shift-c", PointAt, context),
            ]
        })
        .collect()
}

/// What the bar shows of the page.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BarState {
    /// The page's address (or, before a page comes, the one asked for).
    pub url: String,
    pub title: String,
    pub loading: bool,
    pub can_back: bool,
    pub can_forward: bool,
}

pub enum BrowserTabEvent {
    /// The person clicked in the page, there in the window: its tab takes the focus, and the page the keyboard.
    Clicked(Option<Point<Pixels>>),
    /// The page's address or title changed (the tab's title, its saved address, the visited
    /// list), or it started or stopped loading.
    Changed,
    /// Ask was pressed with this picked in the page.
    Ask(PagePart),
    /// Send these comments; the tab hears back by `sent` or `not_sent`.
    Send(PageSend),
    /// A button of fuxx's bar about Chromium (`EngineBar`).
    Engine(Button),
}

/// The address field while it is being typed in.
struct Editing {
    input: Entity<NameInput>,
    /// Changed since the field opened: suggestions show only then.
    typed: bool,
    /// The row chosen with ↑ / ↓; none: Enter opens what is typed.
    chosen: Option<usize>,
    /// Why the last Enter couldn't open what was typed.
    error: Option<String>,
    _events: Subscription,
    _changes: Subscription,
}

pub struct BrowserTab {
    pub tab: TabId,
    focus: FocusHandle,
    /// The page; none until fuxx's window is known (and never in the UI screenshots).
    surface: Option<Rc<dyn Surface>>,
    /// To load once the page exists.
    pending: Option<String>,
    /// To show again once the comment being written is done with.
    again: Option<String>,
    /// Made with "Keep history and data" on: the saved data store, and visits are recorded.
    keep_data: bool,
    shown: BarState,
    editing: Option<Editing>,
    /// Whether the page may show this frame: the workspace sets it each frame.
    showing: Rc<Cell<Showing>>,
    /// What draws the page, if GPUI does.
    view: Option<Entity<PageView>>,
    /// Give the page the keyboard as soon as it shows (a navigation the person started).
    wants_keyboard: Rc<Cell<bool>>,
    /// The field's bounds as last drawn: the suggestions open under it.
    field_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// When it was last the focused tab, or an agent's: an agent's open reuses the workspace's
    /// most recent one.
    last_used: Cell<u64>,
    /// When it opened (the ⌘P list's age for a workspace of browser tabs only).
    since: Instant,
    /// Pointing at a part of the page, or drawing a box over it.
    picking: pick::Picking,
    /// The comments on its pages.
    notes: comments::Notes,
    heard: driven::Heard,
    /// Who uses the page.
    driven: driven::Driven,
    /// What its page asks.
    strip: strip::Strip,
    /// The page's address last recorded as a visit.
    recorded: Option<String>,
    events: UnboundedSender<EngineEvent>,
    _events: Task<()>,
}

impl EventEmitter<BrowserTabEvent> for BrowserTab {}

impl Focusable for BrowserTab {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl BrowserTab {
    /// A browser tab for `tab` that opens `url` (none: a blank page), its page on the data store
    /// `keep_data` picks.
    pub fn new(tab: TabId, url: Option<String>, keep_data: bool, cx: &mut Context<Self>) -> Self {
        let mut this = Self::without_page(tab, url, keep_data, cx);
        this.ensure_page(cx);
        this
    }

    fn without_page(
        tab: TabId,
        url: Option<String>,
        keep_data: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let (events, mut rx) = mpsc::unbounded::<EngineEvent>();
        let task = cx.spawn(async move |this, cx| {
            while let Some(event) = rx.next().await {
                if this
                    .update(cx, |this, cx| this.on_page_event(event, cx))
                    .is_err()
                {
                    break;
                }
            }
        });
        Self {
            tab,
            focus: cx.focus_handle(),
            surface: None,
            shown: BarState {
                url: url.clone().unwrap_or_default(),
                ..BarState::default()
            },
            pending: url,
            again: None,
            keep_data,
            editing: None,
            showing: Rc::new(Cell::new(Showing::default())),
            view: None,
            wants_keyboard: Rc::new(Cell::new(false)),
            field_bounds: Rc::new(Cell::new(None)),
            last_used: Cell::new(0),
            since: Instant::now(),
            picking: pick::Picking::default(),
            notes: comments::Notes::default(),
            heard: driven::Heard::default(),
            driven: driven::Driven::default(),
            strip: strip::Strip::new(cx.focus_handle()),
            recorded: None,
            events,
            _events: task,
        }
    }

    /// Make the page, on Chromium when there is one (`Chromium`; not while that is being found out), else once fuxx's window is known (at once, or on a later
    /// frame), and load what was asked for meanwhile.
    pub fn ensure_page(&mut self, cx: &mut App) {
        if self.surface.is_some() {
            return;
        }
        if cx.try_global::<EngineBar>().is_some_and(|bar| bar.looks) {
            return;
        }
        let on_main = || MainThreadMarker::new().expect("GPUI's App lives on the main thread");
        let chromium = cx.try_global::<Chromium>().cloned();
        let surface: Rc<dyn Surface> = match (chromium, cx.try_global::<NativeWindow>()) {
            (Some(chromium), _) => {
                let page = ChromiumPage::new(chromium, self.keep_data, on_main());
                page.listen(self.events.clone());
                Rc::new(page)
            }
            (None, Some(native)) => {
                let web = PaneWebView::new(self.keep_data, on_main());
                web.attach(&native.content, &native.gpui);
                web.route_events_to(&native.gpui);
                web.listen(self.events.clone());
                web.follow_appearance();
                Rc::new(web)
            }
            (None, None) => return,
        };
        if let Some(url) = self.pending.take() {
            surface.page().load(&url);
        }
        self.surface = Some(surface);
    }

    /// The page takes macOS's light or dark (its `prefers-color-scheme`), as it is now.
    pub fn follow_appearance(&self) {
        if let Some(surface) = &self.surface {
            surface.follow_appearance();
        }
    }

    /// The page, once made.
    pub fn page(&self) -> Option<&dyn Engine> {
        Some(self.surface.as_deref()?.page())
    }

    /// The page as it is placed and pressed (the self-test does both).
    pub fn surface(&self) -> Option<Rc<dyn Surface>> {
        self.surface.clone()
    }

    /// Whether it was made with "Keep history and data" on.
    pub fn keeps_data(&self) -> bool {
        self.keep_data
    }

    /// Whether the page may show this frame, as the workspace has it now.
    pub fn set_showing(&self, showing: Showing) {
        self.showing.set(showing);
    }

    pub fn showing(&self) -> Showing {
        self.showing.get()
    }

    /// When it was last used (`mark_used`; 0: never): higher is more recent.
    pub fn last_used(&self) -> u64 {
        self.last_used.get()
    }

    pub fn mark_used(&self, at: u64) {
        self.last_used.set(at);
    }

    /// When it opened.
    pub fn since(&self) -> Instant {
        self.since
    }

    /// What the bar shows.
    pub fn bar_state(&self) -> &BarState {
        &self.shown
    }

    /// Its title for the tab bar.
    pub fn title(&self) -> String {
        browser_tab_title(&self.shown.url, &self.shown.title)
    }

    /// Show `state` in the bar without a page (the UI screenshots).
    #[cfg(feature = "ui-shots")]
    pub fn show_state(&mut self, state: BarState) {
        self.shown = state;
    }

    /// Where the address field was last drawn (the UI screenshots click it).
    #[cfg(feature = "ui-shots")]
    pub fn field_bounds(&self) -> Option<Bounds<Pixels>> {
        self.field_bounds.get()
    }

    /// What is in the address field while it is open (the UI screenshots).
    #[cfg(feature = "ui-shots")]
    pub fn address_typed(&self, cx: &gpui::App) -> Option<String> {
        let editing = self.editing.as_ref()?;
        Some(editing.input.read(cx).text().to_string())
    }

    /// Go to `url` (already normalised). `by_person`: the person asked (the page then takes the
    /// keyboard once it shows); an agent's leaves the keyboard where it is.
    pub fn load(&mut self, url: &str, by_person: bool, cx: &mut Context<Self>) {
        self.again = None;
        self.goes(url, |page, url| page.load(url), cx);
        if by_person {
            self.wants_keyboard.set(true);
        }
        self.refresh(cx);
    }

    /// Go to `url`, a page on disk, read afresh (`Engine::show_again`); the keyboard stays where it is. While a comment is
    /// being written on the page, that waits for its card (`again_if_due`).
    pub fn show_again(&mut self, url: &str, cx: &mut Context<Self>) {
        self.again = None;
        if self.notes.writing() {
            self.again = Some(url.to_string());
            return;
        }
        self.goes(url, |page, url| page.show_again(url), cx);
        self.refresh(cx);
    }

    /// A card is done with: what waited for it is shown, unless the page is on its way somewhere by itself (which is what
    /// closed the card).
    fn again_if_due(&mut self, cx: &mut Context<Self>) {
        if self.notes.writing() {
            return;
        }
        let leaving = self.page().is_some_and(|page| page.state().loading);
        if let Some(url) = self.again.take().filter(|_| !leaving) {
            self.show_again(&url, cx);
        }
    }

    /// Back, forward, reload or stop (the bar's buttons); the first three are navigations the
    /// person started.
    fn go(&mut self, action: fn(&dyn Engine), navigates: bool, cx: &mut Context<Self>) {
        self.again = None;
        if let Some(page) = self.page() {
            action(page);
            if navigates {
                self.wants_keyboard.set(true);
            }
        }
        self.refresh(cx);
    }

    /// ⌘R, ⌘[ or ⌘] (`page_bindings`): what the bar's reload, back or forward button does, when
    /// that button could be used; nothing otherwise. From the address field, the field closes
    /// first, as a click on the button closes it.
    fn go_by_key(
        &mut self,
        action: fn(&mut Self, &mut Context<Self>),
        usable: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !usable || self.page().is_none() {
            return;
        }
        if self.editing.is_some() {
            self.stop_editing(cx);
            self.focus.focus(window, cx);
        }
        action(self, cx);
    }

    /// ⌘= / ⌘- / ⌘0: the page's zoom, a step at a time (`zoomed`).
    fn zoom(&self, zoom: Zoom) {
        if let Some(page) = self.page() {
            page.set_zoom(zoomed(page.zoom(), zoom));
        }
    }

    /// The bar follows the page. Changed: the workspace hears of it.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let Some(page) = self.page() else {
            let url = self.pending.clone().unwrap_or_default();
            if self.shown.url != url {
                self.shown.url = url;
                cx.emit(BrowserTabEvent::Changed);
                cx.notify();
            }
            return;
        };
        let state = page.state();
        let (can_back, can_forward) = page.can_go();
        self.follow_appearance();
        let blank = state.url.is_empty() || state.url == "about:blank";
        let url = match (blank, page.requested()) {
            (true, Some(requested)) => requested,
            _ => state.url.clone(),
        };
        let next = BarState {
            url,
            title: state.title.clone(),
            loading: state.loading,
            can_back,
            can_forward,
        };
        if next != self.shown {
            // A page that has finished: a visit (its title may come later).
            if !next.loading && state.error.is_none() && !blank {
                let keep = self.keep_data && cx.global::<BrowserSettings>().keep_data;
                if self.recorded.as_deref() != Some(state.url.as_str()) {
                    self.recorded = Some(state.url.clone());
                    BrowserHistory::record(&state.url, &state.title, keep, cx);
                } else if next.title != self.shown.title {
                    BrowserHistory::retitle(&state.url, &state.title, keep, cx);
                }
            }
            let left = self.picking_follows(&next);
            self.shown = next;
            self.notes_follow(left, cx);
            self.hold_follows();
            cx.emit(BrowserTabEvent::Changed);
            cx.notify();
        }
    }

    fn on_page_event(&mut self, event: EngineEvent, cx: &mut Context<Self>) {
        match event {
            EngineEvent::Clicked => {
                let at = self.surface.as_ref().and_then(|s| s.clicked_at());
                cx.emit(BrowserTabEvent::Clicked(at))
            }
            EngineEvent::Changed => {
                self.refresh(cx);
                // Chrome may have stopped under a page that says no different.
                cx.notify();
            }
            EngineEvent::Asked => self.on_asked(cx),
            EngineEvent::Said(said) => self.on_said(&said, cx),
        }
    }

    /// The person clicked in the page and its tab has the focus now: the page keeps the
    /// keyboard AppKit gave it (or takes it).
    pub fn page_takes_keyboard(&self) {
        if let Some(surface) = &self.surface {
            surface.settle_click();
            if !surface.has_keyboard() {
                surface.take_keyboard();
            }
        }
    }

    /// Each frame: the page gives the keyboard back to fuxx once GPUI's focus has left the tab
    /// (a click on a terminal, ⌘1, a box opening), unless a click in it hasn't been caught up
    /// with yet.
    pub fn sync_keyboard(&self, window: &Window) {
        if let Some(surface) = &self.surface
            && surface.has_keyboard()
            && surface.clicked_at().is_none()
            && !self.focus.is_focused(window)
        {
            surface.give_keyboard_back();
        }
    }

    /// Hide the page now (its tab isn't on screen this frame).
    pub fn hide_page(&self) {
        if let Some(surface) = &self.surface {
            surface.hide();
        }
    }

    /// Its tab closed: the page leaves the window now and stops.
    pub fn close_page(&mut self) {
        if let Some(surface) = self.surface.take() {
            surface.remove();
        }
    }

    /// The page, out of fuxx's window (Pop Out); none without one, or if it can't leave.
    pub fn take_page(&mut self, cx: &mut Context<Self>) -> Option<Page> {
        self.stop_picking(cx);
        // Nobody hears a card or a marker in a window of the page's own.
        self.tell_picker(fuxx_browser::pick::end_js(), &serde_json::Map::new());
        self.page_goes_free();
        // What it asked was asked here.
        while let Some(page) = self.page().filter(|p| p.dialog().is_some()) {
            page.reply(fuxx_browser::dialog::Reply::Dismiss);
        }
        match self.surface.take()?.into_window() {
            Ok(page) => Some(page),
            Err(surface) => {
                self.surface = Some(surface);
                None
            }
        }
    }

    /// ⌘L, or a click on the field: type an address, the current one selected. Not with the
    /// address bar off.
    pub fn start_editing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !cx.global::<BrowserSettings>().address_bar {
            return;
        }
        if let Some(editing) = &self.editing {
            editing.input.focus_handle(cx).focus(window, cx);
            return;
        }
        let url = if self.shown.url == "about:blank" {
            String::new()
        } else {
            self.shown.url.clone()
        };
        let input = cx.new(|cx| {
            let mut input = NameInput::new(url, window, cx);
            input.bare();
            input.select_all();
            input
        });
        let events = cx.subscribe_in(&input, window, |this, input, event, window, cx| {
            // A field already closed can still report losing focus.
            if this.editing.as_ref().map(|e| &e.input) != Some(input) {
                return;
            }
            match event {
                NameInputEvent::Confirm(text) => this.enter(text, window, cx),
                // Escape (the field still has the keyboard) returns it to the tab; a click
                // elsewhere leaves it there.
                NameInputEvent::Cancel => {
                    let escape = input.focus_handle(cx).is_focused(window);
                    this.stop_editing(cx);
                    if escape {
                        this.focus.focus(window, cx);
                    }
                }
            }
        });
        let changes = cx.observe(&input, |this, _, cx| {
            if let Some(editing) = &mut this.editing {
                editing.typed = true;
                editing.chosen = None;
                editing.error = None;
                cx.notify();
            }
        });
        input.focus_handle(cx).focus(window, cx);
        self.editing = Some(Editing {
            input,
            typed: false,
            chosen: None,
            error: None,
            _events: events,
            _changes: changes,
        });
        cx.notify();
    }

    fn stop_editing(&mut self, cx: &mut Context<Self>) {
        if self.editing.take().is_some() {
            cx.notify();
        }
    }

    /// Enter in the field: the chosen row, else what was typed; the page takes the keyboard.
    /// What can't be opened stays in the field, with why.
    fn enter(&mut self, typed: &str, window: &mut Window, cx: &mut Context<Self>) {
        let chosen = self
            .editing
            .as_ref()
            .and_then(|e| e.chosen)
            .and_then(|i| self.suggestions(cx).into_iter().nth(i));
        let target = match chosen {
            Some(Suggestion::Visited(v)) => Ok(v.url),
            Some(Suggestion::Search(text)) => Ok(history::search_url(&text)),
            None => enter_target(typed),
        };
        match target {
            Ok(url) => self.open_from_field(&url, window, cx),
            Err(why) => {
                if let Some(editing) = &mut self.editing {
                    editing.error = Some(why);
                    cx.notify();
                }
            }
        }
    }

    /// Open `url` (from the field or a row): the field closes, the tab keeps GPUI's focus and
    /// the page takes the keyboard once it shows again.
    fn open_from_field(&mut self, url: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.stop_editing(cx);
        self.focus.focus(window, cx);
        self.load(url, true, cx);
    }
}

impl Render for BrowserTab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let ui = theme.ui();
        let bar = self.bar(ui, cx);
        let popover = self.popover(ui, cx);
        // What the page asks comes before who uses it.
        let strip = (self.strip(ui, window, cx)).or_else(|| self.driven_strip(ui, cx));
        let engine = self.engine_bar(ui, cx);
        let surface = self.surface.clone();
        let view = self.page_view(cx);
        let is_drawn = view.is_some();
        let showing = self.showing.clone();
        let wants = self.wants_keyboard.clone();
        // The page's place: the web view covers it each frame, or hides (`page_hidden`). Its
        // own background is rounded at the bottom with its card's (M11i); the web view, a
        // native view, can't be, and stays square.
        let page = div()
            .relative()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .bg(hsla(theme.background))
            .rounded_b(px(fuxx_ui::theme::tokens::size::CARD_RADIUS))
            .child(
                canvas(
                    move |bounds, window, _| {
                        let Some(surface) = &surface else { return };
                        // What GPUI draws is under what it draws over it: only its tab hides it.
                        let hidden = match is_drawn {
                            true => !showing.get().tab_shown,
                            false => page_hidden(showing.get()),
                        };
                        surface.place(bounds, window.viewport_size().height, hidden);
                        if !hidden && wants.take() {
                            surface.take_keyboard();
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .children(view.clone());
        div()
            .flex()
            .flex_col()
            .size_full()
            .track_focus(&self.focus)
            .key_context("BrowserTab")
            .on_action(
                cx.listener(|this, _: &FocusAddress, window, cx| this.start_editing(window, cx)),
            )
            .on_action(cx.listener(|this, _: &Reload, window, cx| {
                let usable = !this.shown.url.is_empty();
                this.go_by_key(|this, cx| this.reload(true, cx), usable, window, cx)
            }))
            .on_action(cx.listener(|this, _: &GoBack, window, cx| {
                let usable = this.shown.can_back;
                this.go_by_key(
                    |this, cx| this.go(|p| p.back(), true, cx),
                    usable,
                    window,
                    cx,
                )
            }))
            .on_action(cx.listener(|this, _: &GoForward, window, cx| {
                let usable = this.shown.can_forward;
                this.go_by_key(
                    |this, cx| this.go(|p| p.forward(), true, cx),
                    usable,
                    window,
                    cx,
                )
            }))
            .on_action(cx.listener(|this, _: &ZoomIn, _, _| this.zoom(Zoom::In)))
            .on_action(cx.listener(|this, _: &ZoomOut, _, _| this.zoom(Zoom::Out)))
            .on_action(cx.listener(|this, _: &ResetZoom, _, _| this.zoom(Zoom::Reset)))
            .on_action(cx.listener(|this, _: &PointAt, window, cx| this.toggle_pick(window, cx)))
            .when_some(view, |tab, view| drawn::keys_to(tab, view, cx))
            .child(bar)
            .children(engine)
            .children(strip)
            .child(page)
            .children(popover)
    }
}

#[cfg(test)]
#[path = "tab_tests.rs"]
mod tests;
