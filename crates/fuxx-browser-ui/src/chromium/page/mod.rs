//! A tab's page on Chromium: an [`Engine`] as WebKit's is, each of its calls one or two of DevTools'. What Chrome says of
//! the page is `PageModel`'s; this makes the page, asks what the model needs, and holds what waits: calls until the page is
//! there, scripts until their world is. A Chrome that is gone starts again with the next address.
//! Must not: draw it, or decide what a person's click or key is.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::Instant;

use futures::channel::mpsc::UnboundedSender;
use gpui::{Bounds, Pixels, Point};
use objc2::MainThreadMarker;
use serde_json::{Map, Value, json};

use fuxx_base::text::from_base64;
use fuxx_browser::address::{may_navigate, same_local_page};
use fuxx_browser::cdp::SessionId;
use fuxx_browser::cdp::input::Call;
use fuxx_browser::cdp::network::Log;
use fuxx_browser::cdp::page::{Heard, PageModel};
use fuxx_browser::device::Device;
use fuxx_browser::dialog::{Dialog, Reply};
use fuxx_browser::drive::Request;
use fuxx_browser::pick::{self, PageRect};
use fuxx_browser::scripts;

use super::Chromium;
use super::decode::Picture;
use super::helper::{Helper, Listens, Seen};
use crate::answers::{Pending, Slot, answer, answer_from, answer_text, is_wanted};
use crate::engine::{Answer, Engine, EngineEvent, OFF_SCREEN, PageState, World};
use crate::surface::Surface;
use crate::webkit::Page;
use crate::webkit::page::system_is_dark;

mod asked;
mod begin;
mod reading;
mod stream;

pub(super) use stream::Comes;
use stream::Newest;

/// A page's size until its tab is drawn, in points.
const UNPLACED: (f64, f64) = (1000.0, 700.0);

/// The page went (a navigation, a crash) while a script ran in it.
const LEFT: &str = "the script failed: the page was left before it answered";

/// How the page is laid out.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Look {
    /// In points.
    size: (f64, f64),
    zoom: f64,
    dark: bool,
}

/// A script for one of the page's worlds, and where its answer goes.
struct Run {
    world: World,
    script: Kind,
    slot: Slot<Value>,
}

#[derive(Clone)]
enum Kind {
    /// An agent's own code, tried as an expression and then as statements.
    Eval(String),
    /// Those statements.
    Statements(String),
    /// The body of an async function of `fuxxArgs`, and that.
    Function(String, String),
}

type Waiting = (&'static str, Value, Box<dyn FnOnce(Result<Value, String>)>);

/// A page of the one Chrome. Dropping it closes the page, and what still waits answers `browser closed`.
pub struct ChromiumPage(Rc<Inner>);

struct Inner {
    this: Weak<Inner>,
    chromium: Chromium,
    keep_data: bool,
    /// Another program opened it: it is that one's, and fuxx only shows it.
    guest: bool,
    helper: RefCell<Rc<Helper>>,
    /// The page in Chrome; none until it is made.
    target: RefCell<Option<(String, SessionId)>>,
    /// It is up, and takes calls.
    ready: Cell<bool>,
    model: RefCell<PageModel>,
    network: RefCell<Log>,
    /// Calls for the page until it is there.
    waiting: RefCell<Vec<Waiting>>,
    /// Scripts for a world until it is there.
    runs: RefCell<Vec<Run>>,
    pending: Pending,
    events: RefCell<Option<UnboundedSender<EngineEvent>>>,
    look: Cell<Look>,
    /// The screen it is shown as on; none: its tab.
    device: Cell<Option<Device>>,
    /// Whether its tab shows, and whether fuxx's window can be seen at all.
    shows: Cell<bool>,
    seen: Cell<bool>,
    /// The most pixels its pictures are asked for in; none while it doesn't show.
    streaming: Cell<Option<(u32, u32)>>,
    newest: RefCell<Newest<Seen>>,
    drawer: RefCell<Option<UnboundedSender<Comes>>>,
    /// Read from the network, not from memory, until the page has stopped (`show_again`).
    afresh: Cell<bool>,
}

impl ChromiumPage {
    /// A new, empty page: with Chrome's saved cookies and logins, or (`keep_data` off) the run's, which nothing saves.
    pub fn new(chromium: Chromium, keep_data: bool, mtm: MainThreadMarker) -> Self {
        let page = Self::unmade(chromium, keep_data, false, mtm);
        page.0.begin();
        page
    }

    /// The page another program opened as `target`; none when it is gone. It isn't saved, and goes with its tab.
    pub fn of_guest(chromium: Chromium, target: &str, mtm: MainThreadMarker) -> Option<Self> {
        let helper = chromium.running().filter(|h| h.has_guest(target))?;
        let page = Self::unmade(chromium, false, true, mtm);
        page.0.attaches(&helper, target.to_string());
        Some(page)
    }

    fn unmade(chromium: Chromium, keep_data: bool, guest: bool, mtm: MainThreadMarker) -> Self {
        let helper = chromium.helper();
        let inner = Rc::new_cyclic(|this| Inner {
            this: this.clone(),
            chromium,
            keep_data,
            guest,
            helper: RefCell::new(helper),
            target: RefCell::default(),
            ready: Cell::new(false),
            model: RefCell::default(),
            network: RefCell::default(),
            waiting: RefCell::default(),
            runs: RefCell::default(),
            pending: Pending::default(),
            events: RefCell::default(),
            look: Cell::new(Look {
                size: UNPLACED,
                zoom: 1.0,
                dark: system_is_dark(mtm),
            }),
            device: Cell::new(None),
            shows: Cell::new(false),
            seen: Cell::new(true),
            streaming: Cell::new(None),
            newest: RefCell::default(),
            drawer: RefCell::default(),
            afresh: Cell::new(false),
        });
        Self(inner)
    }

    /// Tell `events` about the page's navigations, questions and what fuxx's scripts say in it.
    pub fn listen(&self, events: UnboundedSender<EngineEvent>) {
        self.0.events.replace(Some(events));
    }

    /// Tell `drawer` of what comes, its pictures while it shows.
    /// fuxx's window can be seen, or can't: then nothing is drawn, so nobody else stops the stream.
    pub(super) fn window_is_seen(&self, seen: bool) {
        self.0.seen.set(seen);
        self.0.streams(self.0.shows.get());
    }

    pub(super) fn drawn_by(&self, drawer: UnboundedSender<Comes>) {
        self.0.drawn_by(drawer);
    }

    /// Its newest picture, how large it was in CSS pixels, and how large one of those is on its screen, if that isn't drawn yet.
    pub(super) fn draws(&self) -> Option<(Picture, (f64, f64), f64)> {
        let seen = self.0.draws()?;
        Some((seen.picture?, seen.size, seen.scale))
    }

    /// How many points one of its CSS pixels is.
    pub(super) fn zoomed(&self) -> f64 {
        self.0.look.get().zoom
    }

    /// `option` of the list it asked about last, in `world`, is chosen; none: it was closed.
    pub(super) fn chooses(&self, option: Option<usize>, world: u64) {
        let chooses = json!({
            "functionDeclaration": "(option) => globalThis.fuxxChooses(option)",
            "arguments": [{ "value": option }],
            "executionContextId": world,
        });
        self.0.tell("Runtime.callFunctionOn", chooses);
    }

    /// What a person did to it.
    pub fn input(&self, call: Call) {
        self.0.tell(call.method, call.params);
    }
}

impl Drop for ChromiumPage {
    fn drop(&mut self) {
        let inner = &self.0;
        inner.pending.give_up();
        inner.events.take();
        if let Some((target, session)) = inner.target.take() {
            let helper = inner.helper.borrow();
            helper.forgets(&session);
            helper.tell(None, "Target.closeTarget", json!({ "targetId": target }));
        }
    }
}

impl Inner {
    /// Ask the page's session for `method`, once it is up.
    fn call(
        &self,
        method: &'static str,
        params: Value,
        then: impl FnOnce(Result<Value, String>) + 'static,
    ) {
        let session = self.target.borrow().as_ref().map(|(_, s)| s.clone());
        match session.filter(|_| self.ready.get()) {
            Some(session) => {
                let helper = self.helper.borrow().clone();
                helper.call(Some(&session), method, params, then);
            }
            None => {
                let call = (method, params, Box::new(then) as Box<_>);
                self.waiting.borrow_mut().push(call);
            }
        }
    }

    fn tell(&self, method: &'static str, params: Value) {
        self.call(method, params, |_| {});
    }

    fn say(&self, event: EngineEvent) {
        if let Some(events) = &*self.events.borrow() {
            let _ = events.unbounded_send(event);
        }
    }

    /// Send it to `url`. Whatever it asks is answered No: nothing in it moves until then.
    fn goes_to(&self, url: &str) {
        self.dismisses();
        self.starts_again();
        self.model.borrow_mut().leaves(Some(url));
        let this = self.this.clone();
        self.call("Page.navigate", json!({ "url": url }), move |answer| {
            if let Some(page) = this.upgrade() {
                page.model.borrow_mut().sent(&answer);
                page.say(EngineEvent::Changed);
            }
        });
        self.say(EngineEvent::Changed);
    }

    /// It is loaded again, or goes to the history's entry `by` steps away.
    fn moves(&self, method: &'static str, params: Value) {
        self.dismisses();
        self.model.borrow_mut().leaves(None);
        let this = self.this.clone();
        self.call(method, params, move |answer| {
            if let (Err(_), Some(page)) = (answer, this.upgrade()) {
                page.model.borrow_mut().halts();
                page.say(EngineEvent::Changed);
            }
        });
        self.say(EngineEvent::Changed);
    }

    fn steps(&self, by: isize) {
        let entry = self.model.borrow().entry(by);
        if let Some(id) = entry {
            self.moves("Page.navigateToHistoryEntry", json!({ "entryId": id }));
        }
    }

    /// Chrome is gone: a new one, and the page anew in it.
    fn starts_again(&self) -> bool {
        if !self.helper.borrow().is_gone() {
            return false;
        }
        self.target.take();
        self.ready.set(false);
        self.streaming.set(None);
        self.model.take();
        self.network.borrow_mut().chrome_goes();
        self.helper.replace(self.chromium.helper());
        self.begin();
        true
    }

    fn dismisses(&self) {
        self.replies(&Reply::Dismiss);
    }

    fn replies(&self, reply: &Reply) {
        let answer = self.model.borrow_mut().replied(reply, Instant::now());
        if let Some(answer) = answer {
            self.tell("Page.handleJavaScriptDialog", answer);
            self.say(EngineEvent::Asked);
        }
    }

    /// Run `run` once its world is there: at once, or when the next page is.
    fn runs(&self, run: Run) {
        // An agent told that its own code failed doesn't want it to run on whatever page comes next.
        let agents = matches!(run.script, Kind::Eval(_) | Kind::Statements(_));
        if agents && !is_wanted(&run.slot) {
            return;
        }
        let world = {
            let model = self.model.borrow();
            let world = model.world(run.world == World::Fuxx).map(str::to_string);
            match (world, model.error()) {
                (Some(world), _) => world,
                // Nothing will come by itself.
                (None, Some(why)) => return answer(&run.slot, Err(why.to_string())),
                (None, None) => {
                    drop(model);
                    self.runs.borrow_mut().push(run);
                    return;
                }
            }
        };
        let (method, mut params) = match &run.script {
            Kind::Eval(js) => (
                "Runtime.evaluate",
                json!({ "expression": scripts::eval_expression_js(js) }),
            ),
            Kind::Statements(js) => (
                "Runtime.evaluate",
                json!({ "expression": scripts::eval_statements_js(js) }),
            ),
            Kind::Function(body, args) => (
                "Runtime.callFunctionOn",
                json!({
                    "functionDeclaration": format!("async function (fuxxArgs) {{\n{body}\n}}"),
                    "arguments": [{ "value": args }],
                    "awaitPromise": true,
                }),
            ),
        };
        params["uniqueContextId"] = world.into();
        params["returnByValue"] = true.into();
        let this = self.this.clone();
        self.call(method, params, move |said| {
            if let Some(page) = this.upgrade() {
                page.answered(run, said);
            }
        });
    }

    fn answered(&self, mut run: Run, said: Result<Value, String>) {
        let said = match said {
            Ok(said) => said,
            // Its world went before it could begin: nothing of it ran.
            Err(why) if why.contains("uniqueContextId not found") => return self.runs(run),
            Err(_) => return answer(&run.slot, Err(LEFT.to_string())),
        };
        let threw = &said["exceptionDetails"];
        if threw.is_null() {
            let text = said["result"]["value"].as_str().map(str::to_string);
            let text = text.ok_or_else(|| "the page's answer isn't text".to_string());
            return answer_text(&run.slot, text);
        }
        if let Kind::Eval(js) = &run.script
            && threw["exception"]["className"] == "SyntaxError"
        {
            // The expression form didn't parse, so nothing ran.
            run.script = Kind::Statements(js.clone());
            return self.runs(run);
        }
        let what = threw["exception"]["description"].as_str();
        let what = what.or(threw["text"].as_str()).unwrap_or_default();
        let what = what.lines().next().unwrap_or_default();
        answer(&run.slot, Err(format!("the script failed: {what}")));
    }

    /// What fuxx draws over the page is out of sight, or back; nobody waits for it.
    fn hides_layer(&self, hides: bool) {
        let world = self.model.borrow().world(true).map(str::to_string);
        if let Some(world) = world {
            let script = json!({ "expression": pick::hide_js(hides), "uniqueContextId": world });
            self.tell("Runtime.evaluate", script);
        }
    }

    /// A picture of `rect` of what shows, `view` being where that is on the page.
    fn takes_picture(&self, rect: Option<PageRect>, view: &Value, slot: Slot<Vec<u8>>) {
        let number = |of: &str| view["cssVisualViewport"][of].as_f64().unwrap_or_default();
        let mut params = json!({ "format": "png" });
        if let Some(rect) = rect {
            let (width, height) = (number("clientWidth"), number("clientHeight"));
            let Some(part) = rect.on_screen(1.0, width, height) else {
                return answer(&slot, Err(OFF_SCREEN.to_string()));
            };
            // Chrome counts from the page's own top left.
            params["clip"] = json!({
                "x": part.x + number("pageX"),
                "y": part.y + number("pageY"),
                "width": part.width,
                "height": part.height,
                "scale": 1,
            });
        }
        self.hides_layer(true);
        let this = self.this.clone();
        self.call("Page.captureScreenshot", params, move |shot| {
            // Only now: Chrome takes the picture a while after it is asked.
            if let Some(page) = this.upgrade() {
                page.hides_layer(false);
            }
            let shot = shot.map_err(|why| format!("the screenshot failed: {why}"));
            answer_from(&slot, move || {
                let data = shot?["data"].as_str().and_then(from_base64);
                data.ok_or_else(|| "the screenshot came back empty".to_string())
            });
        });
    }

    /// The page has stopped loading: its title and history, before anyone is told.
    fn stopped(&self) {
        if self.afresh.replace(false) {
            self.caches(true);
        }
        let this = self.this.clone();
        self.call("Page.getNavigationHistory", json!({}), move |history| {
            if let Some(page) = this.upgrade() {
                page.model.borrow_mut().settles(history.ok().as_ref());
                page.say(EngineEvent::Changed);
            }
        });
    }

    fn caches(&self, caches: bool) {
        let disabled = json!({ "cacheDisabled": !caches });
        self.tell("Network.setCacheDisabled", disabled);
    }

    /// Chrome holds a page's or a frame's way to a file until this.
    fn decides(&self, paused: &Value) {
        let url = paused["request"]["url"].as_str().unwrap_or_default();
        let id = &paused["requestId"];
        if may_navigate(url) {
            self.tell("Fetch.continueRequest", json!({ "requestId": id }));
        } else {
            let refused = json!({ "requestId": id, "errorReason": "Aborted" });
            self.tell("Fetch.failRequest", refused);
        }
    }

    /// Nothing in the page answers any more.
    fn gives_up(&self, why: &str) {
        for run in self.runs.take() {
            answer(&run.slot, Err(why.to_string()));
        }
        self.pending.give_up();
        self.say(EngineEvent::Asked);
        self.say(EngineEvent::Changed);
    }
}

impl Listens for Inner {
    fn hears(&self, method: &str, params: &Value) {
        if method == "Fetch.requestPaused" {
            return self.decides(params);
        }
        self.network.borrow_mut().hears(method, params);
        let heard = self
            .model
            .borrow_mut()
            .hears(method, params, Instant::now());
        match heard {
            None => {}
            Some(Heard::Changed) => self.say(EngineEvent::Changed),
            Some(Heard::Hands(told)) => self.tells_drawer(Comes::Told(told)),
            Some(Heard::Arrived { awake }) => {
                self.tells_drawer(Comes::Left);
                if awake {
                    self.say(EngineEvent::Said(pick::left()));
                }
                self.say(EngineEvent::Changed);
            }
            Some(Heard::Stopped) => self.stopped(),
            Some(Heard::World) => {
                for run in self.runs.take() {
                    self.runs(run);
                }
            }
            Some(Heard::Asked) => self.say(EngineEvent::Asked),
            Some(Heard::Answers(accept)) => {
                let answer = json!({ "accept": accept });
                self.tell("Page.handleJavaScriptDialog", answer);
            }
            Some(Heard::Said(said)) => self.say(EngineEvent::Said(said)),
            Some(Heard::Reads { id, url }) => self.reads(id, &url),
            // Another's opens a page of its own.
            Some(Heard::Opens(_)) if self.guest => {}
            Some(Heard::Opens(url)) => self.goes_to(&url),
            Some(Heard::Crashed) => self.gives_up("the page crashed"),
        }
    }

    fn sees(&self, seen: Seen) {
        self.has(seen);
    }

    fn loses_chrome(&self, why: &str) {
        self.model.borrow_mut().ends(why);
        self.network.borrow_mut().chrome_goes();
        self.waiting.take();
        self.gives_up(why);
    }
}

impl ChromiumPage {
    /// Its Chrome is gone; its next address or a reload starts another.
    pub fn chrome_is_gone(&self) -> bool {
        self.0.helper.borrow().is_gone()
    }

    pub fn is_on(&self, chromium: &Chromium) -> bool {
        self.0.chromium.is(chromium)
    }

    pub fn chromium(&self) -> &Chromium {
        &self.0.chromium
    }

    /// Where another program can speak to its Chrome: a WebSocket's address, on this Mac only, with a secret in it.
    pub fn door(&self) -> Answer<String> {
        let (slot, rx) = self.0.pending.pend();
        self.0.helper.borrow().opens_door(slot);
        rx
    }

    /// Another's page is gone already.
    pub fn went(&self) {
        self.0.ready.set(false);
        if let Some((_, session)) = self.0.target.take() {
            self.0.helper.borrow().forgets(&session);
        }
    }
}

impl Engine for ChromiumPage {
    fn load(&self, url: &str) {
        self.0.goes_to(url);
    }

    fn show_again(&self, url: &str) {
        let page = &self.0;
        let same = same_local_page(page.model.borrow().url(), url);
        page.afresh.set(true);
        page.goes_to(url);
        page.caches(false);
        if same {
            // Only what follows `#` may differ, so that just scrolled there.
            page.moves("Page.reload", json!({ "ignoreCache": true }));
        }
    }

    fn back(&self) {
        self.0.steps(-1);
    }

    fn forward(&self) {
        self.0.steps(1);
    }

    fn reload(&self) {
        let page = &self.0;
        if page.helper.borrow().is_gone() {
            let url = page.model.borrow().comes_back_to().to_string();
            page.goes_to(&url);
        } else {
            page.moves("Page.reload", json!({}));
        }
    }

    fn stop(&self) {
        self.0.dismisses();
        self.0.model.borrow_mut().halts();
        self.0.tell("Page.stopLoading", json!({}));
    }

    fn dialog(&self) -> Option<Dialog> {
        self.0.model.borrow().dialog().cloned()
    }

    fn reply(&self, reply: Reply) {
        self.0.replies(&reply);
    }

    fn state(&self) -> PageState {
        let model = self.0.model.borrow();
        PageState {
            url: model.url().to_string(),
            title: model.title().to_string(),
            loading: model.loading(),
            error: model.error().map(str::to_string),
        }
    }

    fn can_go(&self) -> (bool, bool) {
        self.0.model.borrow().can_go()
    }

    fn requested(&self) -> Option<String> {
        self.0.model.borrow().requested().map(str::to_string)
    }

    fn keeps_data(&self) -> bool {
        self.0.keep_data
    }

    fn zoom(&self) -> f64 {
        self.0.look.get().zoom
    }

    fn set_zoom(&self, zoom: f64) {
        let look = self.0.look.get();
        self.0.look.set(Look { zoom, ..look });
        self.0.lays_out();
    }

    fn eval(&self, js: &str) -> Answer<Value> {
        let (slot, rx) = self.0.pending.pend();
        self.0.runs(Run {
            world: World::Page,
            script: Kind::Eval(js.to_string()),
            slot,
        });
        rx
    }

    fn call(&self, world: World, body: &str, args: &Map<String, Value>) -> Answer<Value> {
        let (slot, rx) = self.0.pending.pend();
        let body = scripts::call_js(body, args.keys().map(String::as_str));
        let args = Value::Object(args.clone()).to_string();
        self.0.runs(Run {
            world,
            script: Kind::Function(body, args),
            slot,
        });
        rx
    }

    fn screenshot(&self, rect: Option<PageRect>) -> Answer<Vec<u8>> {
        let (slot, rx) = self.0.pending.pend();
        let this = self.0.this.clone();
        self.0
            .call("Page.getLayoutMetrics", json!({}), move |view| {
                let Some(page) = this.upgrade() else { return };
                match view {
                    Ok(view) => page.takes_picture(rect, &view, slot),
                    Err(why) => answer(&slot, Err(format!("the screenshot failed: {why}"))),
                }
            });
        rx
    }

    fn requests(&self, after: u64) -> Option<(u64, Vec<Request>)> {
        Some(self.0.network.borrow().requests(after))
    }

    fn request(&self, number: u64) -> Answer<Value> {
        let (slot, rx) = self.0.pending.pend();
        self.0.gives_request(number, slot);
        rx
    }

    fn device(&self, device: Option<Device>) -> Answer<Value> {
        let (slot, rx) = self.0.pending.pend();
        self.0.takes_device(device, slot);
        rx
    }
}

impl Surface for ChromiumPage {
    fn page(&self) -> &dyn Engine {
        self
    }

    fn place(&self, bounds: Bounds<Pixels>, _: Pixels, hidden: bool) {
        let points = |p: Pixels| f64::from(f32::from(p));
        let size = (points(bounds.size.width), points(bounds.size.height));
        let look = self.0.look.get();
        if !hidden && look.size != size {
            self.0.look.set(Look { size, ..look });
            self.0.lays_out();
        }
        self.0.streams(!hidden);
    }

    fn hide(&self) {
        self.0.streams(false);
    }

    fn remove(&self) {
        self.hide();
        self.stop();
    }

    fn has_keyboard(&self) -> bool {
        false
    }

    fn take_keyboard(&self) -> bool {
        false
    }

    fn give_keyboard_back(&self) -> bool {
        false
    }

    fn clicked_at(&self) -> Option<Point<Pixels>> {
        None
    }

    fn settle_click(&self) {}

    fn follow_appearance(&self) {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let (dark, look) = (system_is_dark(mtm), self.0.look.get());
        if look.dark != dark {
            self.0.look.set(Look { dark, ..look });
            self.0.takes_colours();
        }
    }

    fn drawn(self: Rc<Self>) -> Option<Rc<ChromiumPage>> {
        Some(self)
    }

    /// A browser window draws with WebKit alone.
    fn into_window(self: Rc<Self>) -> Result<Page, Rc<dyn Surface>> {
        Err(self)
    }
}
