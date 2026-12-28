//! A web page fuxx drives (M10c): a `WKWebView` in a browser window or over a pane, through objc2: loading it,
//! running scripts in it, a picture of it, and when it has settled.
//!
//! Every WebKit and AppKit call runs on the main thread (a [`Page`] can't leave it). WebKit answers scripts and
//! screenshots through completion blocks, also on the main thread; each answer goes into a channel the caller awaits
//! from a GPUI task, so nothing ever blocks the run loop waiting for a page.
//!
//! `answers` is what WebKit's answers mean, `data` where pages keep cookies and logins, `delegate` what WebKit tells.
//! Must not: know who asked for the page (a tab, a window, an agent).

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::{Rc, Weak};

use block2::RcBlock;
use futures::channel::mpsc::UnboundedSender;
use futures::channel::oneshot;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, msg_send, sel};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
    NSApplication, NSImage,
};
use objc2_foundation::{
    NSArray, NSDictionary, NSError, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString, ns_string,
};
use objc2_web_kit::{
    WKContentWorld, WKSnapshotConfiguration, WKUserScript, WKUserScriptInjectionTime, WKWebView,
    WKWebViewConfiguration,
};
use serde_json::{Map, Value};

use fuxx_browser::pick::{self, PageRect};
use fuxx_browser::scripts;
use fuxx_ui::platform::png::png_bytes;
use fuxx_ui::platform::web_answer::CLOSED;

use crate::engine::{Answer, Engine, EngineEvent, PageState, World};

use answers::{Slot, Unanswered, answer, answers_to, evaluate, is_syntax_error, script_answer};
use data::data_store;
use delegate::{BrowserDelegate, navigate};

pub(crate) mod answers;
mod data;
pub(crate) mod delegate;

pub use data::forget_saved_data;

/// A web page fuxx drives: a web view (in a browser window, or in a pane of fuxx's window), its
/// delegate, and the scripts and screenshots WebKit hasn't answered yet. Main thread only.
/// Dropping it stops the page, and every script or screenshot still waiting answers `browser
/// closed`.
pub struct Page {
    pub(crate) view: Retained<WKWebView>,
    /// The web view's delegates (it holds them weakly, so it lives here).
    pub(crate) delegate: Retained<BrowserDelegate>,
    /// Whether it was made with `browser-keep-data` on (it uses the saved data store).
    keep_data: bool,
    /// Scripts and screenshots WebKit hasn't answered yet.
    pending: RefCell<Vec<Weak<dyn Unanswered>>>,
}

impl Page {
    /// What a page's web view is made with: the data store `keep_data` picks (see `data_store`)
    /// a `window.open` that loads in the same view, and the picker's guard.
    pub fn configuration(
        keep_data: bool,
        mtm: MainThreadMarker,
    ) -> Retained<WKWebViewConfiguration> {
        // SAFETY: main thread (the marker); plain WebKit set-up with valid arguments.
        unsafe {
            let config = WKWebViewConfiguration::new(mtm);
            config.setWebsiteDataStore(&data_store(keep_data, mtm));
            let shim = WKUserScript::initWithSource_injectionTime_forMainFrameOnly(
                mtm.alloc(),
                &NSString::from_str(scripts::window_open_shim()),
                WKUserScriptInjectionTime::AtDocumentStart,
                true,
            );
            config.userContentController().addUserScript(&shim);
            let guard = WKUserScript::initWithSource_injectionTime_forMainFrameOnly_inContentWorld(
                mtm.alloc(),
                &NSString::from_str(pick::guard_js()),
                WKUserScriptInjectionTime::AtDocumentStart,
                true,
                &content_world(World::Fuxx, mtm),
            );
            config.userContentController().addUserScript(&guard);
            config
        }
    }

    /// Take on `view`, made with `configuration(keep_data)`: its delegates, and Safari's Web
    /// Inspector where macOS allows it (13.3 and later).
    pub fn new(view: Retained<WKWebView>, keep_data: bool, mtm: MainThreadMarker) -> Page {
        let delegate = BrowserDelegate::new(mtm);
        // SAFETY: main thread; the delegate is kept alive by the `Page`, which clears both
        // delegate links before it goes.
        unsafe {
            if view.respondsToSelector(sel!(setInspectable:)) {
                view.setInspectable(true);
            }
            view.setUIDelegate(Some(ProtocolObject::from_ref(&*delegate)));
            view.setNavigationDelegate(Some(ProtocolObject::from_ref(&*delegate)));
            // Held strongly by the controller, unlike the two above: `Drop` takes it out.
            view.configuration()
                .userContentController()
                .addScriptMessageHandler_contentWorld_name(
                    ProtocolObject::from_ref(&*delegate),
                    &content_world(World::Fuxx, mtm),
                    &NSString::from_str(FUXX),
                );
        }
        for key in WATCHED {
            let key = NSString::from_str(key);
            // SAFETY: main thread; the delegate outlives the observation (`Drop` removes it
            // before the delegate can go). No options, no context.
            let _: () = unsafe {
                msg_send![
                    &*view,
                    addObserver: &*delegate,
                    forKeyPath: &*key,
                    options: 0usize,
                    context: std::ptr::null_mut::<c_void>()
                ]
            };
        }
        Page {
            view,
            delegate,
            keep_data,
            pending: RefCell::new(Vec::new()),
        }
    }

    /// Tell `events` (or, with none, no one) about each navigation.
    pub(crate) fn set_events(&self, events: Option<UnboundedSender<EngineEvent>>) {
        self.delegate.ivars().events.replace(events);
    }

    /// Keep `tx` where both its completion block and `drop` can answer it, first come first
    /// served.
    fn pend<T: 'static>(&self, tx: oneshot::Sender<Result<T, String>>) -> Slot<T> {
        let slot: Slot<T> = Rc::new(Cell::new(Some(tx)));
        let mut pending = self.pending.borrow_mut();
        // Answered requests are gone (WebKit released their blocks): forget them.
        pending.retain(|request| request.strong_count() > 0);
        let request: Weak<dyn Unanswered> = Rc::downgrade(&slot) as Weak<_>;
        pending.push(request);
        slot
    }
}

impl Engine for Page {
    fn load(&self, url: &str) {
        navigate(&self.view, &self.delegate, url);
    }

    fn eval(&self, js: &str) -> Answer<Value> {
        let (tx, rx) = oneshot::channel();
        let slot = self.pend(tx);
        let statements = scripts::eval_statements_js(js);
        // Weak: a block WebKit never calls must not keep the view alive.
        let view = objc2::rc::Weak::from_retained(&self.view);
        let block = RcBlock::new(move |result: *mut AnyObject, error: *mut NSError| {
            // SAFETY: WebKit passes a valid object or nil for each.
            match unsafe { (result.as_ref(), error.as_ref()) } {
                // The expression form didn't parse, so nothing ran: try it as statements. Any
                // other failure may come after the code ran, and is never run again.
                (_, Some(error)) if is_syntax_error(error) => match view.load() {
                    Some(view) => evaluate(&view, &statements, slot.clone()),
                    None => answer(&slot, Err(CLOSED.to_string())),
                },
                (result, error) => answer(&slot, script_answer(result, error)),
            }
        });
        let script = NSString::from_str(&scripts::eval_expression_js(js));
        // SAFETY: main thread; WebKit copies the block and calls it once, on the main thread.
        unsafe {
            self.view
                .evaluateJavaScript_completionHandler(&script, Some(&block))
        };
        rx
    }

    fn run_script(&self, script: &str) -> Answer<Value> {
        let (tx, rx) = oneshot::channel();
        let script = scripts::eval_expression_js(script);
        evaluate(&self.view, &script, self.pend(tx));
        rx
    }

    fn state(&self) -> PageState {
        // SAFETY: main thread; plain property reads.
        let (url, title, loading) = unsafe {
            (
                self.view.URL().and_then(|u| u.absoluteString()),
                self.view.title(),
                self.view.isLoading(),
            )
        };
        let url = url.map(|u| u.to_string()).unwrap_or_default();
        let error = load_error(
            self.delegate.ivars().requested.borrow().as_deref(),
            &url,
            loading,
            self.delegate.ivars().failure.borrow().as_deref(),
        );
        PageState {
            url,
            title: title.map(|t| t.to_string()).unwrap_or_default(),
            loading,
            error,
        }
    }

    fn can_go(&self) -> (bool, bool) {
        // SAFETY: main thread; plain property reads.
        unsafe { (self.view.canGoBack(), self.view.canGoForward()) }
    }

    fn requested(&self) -> Option<String> {
        self.delegate.ivars().requested.borrow().clone()
    }

    fn call(&self, world: World, body: &str, args: &Map<String, Value>) -> Answer<Value> {
        let (tx, rx) = oneshot::channel();
        let block = answers_to(self.pend(tx));
        let body = scripts::call_js(body, args.keys().map(String::as_str));
        let args = Value::Object(args.clone()).to_string();
        let args: Retained<AnyObject> =
            Retained::into_super(Retained::into_super(NSString::from_str(&args)));
        let args = NSDictionary::from_slices(&[ns_string!("fuxxArgs")], &[&*args]);
        let world = content_world(world, MainThreadMarker::from(&*self.view));
        // SAFETY: main thread; text for text arguments; no frame means the main one; WebKit copies the block and calls
        // it once, on the main thread.
        unsafe {
            self.view
                .callAsyncJavaScript_arguments_inFrame_inContentWorld_completionHandler(
                    &NSString::from_str(&body),
                    Some(&args),
                    None,
                    &world,
                    Some(&block),
                )
        };
        rx
    }

    fn screenshot(&self, rect: Option<PageRect>) -> Answer<Vec<u8>> {
        let (tx, rx) = oneshot::channel();
        let slot = self.pend(tx);
        // SAFETY: main thread; a configuration's own initialiser and a plain property write.
        let part = rect.map(|rect| unsafe {
            let config = WKSnapshotConfiguration::new(MainThreadMarker::from(&*self.view));
            on_screen(rect, self.zoom(), self.view.bounds().size).map(|rect| {
                config.setRect(rect);
                config
            })
        });
        if let Some(None) = part {
            answer(&slot, Err(OFF_SCREEN.to_string()));
            return rx;
        }
        let part = part.flatten();
        let block = RcBlock::new(move |image: *mut NSImage, error: *mut NSError| {
            // SAFETY: WebKit passes a valid object or nil for each.
            let shot = match unsafe { (image.as_ref(), error.as_ref()) } {
                (_, Some(error)) => Err(format!(
                    "the screenshot failed: {}",
                    error.localizedDescription()
                )),
                (Some(image), None) => png_bytes(image),
                (None, None) => Err("the screenshot came back empty".to_string()),
            };
            answer(&slot, shot);
        });
        // SAFETY: main thread; no configuration means the whole visible view.
        unsafe {
            self.view
                .takeSnapshotWithConfiguration_completionHandler(part.as_deref(), &block)
        };
        rx
    }

    fn back(&self) {
        self.delegate.ivars().failure.take();
        // SAFETY: main thread.
        unsafe { self.view.goBack() };
    }

    fn forward(&self) {
        self.delegate.ivars().failure.take();
        // SAFETY: main thread.
        unsafe { self.view.goForward() };
    }

    fn reload(&self) {
        self.delegate.ivars().failure.take();
        // SAFETY: main thread.
        unsafe { self.view.reload() };
    }

    fn stop(&self) {
        // SAFETY: main thread.
        unsafe { self.view.stopLoading() };
    }

    fn keeps_data(&self) -> bool {
        self.keep_data
    }

    fn zoom(&self) -> f64 {
        // SAFETY: main thread; a plain property read.
        unsafe { self.view.pageZoom() }
    }

    fn set_zoom(&self, zoom: f64) {
        // SAFETY: main thread; a plain property write, of a positive zoom.
        unsafe { self.view.setPageZoom(zoom) };
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        for request in self.pending.take() {
            if let Some(request) = request.upgrade() {
                request.give_up();
            }
        }
        self.delegate.ivars().events.take();
        for key in WATCHED {
            let key = NSString::from_str(key);
            // SAFETY: main thread; the observation `new` added.
            let _: () = unsafe {
                msg_send![&*self.view, removeObserver: &*self.delegate, forKeyPath: &*key]
            };
        }
        // SAFETY: main thread (a `Page` never leaves it).
        unsafe {
            self.view.stopLoading();
            self.view.setUIDelegate(None);
            self.view.setNavigationDelegate(None);
            self.view
                .configuration()
                .userContentController()
                .removeScriptMessageHandlerForName_contentWorld(
                    &NSString::from_str(FUXX),
                    &content_world(World::Fuxx, MainThreadMarker::from(&*self.view)),
                );
        }
    }
}

/// The error for a picture of a part of the page that isn't on screen.
const OFF_SCREEN: &str = "that part of the page isn't on screen";

/// The name of fuxx's world, and of the channel its scripts speak through there.
const FUXX: &str = "fuxx";

/// WebKit's world for `world`.
fn content_world(world: World, mtm: MainThreadMarker) -> Retained<WKContentWorld> {
    // SAFETY: main thread (the marker); plain WebKit class methods.
    unsafe {
        match world {
            World::Page => WKContentWorld::pageWorld(mtm),
            World::Fuxx => WKContentWorld::worldWithName(&NSString::from_str(FUXX), mtm),
        }
    }
}

/// `rect` of a page (CSS pixels) as a part of its view, `view` points large, at `zoom`: whole points, cut to the view;
/// none when nothing of it is on screen.
fn on_screen(rect: PageRect, zoom: f64, view: NSSize) -> Option<NSRect> {
    let edge = |at: f64, most: f64| at.clamp(0.0, most);
    let left = edge((rect.x * zoom).floor(), view.width);
    let top = edge((rect.y * zoom).floor(), view.height);
    let right = edge(((rect.x + rect.width) * zoom).ceil(), view.width);
    let bottom = edge(((rect.y + rect.height) * zoom).ceil(), view.height);
    (right > left && bottom > top).then(|| {
        NSRect::new(
            NSPoint::new(left, top),
            NSSize::new(right - left, bottom - top),
        )
    })
}

/// What a page's web view is watched for (key-value observing): a change to any of them is a
/// `EngineEvent::Changed`. `pushState`, `#fragment` links and a title set after load change these
/// with no navigation.
const WATCHED: [&str; 5] = ["URL", "title", "canGoBack", "canGoForward", "loading"];

/// The page keeps macOS's light or dark (its `prefers-color-scheme`, what agents see), not
/// fuxx's: the web view's own appearance overrides its window's. macOS's is the app's effective
/// appearance (neither GPUI nor fuxx sets the app's own). A property read, with no observer to
/// keep and let go of, so it is followed whenever the page's bar is brought up to date.
pub(crate) fn follow_system_appearance(view: &WKWebView, mtm: MainThreadMarker) {
    let app = NSApplication::sharedApplication(mtm);
    // SAFETY: AppKit's own appearance names.
    let names = unsafe { [NSAppearanceNameAqua, NSAppearanceNameDarkAqua] };
    let Some(system) = app
        .effectiveAppearance()
        .bestMatchFromAppearancesWithNames(&NSArray::from_slice(&names))
    else {
        return;
    };
    if view.appearance().map(|a| a.name()).as_deref() != Some(&*system) {
        view.setAppearance(NSAppearance::appearanceNamed(&system).as_deref());
    }
}

/// Once nothing is loading: `the page failed to load: <reason>` with WebKit's reason for the
/// last failed navigation, or (with no reason, as for an address NSURL can't read) with the
/// requested address when the browser still shows no page.
fn load_error(
    requested: Option<&str>,
    url: &str,
    loading: bool,
    failure: Option<&str>,
) -> Option<String> {
    if loading {
        return None;
    }
    if let Some(reason) = failure {
        return Some(format!("the page failed to load: {reason}"));
    }
    let requested = requested?;
    let blank = url.is_empty() || url == "about:blank";
    blank.then(|| format!("the page failed to load: {requested}"))
}

#[cfg(test)]
#[path = "page_tests.rs"]
mod tests;
