//! The self-test's Chromium page in its tab (Browser 3): a whole browser tab in a window of its own, pressed, typed in,
//! copied from and hidden by AppKit's own events.
//! Must not: hand the page anything but through the window, or touch the person's clipboard.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AsyncApp, BackgroundExecutor, Context, Entity, EntityInputHandler as _, Focusable, IntoElement,
    Pixels, PlatformInput, Point, Render, ScrollDelta, ScrollWheelEvent, Window, WindowHandle, div,
    point, prelude::*, px, rgb,
};
use objc2::rc::Retained;
use objc2::{Encode, Encoding, msg_send};
use objc2_app_kit::{NSEventModifierFlags, NSEventType, NSView, NSWindow};
use objc2_foundation::{NSNotFound, NSString};
use serde_json::{Value, json};

use fuxx_browser::drive::Driver;
use fuxx_browser_ui::chromium::Chromium;
use fuxx_browser_ui::showing::Showing;
use fuxx_browser_ui::surface::Surface;
use fuxx_browser_ui::tab::{BrowserTab, BrowserTabEvent, Button};
use fuxx_ui::components::menu_row::ITEM;
use fuxx_ui::components::popup::{self, Placement};
use fuxx_ui::platform::reduce_motion::{self, WindowVisible};
use fuxx_ui::platform::web_answer::within;
use fuxx_workspace::model::TabId;

use super::events::{
    KEY_C, KEY_T, KEY_X, check, class_name, key_event_of, mouse_event, to_content,
};
use super::pick::KEY_RETURN;
use super::{ANSWER_LIMIT, CONTENT, SETTLE_LIMIT, unseen};
use crate::browser_host::commands::provider_agent;
use crate::workspace::NewTab;

mod gone;
mod sizes;

const KEY_A: u16 = 0x00;
const KEY_B: u16 = 0x0B;
const KEY_V: u16 = 0x09;
const KEY_SPACE: u16 = 0x31;
const KEY_DELETE: u16 = 0x33;
const KEY_DOWN: u16 = 0x7D;
/// AppKit's character for ↓.
const DOWN: &str = "\u{f701}";
const NONE: NSEventModifierFlags = NSEventModifierFlags::empty();
const COMMAND: NSEventModifierFlags = NSEventModifierFlags::Command;

/// How often a frame is drawn: the window is never on screen, so nothing else draws it.
const FRAME: Duration = Duration::from_millis(16);

/// What the steps are done on: a list, fields, a place that handles copy and paste itself, and what is heard of it all.
const PAGE: &str = r#"(() => {
  document.body.style.margin = 0;
  const at = (y) => `style="position:absolute;left:10px;top:${y}px;width:200px;height:24px;box-sizing:border-box"`;
  document.body.innerHTML = `
    <select id=list ${at(10)}><option>One<option>Two<option disabled>Three<option>Four</select>
    <input id=name ${at(50)}><input id=pass type=password value=hunter2 ${at(90)}>
    <div id=own tabindex=0 ${at(130)}>own</div><button id=go ${at(170)}>Go</button>
    <div style="height:3000px"></div>`;
  window.heard = [];
  const hear = (id, type, words) => document.getElementById(id).addEventListener(type, (e) => heard.push(words(e)));
  for (const type of ['input', 'change', 'keydown', 'mousedown']) hear('list', type, () => 'list ' + type);
  hear('name', 'keydown', (e) => 'key ' + e.key);
  hear('name', 'paste', (e) => 'paste ' + e.clipboardData.getData('text/plain'));
  hear('own', 'copy', (e) => { e.clipboardData.setData('text/plain', 'its own'); e.preventDefault(); return 'own copy'; });
  hear('own', 'paste', (e) => { e.preventDefault(); return 'own ' + e.clipboardData.getData('text/plain'); });
  hear('go', 'click', (e) => `go ${e.isTrusted}`);
  return 1;
})()"#;

/// Where a popup of fuxx's is put: over the button.
const POPUP: (f64, f64) = (60.0, 160.0);

struct TabWindow {
    tab: Entity<BrowserTab>,
    popup: Option<Point<Pixels>>,
    /// How wide its pane is.
    wide: f32,
}

impl Render for TabWindow {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let popup = self.popup.map(|at| {
            let panel = div().occlude().w(px(120.0)).h(px(60.0)).bg(rgb(0xf38ba8));
            popup::placed(Placement::at(at).over(), panel)
        });
        let pane = div().w(px(self.wide)).h_full().child(self.tab.clone());
        div().size_full().child(pane).children(popup)
    }
}

struct Drawn<'a> {
    window: WindowHandle<TabWindow>,
    ns_window: Retained<NSWindow>,
    content: Retained<NSView>,
    gpui: Retained<NSView>,
    tab: Entity<BrowserTab>,
    web: Rc<dyn Surface>,
    /// How often the page was pressed, as its tab says it.
    presses: Rc<Cell<usize>>,
    /// How often ⌘T was fuxx's.
    new_tabs: Rc<Cell<usize>>,
    clipboard: Rc<RefCell<String>>,
    ex: &'a BackgroundExecutor,
}

/// Every step, in a tab opened for them (new tabs are on Chromium by now).
pub(super) async fn steps(home: &str, cx: &mut AsyncApp) -> Result<(), String> {
    let ex = cx.background_executor().clone();
    let d = Drawn::open(home, &ex, cx).await?;
    d.typing_reaches_the_page(cx).await?;
    d.an_agent_that_thinks_sends_few_pictures(cx).await?;
    d.a_select_is_chosen(cx).await?;
    d.copy_and_paste(cx).await?;
    d.a_click_lands_where_it_is_seen(cx).await?;
    d.popups_draw_over_the_page(cx).await?;
    d.hidden_streams_nothing(cx).await?;
    d.an_unseen_window_streams_nothing(cx).await?;
    d.typing_reaches_a_frame_of_another_site(home, cx).await?;
    d.a_phone_sized_page(cx).await?;
    d.the_next_page_is_seen_too(home, cx).await?;
    d.a_chrome_that_never_starts_is_said(home, cx).await?;
    d.a_stopped_chrome_is_said(home, cx).await?;
    d.a_chrome_no_longer_used_is_left(home, cx).await?;
    let closed = d.window.update(cx, |_, window, _| window.remove_window());
    closed.map_err(|e| e.to_string())
}

impl<'a> Drawn<'a> {
    async fn open(
        home: &str,
        ex: &'a BackgroundExecutor,
        cx: &mut AsyncApp,
    ) -> Result<Drawn<'a>, String> {
        let before = reduce_motion::window_numbers();
        let presses: Rc<Cell<usize>> = Rc::default();
        let new_tabs: Rc<Cell<usize>> = Rc::default();
        let (window, tab) = cx.update(|cx| {
            crate::settings_file::load_defaults(cx);
            let count = new_tabs.clone();
            cx.on_action(move |_: &NewTab, _| count.set(count.get() + 1));
            let tab = cx.new(|cx| BrowserTab::new(TabId(2), Some(home.to_string()), false, cx));
            let count = presses.clone();
            let told = cx.subscribe(&tab, move |_, event, _| {
                if let BrowserTabEvent::Clicked(_) = event {
                    count.set(count.get() + 1);
                }
            });
            told.detach();
            let root = tab.clone();
            let window = cx.open_window(unseen(), |_, cx| {
                cx.new(|_| TabWindow {
                    tab: root,
                    popup: None,
                    wide: CONTENT.0,
                })
            });
            (window, tab)
        });
        let window = window.map_err(|e| e.to_string())?;
        let ns_window =
            reduce_motion::window_opened_since(&before).ok_or("the tab's window wasn't found")?;
        let content = ns_window.contentView().ok_or("no content view")?;
        let views = content.subviews().to_vec();
        let gpui = views.into_iter().find(|v| class_name(v) == "GPUIView");
        let web = cx.update(|cx| tab.read(cx).surface());
        let d = Drawn {
            window,
            ns_window,
            content,
            gpui: gpui.ok_or("no GPUI view")?,
            tab,
            web: web.ok_or("the tab has no page")?,
            presses,
            new_tabs,
            clipboard: Rc::default(),
            ex,
        };
        d.shown(true, false, cx);
        let focused = d.window.update(cx, |root, window, cx| {
            let focus = root.tab.focus_handle(cx);
            window.focus(&focus, cx);
        });
        focused.map_err(|e| e.to_string())?;
        d.until("the page loads", cx, async |d| {
            let state = d.web.page().state();
            Ok((state.url == home && !state.loading, format!("{state:?}")))
        })
        .await?;
        let aside = d.clipboard.clone();
        let view = cx.update(|cx| d.tab.read(cx).view().cloned());
        let view = view.ok_or("nothing draws the page")?;
        cx.update(|cx| view.update(cx, |view, _| view.keeps_clipboard(aside)));
        d.eval(PAGE).await?;
        d.draws_for(Duration::from_millis(300), cx).await?;
        Ok(d)
    }

    fn shown(&self, tab_shown: bool, overlay_open: bool, cx: &mut AsyncApp) {
        cx.update(|cx| {
            self.tab.read(cx).set_showing(Showing {
                tab_shown,
                overlay_open,
                dragging: false,
            });
        });
    }

    fn draw(&self, cx: &mut AsyncApp) -> Result<(), String> {
        cx.update_window(self.window.into(), |_, window, cx| window.draw(cx).clear())
            .map_err(|e| e.to_string())
    }

    /// Draw for `time`.
    async fn draws_for(&self, time: Duration, cx: &mut AsyncApp) -> Result<(), String> {
        let end = Instant::now() + time;
        while Instant::now() < end {
            self.draw(cx)?;
            self.ex.timer(FRAME).await;
        }
        Ok(())
    }

    async fn eval(&self, js: &str) -> Result<Value, String> {
        within(self.web.page().eval(js), ANSWER_LIMIT, self.ex).await
    }

    /// Draw until `holds` says so; what it saw last when it never does.
    async fn until(
        &self,
        step: &str,
        cx: &mut AsyncApp,
        holds: impl AsyncFn(&Self) -> Result<(bool, String), String>,
    ) -> Result<(), String> {
        let deadline = Instant::now() + SETTLE_LIMIT;
        loop {
            self.draw(cx)?;
            let (holds, seen) = holds(self).await?;
            if holds {
                return Ok(());
            }
            check(Instant::now() < deadline, step, &seen)?;
            self.ex.timer(FRAME).await;
        }
    }

    /// Until `js` comes to `value`.
    async fn comes_to(
        &self,
        step: &str,
        js: &str,
        value: Value,
        cx: &mut AsyncApp,
    ) -> Result<(), String> {
        self.until(step, cx, async |d| {
            let seen = d.eval(js).await?;
            Ok((seen == value, format!("{js} is {seen}, not {value}")))
        })
        .await
    }

    /// `x`, `y` of the page, in the window: the page lies along its bottom.
    async fn in_window(&self, (x, y): (f64, f64), zoom: f64) -> Result<Point<Pixels>, String> {
        let high = self.eval("innerHeight").await?.as_f64().unwrap_or_default() * zoom;
        let top = f64::from(CONTENT.1) - high;
        Ok(point(px((x * zoom) as f32), px((top + y * zoom) as f32)))
    }

    fn press_at(&self, at: Point<Pixels>) -> Result<(), String> {
        let at = to_content(at, f64::from(CONTENT.1));
        let event = |kind| mouse_event(&self.ns_window, &self.content, kind, at);
        // To the view: a window that was never shown passes no press on.
        self.gpui.mouseMoved(&*event(NSEventType::MouseMoved)?);
        self.gpui.mouseDown(&*event(NSEventType::LeftMouseDown)?);
        self.gpui.mouseUp(&*event(NSEventType::LeftMouseUp)?);
        Ok(())
    }

    /// Press `x`, `y` of the page.
    async fn press(&self, at: (f64, f64)) -> Result<(), String> {
        let at = self.in_window(at, 1.0).await?;
        self.press_at(at)
    }

    /// The key at `code` pressed and let go, as AppKit hands it over: a shortcut is offered as one first.
    fn key(&self, chars: &str, code: u16, held: NSEventModifierFlags) -> Result<(), String> {
        let event = |kind| key_event_of(&self.ns_window, kind, chars, code, held);
        let down = event(NSEventType::KeyDown)?;
        if !held.contains(COMMAND) || !self.ns_window.performKeyEquivalent(&down) {
            self.gpui.keyDown(&down);
        }
        if !held.contains(COMMAND) {
            self.gpui.keyUp(&*event(NSEventType::KeyUp)?);
        }
        Ok(())
    }

    /// What an input method shows before it settles.
    fn marks(&self, text: &str) {
        let text = NSString::from_str(text);
        let end = Span(text.length(), 0);
        // SAFETY: main thread; `NSTextInputClient`'s own method, which GPUI's view has.
        let _: () = unsafe {
            msg_send![&*self.gpui, setMarkedText: &*text, selectedRange: end, replacementRange: NOWHERE]
        };
    }

    /// What it settles on.
    fn settles(&self, text: &str) {
        let text = NSString::from_str(text);
        // SAFETY: as `marks`.
        let _: () =
            unsafe { msg_send![&*self.gpui, insertText: &*text, replacementRange: NOWHERE] };
    }

    async fn typing_reaches_the_page(&self, cx: &mut AsyncApp) -> Result<(), String> {
        const STEP: &str = "typing_reaches_the_page";
        const VALUE: &str = "document.getElementById('name').value";
        self.press((60.0, 60.0)).await?;
        self.comes_to(STEP, "document.activeElement.id", json!("name"), cx)
            .await?;
        check(self.presses.get() == 1, STEP, &self.presses.get())?;
        self.key("a", KEY_A, NONE)?;
        self.key("b", KEY_B, NONE)?;
        self.comes_to(STEP, VALUE, json!("ab"), cx).await?;
        self.key("\u{7f}", KEY_DELETE, NONE)?;
        self.comes_to(STEP, VALUE, json!("a"), cx).await?;
        // A dead key, then what it makes; and a word chosen from what was written.
        self.marks("´");
        self.comes_to(STEP, VALUE, json!("a´"), cx).await?;
        self.settles("é");
        self.comes_to(STEP, VALUE, json!("aé"), cx).await?;
        self.marks("に");
        self.marks("にほ");
        self.comes_to(STEP, VALUE, json!("aéにほ"), cx).await?;
        self.settles("日本");
        self.comes_to(STEP, VALUE, json!("aé日本"), cx).await?;
        // ⌘A is the page's, ⌘T fuxx's.
        self.key("a", KEY_A, COMMAND)?;
        self.key("x", KEY_X, NONE)?;
        self.comes_to(STEP, VALUE, json!("x"), cx).await?;
        self.eval("heard.length = 0").await?;
        self.key("t", KEY_T, COMMAND)?;
        self.draws_for(Duration::from_millis(200), cx).await?;
        let heard = self.eval("heard").await?;
        check(
            self.new_tabs.get() == 1 && heard == json!([]),
            STEP,
            &(self.new_tabs.get(), &heard),
        )
    }

    fn is_choosing(&self, cx: &mut AsyncApp) -> bool {
        cx.update(|cx| {
            let view = self.tab.read(cx).view();
            view.is_some_and(|view| view.read(cx).is_choosing())
        })
    }

    async fn menu(&self, step: &str, open: bool, cx: &mut AsyncApp) -> Result<(), String> {
        let deadline = Instant::now() + ANSWER_LIMIT;
        while self.is_choosing(cx) != open {
            check(
                Instant::now() < deadline,
                step,
                &("the menu is open", !open),
            )?;
            self.draws_for(FRAME, cx).await?;
        }
        // As it is now, not as it was.
        self.draw(cx)
    }

    async fn a_select_is_chosen(&self, cx: &mut AsyncApp) -> Result<(), String> {
        const STEP: &str = "a_select_is_chosen";
        const LIST: &str = "document.getElementById('list').value";
        self.eval("heard.length = 0").await?;
        // By a press, then the keys.
        self.press((60.0, 20.0)).await?;
        self.menu(STEP, true, cx).await?;
        self.key(DOWN, KEY_DOWN, NONE)?;
        self.key("\r", KEY_RETURN, NONE)?;
        self.menu(STEP, false, cx).await?;
        self.comes_to(STEP, LIST, json!("Two"), cx).await?;
        let heard = self.eval("heard").await?;
        check(
            heard == json!(["list mousedown", "list input", "list change"]),
            STEP,
            &heard,
        )?;
        // By Space, over one that can't be chosen.
        self.key(" ", KEY_SPACE, NONE)?;
        self.menu(STEP, true, cx).await?;
        self.key(DOWN, KEY_DOWN, NONE)?;
        self.key("\r", KEY_RETURN, NONE)?;
        self.comes_to(STEP, LIST, json!("Four"), cx).await?;
        self.menu(STEP, false, cx).await?;
        // By an arrow, then the mouse: its first row is right under the list.
        self.key(DOWN, KEY_DOWN, NONE)?;
        self.menu(STEP, true, cx).await?;
        self.press((60.0, 34.0 + 6.0 + f64::from(ITEM) / 2.0))
            .await?;
        self.comes_to(STEP, LIST, json!("One"), cx).await?;
        self.menu(STEP, false, cx).await?;
        // A press elsewhere only closes it.
        self.press((60.0, 20.0)).await?;
        self.menu(STEP, true, cx).await?;
        self.eval("heard.length = 0").await?;
        self.press((60.0, 180.0)).await?;
        self.menu(STEP, false, cx).await?;
        self.draws_for(Duration::from_millis(150), cx).await?;
        let left = self
            .eval("[heard, document.getElementById('list').value]")
            .await?;
        check(left == json!([[], "One"]), STEP, &left)
    }

    async fn clipboard_is(&self, step: &str, words: &str, cx: &mut AsyncApp) -> Result<(), String> {
        self.until(step, cx, async |d| {
            let has = d.clipboard.borrow().clone();
            Ok((has == words, format!("{has:?} is copied, not {words:?}")))
        })
        .await
    }

    async fn copy_and_paste(&self, cx: &mut AsyncApp) -> Result<(), String> {
        const STEP: &str = "copy_and_paste";
        const VALUE: &str = "document.getElementById('name').value";
        self.eval("document.getElementById('name').value = 'hello'; heard.length = 0")
            .await?;
        self.press((60.0, 60.0)).await?;
        self.key("a", KEY_A, COMMAND)?;
        self.key("c", KEY_C, COMMAND)?;
        self.clipboard_is(STEP, "hello", cx).await?;
        self.key("\u{7f}", KEY_DELETE, NONE)?;
        self.key("v", KEY_V, COMMAND)?;
        self.key("v", KEY_V, COMMAND)?;
        self.comes_to(STEP, VALUE, json!("hellohello"), cx).await?;
        let pastes = self
            .eval("heard.filter((h) => h.startsWith('paste'))")
            .await?;
        check(
            pastes == json!(["paste hello", "paste hello"]),
            STEP,
            &pastes,
        )?;
        self.key("a", KEY_A, COMMAND)?;
        self.key("x", KEY_X, COMMAND)?;
        self.clipboard_is(STEP, "hellohello", cx).await?;
        self.comes_to(STEP, VALUE, json!(""), cx).await?;
        // A page that does it its own way.
        self.eval("heard.length = 0").await?;
        self.press((60.0, 140.0)).await?;
        self.key("v", KEY_V, COMMAND)?;
        self.comes_to(STEP, "heard", json!(["own hellohello"]), cx)
            .await?;
        self.key("c", KEY_C, COMMAND)?;
        self.clipboard_is(STEP, "its own", cx).await?;
        // A password is never copied, as in every browser.
        self.press((60.0, 100.0)).await?;
        self.key("a", KEY_A, COMMAND)?;
        self.key("c", KEY_C, COMMAND)?;
        self.draws_for(Duration::from_millis(250), cx).await?;
        self.clipboard_is("a_password_is_never_copied", "its own", cx)
            .await
    }

    async fn a_click_lands_where_it_is_seen(&self, cx: &mut AsyncApp) -> Result<(), String> {
        const STEP: &str = "a_click_lands_where_it_is_seen";
        for (zoom, wide) in [
            (1.5, CONTENT.0),
            (1.0, CONTENT.0),
            (1.0, 500.0),
            (1.0, CONTENT.0),
        ] {
            self.web.page().set_zoom(zoom);
            let resized = self.window.update(cx, |root, _, cx| {
                root.wide = wide;
                cx.notify();
            });
            resized.map_err(|e| e.to_string())?;
            let inner = (f64::from(wide) / zoom).round() as i64;
            self.comes_to(STEP, "innerWidth", json!(inner), cx).await?;
            // Its picture at that size, though nothing in it moves.
            self.draws_for(Duration::from_millis(500), cx).await?;
            self.eval("heard.length = 0").await?;
            // Just inside the button's corner.
            let at = self.in_window((13.0, 173.0), zoom).await?;
            self.press_at(at)?;
            self.comes_to(STEP, "heard", json!(["go true"]), cx).await?;
        }
        // A wheel turned down shows what is further down.
        let position = self.in_window((300.0, 300.0), 1.0).await?;
        let turned = ScrollWheelEvent {
            position,
            delta: ScrollDelta::Pixels(point(px(0.0), px(-120.0))),
            ..Default::default()
        };
        cx.update_window(self.window.into(), |_, window, cx| {
            window.dispatch_event(
                PlatformInput::MouseMove(gpui::MouseMoveEvent {
                    position,
                    ..Default::default()
                }),
                cx,
            );
            window.dispatch_event(PlatformInput::ScrollWheel(turned), cx);
        })
        .map_err(|e| e.to_string())?;
        self.comes_to(STEP, "scrollY", json!(120), cx).await?;
        self.eval("scrollTo(0, 0)").await?;
        self.comes_to(STEP, "scrollY", json!(0), cx).await
    }

    fn popup(&self, at: Option<Point<Pixels>>, cx: &mut AsyncApp) -> Result<(), String> {
        let done = self.window.update(cx, |root, _, cx| {
            root.popup = at;
            cx.notify();
        });
        done.map_err(|e| e.to_string())?;
        self.draw(cx)
    }

    /// The light that turns is all that moves, and each picture is of the whole page.
    async fn an_agent_that_thinks_sends_few_pictures(
        &self,
        cx: &mut AsyncApp,
    ) -> Result<(), String> {
        const STEP: &str = "an_agent_that_thinks_sends_few_pictures";
        let claude = provider_agent(1, "claude", true);
        let who = claude.who.clone();
        let drive = |f: &dyn Fn(&mut Driver), cx: &mut AsyncApp| {
            cx.update(|cx| self.tab.update(cx, |tab, cx| tab.driver(|d| f(d), cx)))
        };
        cx.update(|cx| self.tab.update(cx, |tab, _| tab.meet_agent(claude)));
        drive(&|d| d.step(who.clone(), Instant::now()), cx);
        drive(&|d| d.answered(1, Instant::now()), cx);
        self.pictures(Duration::from_secs(1), cx).await?;
        let came = self.pictures(Duration::from_secs(2), cx).await?;
        drive(&|d| d.ended(1, Instant::now()), cx);
        check((4..=30).contains(&came), STEP, &came)
    }

    /// How many pictures came in `time`.
    async fn pictures(&self, time: Duration, cx: &mut AsyncApp) -> Result<usize, String> {
        let count: Rc<Cell<usize>> = Rc::default();
        let counts = count.clone();
        let hears = cx.update(|cx| {
            let view = self.tab.read(cx).view().cloned();
            view.map(|view| cx.observe(&view, move |_, _| counts.set(counts.get() + 1)))
        });
        let _hears = hears.ok_or("nothing draws the page")?;
        self.draws_for(time, cx).await?;
        Ok(count.get())
    }

    async fn popups_draw_over_the_page(&self, cx: &mut AsyncApp) -> Result<(), String> {
        const STEP: &str = "popups_draw_over_the_page";
        self.eval(MOVES).await?;
        self.eval("heard.length = 0").await?;
        let over = self.in_window(POPUP, 1.0).await?;
        self.shown(true, true, cx);
        self.popup(Some(over), cx)?;
        let presses = self.presses.get();
        self.press((100.0, 180.0)).await?;
        let came = self.pictures(Duration::from_millis(300), cx).await?;
        let heard = self.eval("heard").await?;
        // The press was fuxx's, and the page went on showing.
        check(
            heard == json!([]) && self.presses.get() == presses && came > 3,
            STEP,
            &(&heard, self.presses.get() - presses, came),
        )?;
        self.press((30.0, 180.0)).await?;
        self.comes_to(STEP, "heard", json!(["go true"]), cx).await?;
        self.shown(true, false, cx);
        self.popup(None, cx)?;
        self.press((100.0, 180.0)).await?;
        self.comes_to(STEP, "heard", json!(["go true", "go true"]), cx)
            .await
    }

    async fn hidden_streams_nothing(&self, cx: &mut AsyncApp) -> Result<(), String> {
        const STEP: &str = "hidden_streams_nothing";
        let shown = self.pictures(Duration::from_millis(300), cx).await?;
        self.shown(false, false, cx);
        self.dirty(cx);
        // What was on its way.
        self.draws_for(Duration::from_millis(200), cx).await?;
        let hidden = self.pictures(Duration::from_millis(500), cx).await?;
        self.shown(true, false, cx);
        self.dirty(cx);
        self.draws_for(Duration::from_millis(200), cx).await?;
        let again = self.pictures(Duration::from_millis(300), cx).await?;
        check(
            shown > 3 && hidden == 0 && again > 3,
            STEP,
            &(shown, hidden, again),
        )
    }

    /// fuxx's window is minimized or covered, which draws nothing any more: the page stops all the same.
    async fn an_unseen_window_streams_nothing(&self, cx: &mut AsyncApp) -> Result<(), String> {
        const STEP: &str = "an_unseen_window_streams_nothing";
        cx.update(|cx| cx.set_global(WindowVisible::for_shots(true)));
        let shown = self.pictures(Duration::from_millis(300), cx).await?;
        cx.update(|cx| reduce_motion::visibility_changed(false, cx));
        self.draws_for(Duration::from_millis(200), cx).await?;
        let unseen = self.pictures(Duration::from_millis(500), cx).await?;
        cx.update(|cx| reduce_motion::visibility_changed(true, cx));
        self.draws_for(Duration::from_millis(200), cx).await?;
        let again = self.pictures(Duration::from_millis(300), cx).await?;
        check(
            shown > 3 && unseen == 0 && again > 3,
            STEP,
            &(shown, unseen, again),
        )
    }

    /// A field in a frame of another site, which Chrome keeps to itself: an input method is asked there too.
    async fn typing_reaches_a_frame_of_another_site(
        &self,
        home: &str,
        cx: &mut AsyncApp,
    ) -> Result<(), String> {
        const STEP: &str = "typing_reaches_a_frame_of_another_site";
        let beside = home.replace("127.0.0.1", "localhost");
        self.eval(&format!(
            "document.activeElement.blur(); window.said = []; addEventListener('message', (e) => said.push(e.data)); \
             document.body.insertAdjacentHTML('beforeend', `<iframe id=other src='{beside}field' \
             style='position:absolute;left:10px;top:210px;width:200px;height:60px;border:0'></iframe>`); 1"
        ))
        .await?;
        self.draws_for(Duration::from_millis(500), cx).await?;
        check(!self.takes_text(cx)?, STEP, &"no field yet")?;
        self.press((60.0, 230.0)).await?;
        self.comes_to(STEP, "document.activeElement.id", json!("other"), cx)
            .await?;
        let deadline = Instant::now() + ANSWER_LIMIT;
        while !self.takes_text(cx)? {
            check(
                Instant::now() < deadline,
                STEP,
                &"an input method isn't asked",
            )?;
            self.draws_for(FRAME, cx).await?;
        }
        self.marks("に");
        self.settles("日本");
        self.comes_to(STEP, "said.at(-1) ?? null", json!("日本"), cx)
            .await?;
        self.eval("document.getElementById('other').remove(); 1")
            .await?;
        Ok(())
    }

    /// Whether an input method gets the keys.
    fn takes_text(&self, cx: &mut AsyncApp) -> Result<bool, String> {
        let view = cx.update(|cx| self.tab.read(cx).view().cloned());
        let view = view.ok_or("nothing draws the page")?;
        let takes = self.window.update(cx, |_, window, cx| {
            view.update(cx, |view, cx| view.accepts_text_input(window, cx))
        });
        takes.map_err(|e| e.to_string())
    }

    /// The tab is drawn anew, as fuxx does when another is chosen.
    fn dirty(&self, cx: &mut AsyncApp) {
        cx.update(|cx| self.tab.update(cx, |_, cx| cx.notify()));
    }
}

/// Something of the page's never stands still.
const MOVES: &str = "(() => { const bar = document.createElement('div'); \
    bar.style = 'position:absolute;left:300px;top:10px;height:20px;background:red'; document.body.append(bar); \
    let wide = 0; const step = () => { bar.style.width = `${wide = (wide + 3) % 200}px`; requestAnimationFrame(step); }; \
    step(); return 1; })()";

/// An `NSRange`, by the name GPUI's view gives it.
#[repr(C)]
struct Span(usize, usize);

/// No range: where the text goes is the field's to know.
const NOWHERE: Span = Span(NSNotFound as usize, 0);

// SAFETY: laid out as `NSRange`: a place and a length, each an `NSUInteger`.
unsafe impl Encode for Span {
    const ENCODING: Encoding = Encoding::Struct("NSRange", &[usize::ENCODING; 2]);
}
