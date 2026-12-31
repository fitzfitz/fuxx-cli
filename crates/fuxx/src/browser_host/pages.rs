//! The workspace's browsers (M11b): browser tabs in its panes (`BrowserTab`, each with its page over its pane), the
//! windows browser tabs are popped out into (M10c's `Browser`), and File → Open Browser… (⇧⌘B, a box over the window for
//! an address).
//!
//! A popped-out window is titled with its page's title. One timer runs while any is open (every 500 ms, 100 ms while a
//! page loads): it keeps the titles and top bars up to date and forgets the windows the user closed.
//! Must not: decide what the browser's crate decides (where a browser goes, when saved data is deleted).

use fuxx_browser_ui::settings::BrowserSettings;
use fuxx_ui::components::popup;
use fuxx_ui::theme::ActiveTheme;
use fuxx_workspace::overlay::Overlay;
use gpui::AnyElement;
use std::time::Duration;

use gpui::{
    App, Context, Entity, Focusable, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels,
    PlatformInput, Point, Window, prelude::*,
};
use objc2::MainThreadMarker;

use super::engine;
use crate::workspace::Workspace;
use fuxx_browser_ui::address_box::{AddressBox, AddressBoxEvent};
use fuxx_browser_ui::history::{BrowserHistory, enter_target};
use fuxx_browser_ui::showing::{Overlays, Showing};
use fuxx_browser_ui::state::{
    BROWSER_TICK_LOADING, BrowserPlace, browser_place, nothing_left, popped_title,
    quits_after_closing, should_wipe, tick_interval,
};
use fuxx_browser_ui::tab::{BrowserData, follow_page};
use fuxx_browser_ui::tab::{BrowserTab, BrowserTabEvent};
use fuxx_browser_ui::webkit::forget_saved_data;
use fuxx_browser_ui::window::{Browser, bar_look};
use fuxx_workspace::model::split_tree::Axis;
use fuxx_workspace::model::{PaneId, TabId, WorkspaceId};
use fuxx_workspace::tab::{TabItem, downcast};

impl Overlay<Workspace> for Entity<AddressBox> {
    fn render(
        ws: &mut Workspace,
        _: &mut Window,
        _: &mut Context<Workspace>,
    ) -> Option<AnyElement> {
        let open = ws.overlay.get::<Self>()?.clone();
        Some(popup::top_centre(open).into_any_element())
    }
}

impl Workspace {
    /// Whether nothing is left (`nothing_left`): the window then closes and fuxx quits.
    pub(crate) fn all_gone(&self) -> bool {
        let popped = self
            .browsers
            .popped()
            .iter()
            .filter(|b| !b.is_closed())
            .count();
        nothing_left(
            self.sessions.items().len(),
            self.model.workspaces().len(),
            popped,
        )
    }

    /// Browser tab `tab`'s view, if it has one.
    pub(crate) fn browser_tab(&self, tab: TabId) -> Option<&Entity<BrowserTab>> {
        downcast::<BrowserTab>(self.tab_views.get(tab)?)
    }

    /// Every browser tab's view.
    pub(crate) fn browser_views(&self) -> impl Iterator<Item = (TabId, &Entity<BrowserTab>)> {
        let views = self.tab_views.iter();
        views.filter_map(|(tab, view)| Some((tab, downcast::<BrowserTab>(view)?)))
    }

    /// The browser tab the focused pane shows, if it shows one (the UI screenshots).
    #[cfg(feature = "ui-shots")]
    pub(crate) fn focused_browser_tab(&self) -> Option<&Entity<BrowserTab>> {
        self.browser_tab(self.model.focused_tab()?)
    }

    /// Browser tab `tab` (just added, blank) gets its view now and goes to `url`, as `by_person`
    /// asked (`BrowserTab::load`); its data holds the address at once, as it is saved.
    pub(crate) fn load_new_browser_tab(
        &mut self,
        tab: TabId,
        url: &str,
        by_person: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.make_missing_views(window, cx);
        let Some(view) = self.browser_tab(tab).cloned() else {
            return;
        };
        view.update(cx, |view, cx| view.load(url, by_person, cx));
        follow_page(&mut self.model, tab, url);
    }

    /// Which of fuxx's overlays are open: the one signal every page's hide rule reads.
    pub(crate) fn overlays(&self, cx: &App) -> Overlays {
        Overlays {
            open: self.overlay.is_open() || self.resources.open() || self.ports.open(),
            new_menu: self.sidebar.new_menu,
            suggestions: self
                .browser_views()
                .any(|(_, v)| v.read(cx).suggestions_open(cx)),
        }
    }

    /// Each browser tab's view has its page once fuxx's window is known (made at its first
    /// frame, `make_missing_views`).
    pub(crate) fn ensure_browser_pages(&mut self, cx: &mut Context<Self>) {
        for (_, view) in self.browser_views() {
            view.update(cx, |view, cx| view.ensure_page(cx));
        }
    }

    /// The view for browser tab `tab`, opening `url` (the registry's `make_view` for browser
    /// tabs). Its page uses the data store the setting picks now, for as long as it lives.
    pub(crate) fn make_browser_tab(
        &mut self,
        tab: TabId,
        url: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<BrowserTab> {
        let keep_data = cx.global::<BrowserSettings>().keep_data;
        if keep_data && !self.browsers.data_kept() {
            // The saved store may now hold data; remembered on disk so that turning the
            // setting off later deletes it even after a restart.
            self.browsers.set_data_kept(true);
            self.save();
        }
        engine::before_a_tab(cx);
        let asks = self.browser_asks(tab);
        let view = cx.new(|cx| {
            let mut view = BrowserTab::new(tab, url, keep_data, cx);
            view.set_ask(asks, cx);
            view
        });
        cx.subscribe_in(&view, window, Self::on_browser_tab_event)
            .detach();
        self.browsers.set_title(tab, view.read(cx).title());
        // A browser workspace's row is named by this title, and `render` makes the view
        // (`make_missing_views`), where a notify reaches no one: the rows are built again.
        self.rows_cache.get_mut().take();
        view
    }

    /// A click in a page: its tab (pane, workspace) takes the focus and the page the keyboard.
    /// A page changed: the tab's title, and its saved address.
    fn on_browser_tab_event(
        &mut self,
        view: &Entity<BrowserTab>,
        event: &BrowserTabEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tab = view.read(cx).tab;
        match event {
            BrowserTabEvent::Clicked(at) => {
                if let Some(at) = *at {
                    heard_outside(at, window, cx);
                }
                self.select_tab(tab, window, cx);
                self.focus_active(window, cx);
                view.read(cx).page_takes_keyboard();
            }
            BrowserTabEvent::Changed => {
                let (url, title) = {
                    let view = view.read(cx);
                    (view.bar_state().url.clone(), view.title())
                };
                self.browsers.set_title(tab, title);
                if follow_page(&mut self.model, tab, &url) {
                    self.save();
                }
                cx.notify();
            }
            BrowserTabEvent::Engine(button) => engine::press(*button, cx),
            BrowserTabEvent::Ask(part) => self.ask_page(tab, part.clone(), window, cx),
            BrowserTabEvent::Send(comments) => {
                self.send_comments(tab, comments.clone(), window, cx)
            }
        }
    }

    /// Each frame, once its overlays are known: which pages may show (`page_hidden`), and where
    /// the keyboard is. A page whose tab isn't on screen hides now (no frame places it); the
    /// rest are placed, or hidden, by their tab's own drawing.
    pub(crate) fn update_pages(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.close_browser_pages(cx);
        self.end_gone_agents(cx);
        let overlay_open = self.overlays(cx).any();
        let dragging = self.dragging.is_some()
            || self.sidebar.resizing
            || self.slide.is_some()
            || self.right_sidebar.slide.is_some()
            || cx.has_active_drag();
        let on_screen: Vec<TabId> = self
            .shown_layout()
            .map(|tree| {
                tree.leaves()
                    .into_iter()
                    .filter_map(|p| self.model.pane(p).map(|p| p.active))
                    .collect()
            })
            .unwrap_or_default();
        for (tab, view) in self.browser_views() {
            let view = view.read(cx);
            let tab_shown = on_screen.contains(&tab);
            view.set_showing(Showing {
                tab_shown,
                overlay_open,
                dragging,
            });
            if !tab_shown {
                view.hide_page();
            }
            view.sync_keyboard(window);
        }
        // The browser tab now focused is the most recently used.
        let focused = self
            .model
            .focused_tab()
            .filter(|t| self.browser_tab(*t).is_some());
        if self.browsers.focus_moved(focused)
            && let Some(tab) = focused
        {
            self.use_browser_tab(tab, cx);
        }
    }

    /// The pages of browser tabs just closed leave the window (whoever still holds their views),
    /// and saved data is deleted if the last page that kept it was one of them.
    pub(crate) fn close_browser_pages(&mut self, cx: &mut Context<Self>) {
        let closed = self.tab_views.release_kept(BrowserTab::KIND);
        if closed.is_empty() {
            return;
        }
        for view in &closed {
            if let Some(view) = downcast::<BrowserTab>(view.as_ref()) {
                view.update(cx, |view, _| view.close_page());
            }
        }
        self.wipe_saved_data_if_due(cx);
    }

    /// Tab `tab` was just used (shown, or an agent's command): an agent's open picks it first.
    pub(crate) fn use_browser_tab(&mut self, tab: TabId, cx: &App) {
        if let Some(view) = self.browser_tab(tab).cloned() {
            view.read(cx).mark_used(self.browsers.next_use());
        }
    }

    /// When tab `tab` was last used (0: never).
    pub(crate) fn browser_used(&self, tab: TabId, cx: &App) -> u64 {
        self.browser_tab(tab).map_or(0, |v| v.read(cx).last_used())
    }

    /// A bar's "new browser tab": a blank browser tab at the end of `pane`'s, its address field
    /// ready for typing.
    pub(crate) fn new_browser_tab(
        &mut self,
        pane: PaneId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.new_browser_tab_at(pane, None, window, cx);
    }

    /// A browser tab at the end of `pane`'s bar going to `url` (the + menu's Open URL, a
    /// history row); none: blank, its address field ready for typing.
    pub(crate) fn new_browser_tab_at(
        &mut self,
        pane: PaneId,
        url: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<TabId> {
        let blank = url.is_none();
        let opened = self.model.add_tab(pane, BrowserData::new(url).boxed())?;
        self.sync();
        self.make_missing_views(window, cx);
        self.save();
        self.activate(window, cx);
        if blank && let Some(view) = self.browser_tab(opened.tab).cloned() {
            view.update(cx, |view, cx| view.start_editing(window, cx));
        }
        Some(opened.tab)
    }

    /// Put a browser in workspace `ws` for something in `pane` (`browser_place`), going to
    /// `url`: its browser tab, or a new one split right of `pane`. `by_person`: the tab is shown
    /// and focused, and its page takes the keyboard; otherwise (an agent's) the person's focus
    /// stays exactly where it was. Its tab.
    pub(crate) fn browser_in(
        &mut self,
        ws: WorkspaceId,
        pane: PaneId,
        url: &str,
        by_person: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<TabId> {
        let place = browser_place(&self.model, ws, pane, |t| self.browser_used(t, cx));
        let tab = match place {
            BrowserPlace::Reuse(tab) => {
                let view = self.browser_tab(tab)?.clone();
                view.update(cx, |view, cx| view.load(url, by_person, cx));
                tab
            }
            BrowserPlace::Split(pane) => {
                let before = self.model.focused_tab();
                let ws_focus = self.model.workspace(ws).map(|w| w.focused);
                let opened = self
                    .model
                    .split(pane, Axis::Row, BrowserData::default().boxed())?;
                if !by_person {
                    // The agent's workspace keeps its focused pane, and the person theirs.
                    if let Some(p) = ws_focus {
                        self.model.focus_pane(p);
                    }
                    if let Some(before) = before {
                        self.model.select_tab(before);
                    }
                }
                self.sync();
                self.load_new_browser_tab(opened.tab, url, by_person, window, cx);
                self.save();
                opened.tab
            }
        };
        self.use_browser_tab(tab, cx);
        if by_person {
            self.select_tab(tab, window, cx);
        }
        cx.notify();
        Some(tab)
    }

    /// One more browser tab for an agent in `pane` of `ws`, going to `url` (none: blank), beside the one it uses (else as
    /// `browser_in` places one); the person's focus stays where it was, and so does what each pane shows. Its tab.
    pub(crate) fn another_browser_tab(
        &mut self,
        ws: WorkspaceId,
        pane: PaneId,
        url: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<TabId> {
        let place = browser_place(&self.model, ws, pane, |t| self.browser_used(t, cx));
        let BrowserPlace::Reuse(beside) = place else {
            return self.browser_in(ws, pane, url.unwrap_or("about:blank"), false, window, cx);
        };
        let (_, pane) = self.model.locate(beside)?;
        let before = self.model.focused_tab();
        let shown = self.model.pane(pane)?.active;
        let ws_focus = self.model.workspace(ws).map(|w| w.focused);
        let opened = self.model.add_tab(pane, BrowserData::default().boxed())?;
        self.model.select_tab(shown);
        if let Some(p) = ws_focus {
            self.model.focus_pane(p);
        }
        if let Some(before) = before {
            self.model.select_tab(before);
        }
        self.sync();
        self.load_new_browser_tab(opened.tab, url.unwrap_or("about:blank"), false, window, cx);
        self.save();
        self.use_browser_tab(opened.tab, cx);
        cx.notify();
        Some(opened.tab)
    }

    /// The settings changed: the popped-out windows' top bars follow the theme and
    /// `browser-address-bar` at once, and saved data is deleted if `browser-keep-data` just went
    /// off (`wipe_saved_data_if_due`); pages already open keep the store they were made with.
    pub(crate) fn browser_settings_changed(&mut self, cx: &mut Context<Self>) {
        self.browser_look_changed(cx);
        self.wipe_saved_data_if_due(cx);
    }

    /// The theme or the address-bar setting changed: every browser window's bar takes the new look
    /// (the Workspace calls this on either global's change: the windows are drawn outside GPUI, so a
    /// window refresh doesn't reach them).
    pub(crate) fn browser_look_changed(&mut self, cx: &mut Context<Self>) {
        let look = bar_look(cx.theme(), cx.global::<BrowserSettings>().address_bar);
        for browser in self.browsers.popped().iter() {
            browser.set_look(&look);
        }
    }

    /// How many open pages (browser tabs and popped-out windows) were made with
    /// `browser-keep-data` on.
    fn pages_keeping_data(&self, cx: &App) -> usize {
        let windows = self
            .browsers
            .popped()
            .iter()
            .filter(|b| b.keeps_data())
            .count();
        let tabs = self
            .browser_views()
            .filter(|(_, v)| v.read(cx).keeps_data())
            .count();
        windows + tabs
    }

    /// Delete the saved browser data, and the visited pages, when `should_wipe` says so (at
    /// launch, when the setting goes off, when the last page made with it on closes). The flag
    /// in the sessions file is cleared only once every engine says the deletion is done, so a quit
    /// meanwhile retries it at the next launch.
    pub(crate) fn wipe_saved_data_if_due(&mut self, cx: &mut Context<Self>) {
        let keep_data = cx.global::<BrowserSettings>().keep_data;
        let on_pages = self.pages_keeping_data(cx);
        if self.browsers.wiping() || !should_wipe(keep_data, self.browsers.data_kept(), on_pages) {
            return;
        }
        self.browsers.set_wiping(true);
        BrowserHistory::forget(cx);
        let done = forget_saved_data(
            MainThreadMarker::new().expect("GPUI's App lives on the main thread"),
        );
        let chromium = engine::forget_saved_data(cx);
        cx.spawn(async move |this, cx| {
            let mut finished = done.await.is_ok();
            if let Some(done) = chromium {
                finished &= done.await.is_ok();
            }
            this.update(cx, |this, cx| {
                this.browsers.set_wiping(false);
                // A page made with it on since then writes there again: the flag stays.
                if finished && this.pages_keeping_data(cx) == 0 {
                    this.browsers.set_data_kept(false);
                    this.save();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Bring the popped-out windows' titles and top bars up to date and drop those the user
    /// closed; if that leaves nothing (`quits_after_closing`), fuxx's window closes and fuxx
    /// quits. The wait before the next check (see `tick_interval`).
    fn check_browsers(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Duration {
        let closed = self.browsers.popped_mut().forget_closed();
        if quits_after_closing(
            closed,
            self.sessions.items().len(),
            self.model.workspaces().len(),
            self.browsers.popped().iter().count(),
        ) {
            let conns = self.scripting.subscribers().to_vec();
            self.quit_after_flush(conns, None, window, cx);
        }
        self.browsers
            .popped_mut()
            .retitle(|browser| popped_title(&browser.state().title));
        let mut seen = vec![];
        for browser in self.browsers.popped().iter() {
            browser.refresh_bar();
            seen.push((browser.state().loading, browser.can_be_seen()));
        }
        // The last window made with the setting on may just have closed.
        self.wipe_saved_data_if_due(cx);
        tick_interval(seen)
    }

    /// Start the windows' check (every 500 ms, 100 ms while a page loads) unless it's running;
    /// it stops once no window is open.
    fn tick_browsers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.browsers.start_check() {
            return;
        }
        cx.spawn_in(window, async move |this, cx| {
            let mut wait = BROWSER_TICK_LOADING;
            loop {
                cx.background_executor().timer(wait).await;
                let next = this
                    .update_in(cx, |this, window, cx| {
                        let next = this.check_browsers(window, cx);
                        this.browsers.check_goes_on().then_some(next)
                    })
                    .ok()
                    .flatten();
                match next {
                    Some(next) => wait = next,
                    None => break,
                }
            }
        })
        .detach();
    }

    /// A browser tab's menu → Pop Out: its page (with its history, and whatever it is doing)
    /// moves into a browser window of its own, in front, and the tab closes. A tab with no page
    /// yet just closes.
    pub(crate) fn pop_out(&mut self, tab: TabId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(view) = self.browser_tab(tab).cloned() else {
            return;
        };
        let had_page = view.read(cx).page().is_some();
        let (page, title) = view.update(cx, |view, cx| (view.take_page(cx), view.title()));
        if had_page && page.is_none() {
            // Something still holds the page (a frame being drawn): the tab stays, page and all.
            eprintln!("[fuxx] browser: the page couldn't be popped out; the tab stays");
            return;
        }
        if let Some(page) = page {
            let settings = cx.global::<BrowserSettings>();
            let look = bar_look(cx.theme(), settings.address_bar);
            let mtm = MainThreadMarker::new().expect("GPUI's App lives on the main thread");
            let title = popped_title(&title);
            let browser = Browser::adopt(page, &title, &look, mtm);
            browser.bring_to_front(true);
            self.browsers.pop_out(browser, title);
            self.tick_browsers(window, cx);
        }
        self.close_tab(tab, window, cx);
    }

    /// File → Open Browser… (⇧⌘B): the address box, holding the focused workspace's browser
    /// tab's address (selected), or empty. Already open: back to its box.
    pub(crate) fn open_address_box(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(address) = self.overlay.get::<Entity<AddressBox>>() {
            address.focus_handle(cx).focus(window, cx);
            return;
        }
        let (Some(ws), Some(pane)) = (self.model.focused_workspace(), self.model.focused_pane())
        else {
            return;
        };
        let current = match browser_place(&self.model, ws, pane, |t| self.browser_used(t, cx)) {
            BrowserPlace::Reuse(tab) => self
                .browser_tab(tab)
                .map(|v| v.read(cx).bar_state().url.clone())
                .filter(|url| url != "about:blank")
                .unwrap_or_default(),
            BrowserPlace::Split(_) => String::new(),
        };
        self.close_overlay();
        let address = cx.new(|cx| AddressBox::new(current, window, cx));
        cx.subscribe_in(&address, window, Self::on_address_event)
            .detach();
        address.focus_handle(cx).focus(window, cx);
        self.overlay.open(address);
        cx.notify();
    }

    /// Enter in the address box opens the address (or searches) in the focused workspace's
    /// browser tab, or a new one split right of the focused pane, and the box goes; a refused
    /// address stays, with why. Closed: the typing returns to the focused tab.
    fn on_address_event(
        &mut self,
        address: &Entity<AddressBox>,
        event: &AddressBoxEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A box already closed can still report losing focus: ignore it.
        if self.overlay.get() != Some(address) {
            return;
        }
        self.overlay.close();
        cx.notify();
        let AddressBoxEvent::Open(text) = event else {
            self.focus_active(window, cx);
            return;
        };
        let url = match enter_target(text) {
            Ok(url) => url,
            Err(why) => {
                self.overlay.open(address.clone());
                address.update(cx, |address, cx| address.show_error(why, cx));
                return;
            }
        };
        let place = self
            .model
            .focused_workspace()
            .zip(self.model.focused_pane());
        let opened = place.and_then(|(ws, pane)| self.browser_in(ws, pane, &url, true, window, cx));
        if opened.is_none() {
            eprintln!("[fuxx] browser: no browser tab could be opened for {url}");
            self.focus_active(window, cx);
        }
    }
}

/// GPUI hears of a press at `at`, on a page: the page took it, so whatever closes on a press outside it (a menu, a
/// dropdown) wouldn't know. After the update under way: the listeners are the workspace's too.
fn heard_outside(at: Point<Pixels>, window: &mut Window, cx: &mut App) {
    window.defer(cx, move |window, cx| {
        let (button, modifiers, click_count) = (MouseButton::Left, Modifiers::none(), 1);
        let down = MouseDownEvent {
            button,
            position: at,
            modifiers,
            click_count,
            first_mouse: false,
        };
        let up = MouseUpEvent {
            button,
            position: at,
            modifiers,
            click_count,
        };
        window.dispatch_event(PlatformInput::MouseDown(down), cx);
        window.dispatch_event(PlatformInput::MouseUp(up), cx);
    });
}
