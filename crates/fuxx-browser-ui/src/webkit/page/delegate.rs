//! What WebKit tells about a page: a navigation started, arrived or failed, a new window asked for, its window closed.
//! Must not: act on it beyond saying so and keeping the bar current.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use futures::channel::mpsc::UnboundedSender;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::NSWindowDelegate;
use objc2_foundation::{
    NSError, NSNotification, NSObject, NSObjectProtocol, NSString, NSURL, NSURLErrorCancelled,
    NSURLRequest,
};
use objc2_web_kit::{
    WKFrameInfo, WKNavigation, WKNavigationAction, WKNavigationActionPolicy, WKNavigationDelegate,
    WKScriptMessage, WKScriptMessageHandler, WKUIDelegate, WKUserContentController, WKWebView,
    WKWebViewConfiguration, WKWindowFeatures,
};

use super::dialog::{Asking, Block};
use crate::engine::EngineEvent;
use crate::window::bar::TopBar;
use fuxx_browser::dialog::Asks;

/// Go to `url` (already normalised) in `view`, whose delegate is `page`: a `load`, or Enter in
/// the address field. An address NSURL can't read loads nothing (the page stays) and is the
/// error.
pub(crate) fn navigate(view: &WKWebView, page: &BrowserDelegate, url: &str) {
    page.ivars().requested.replace(Some(url.to_string()));
    page.ivars().failure.take();
    page.ivars().again.take();
    page.stop_asking(false);
    match NSURL::URLWithString(&NSString::from_str(url)) {
        // SAFETY: main thread; the view copies the request.
        Some(address) => unsafe {
            view.loadRequest(&NSURLRequest::requestWithURL(&address));
        },
        None => {
            let failure = Some("not a valid address".to_string());
            page.ivars().failure.replace(failure);
        }
    }
}

/// What the browser's delegate keeps.
#[derive(Default)]
pub(crate) struct DelegateState {
    /// Told about each navigation and each change to the page (a browser tab's).
    pub(crate) events: RefCell<Option<UnboundedSender<EngineEvent>>>,
    /// A browser window's bar, brought up to date on each change to the page.
    pub(crate) bar: RefCell<Option<objc2::rc::Weak<TopBar>>>,
    /// The window has closed.
    pub(crate) closed: Cell<bool>,
    /// The address the last `load` (or the address field) asked for: a page that never came is
    /// a failed load.
    pub(crate) requested: RefCell<Option<String>>,
    /// Why the last navigation failed (cleared when the browser starts a new one, and when a
    /// page arrives, however it was asked for).
    pub(crate) failure: RefCell<Option<String>>,
    /// The address of the page that is there (the last one that arrived).
    pub(crate) arrived: RefCell<String>,
    /// A page on disk on its way, to be read once more when it arrives (`Engine::show_again`); any other way the page is
    /// sent ends that.
    pub(crate) again: RefCell<Option<String>>,
    /// What the page asks, until it is answered.
    pub(crate) asking: RefCell<Asking>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and `BrowserDelegate` has no `Drop`.
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = DelegateState]
    pub(crate) struct BrowserDelegate;

    impl BrowserDelegate {
        // A watched property of the page's web view changed (`WATCHED`).
        #[unsafe(method(observeValueForKeyPath:ofObject:change:context:))]
        fn observe_value(
            &self,
            _key_path: Option<&NSString>,
            _object: Option<&AnyObject>,
            _change: Option<&AnyObject>,
            _context: *mut c_void,
        ) {
            self.changed();
            let bar = self.ivars().bar.borrow().as_ref().and_then(|b| b.load());
            if let Some(bar) = bar {
                bar.refresh();
            }
        }
    }

    // SAFETY: NSObjectProtocol has no safety requirements.
    unsafe impl NSObjectProtocol for BrowserDelegate {}

    // SAFETY: the signature matches `windowWillClose:`.
    unsafe impl NSWindowDelegate for BrowserDelegate {
        #[unsafe(method(windowWillClose:))]
        fn window_will_close(&self, _notification: &NSNotification) {
            self.ivars().closed.set(true);
        }
    }

    // SAFETY: the signatures match `webView:decidePolicyForNavigationAction:decisionHandler:`,
    // `webView:didStartProvisionalNavigation:`, `webView:didCommitNavigation:`,
    // `webView:didFinishNavigation:`, `webView:didFailProvisionalNavigation:withError:` and
    // `webView:didFailNavigation:withError:`.
    unsafe impl WKNavigationDelegate for BrowserDelegate {
        // Every navigation, in any frame: none to a file on disk but a page
        // (`address::may_navigate`); a local page's own images and styles are no
        // navigations, so they still load.
        #[unsafe(method(webView:decidePolicyForNavigationAction:decisionHandler:))]
        fn decide_policy(
            &self,
            _web_view: &WKWebView,
            action: &WKNavigationAction,
            decide: &block2::DynBlock<dyn Fn(WKNavigationActionPolicy)>,
        ) {
            // SAFETY: main thread (WebKit calls its delegates there); plain property reads.
            let url = unsafe { action.request() }
                .URL()
                .and_then(|url| url.absoluteString())
                .map(|url| url.to_string())
                .unwrap_or_default();
            decide.call((if fuxx_browser::address::may_navigate(&url) {
                WKNavigationActionPolicy::Allow
            } else {
                WKNavigationActionPolicy::Cancel
            },));
        }

        #[unsafe(method(webView:didStartProvisionalNavigation:))]
        fn did_start_navigation(&self, _web_view: &WKWebView, _navigation: Option<&WKNavigation>) {
            self.changed();
        }

        // A page arrived (a load, a click, a form, a redirect): any earlier failure is over.
        #[unsafe(method(webView:didCommitNavigation:))]
        fn did_commit_navigation(&self, web_view: &WKWebView, _navigation: Option<&WKNavigation>) {
            self.ivars().failure.take();
            self.stop_asking(true);
            // SAFETY: main thread (WebKit calls its delegates there); a plain property read.
            let url = unsafe { web_view.URL() }.and_then(|url| url.absoluteString());
            let url = url.map(|url| url.to_string()).unwrap_or_default();
            let again = self.ivars().again.take();
            if again.is_some_and(|again| fuxx_browser::address::same_local_page(&again, &url)) {
                // SAFETY: main thread.
                unsafe { web_view.reloadFromOrigin() };
            }
            self.ivars().arrived.replace(url);
            self.changed();
        }

        #[unsafe(method(webView:didFinishNavigation:))]
        fn did_finish_navigation(&self, _web_view: &WKWebView, _navigation: Option<&WKNavigation>) {
            self.changed();
        }

        #[unsafe(method(webView:didFailProvisionalNavigation:withError:))]
        fn did_fail_provisional_navigation(
            &self,
            _web_view: &WKWebView,
            _navigation: Option<&WKNavigation>,
            error: &NSError,
        ) {
            self.navigation_failed(error);
        }

        #[unsafe(method(webView:didFailNavigation:withError:))]
        fn did_fail_navigation(
            &self,
            _web_view: &WKWebView,
            _navigation: Option<&WKNavigation>,
            error: &NSError,
        ) {
            self.navigation_failed(error);
        }
    }

    // SAFETY: the signature matches `userContentController:didReceiveScriptMessage:`.
    unsafe impl WKScriptMessageHandler for BrowserDelegate {
        // fuxx's own script in the page's main frame says something, as JSON text (`EngineEvent::Said`). Anything else
        // is dropped.
        #[unsafe(method(userContentController:didReceiveScriptMessage:))]
        fn did_receive_message(
            &self,
            _controller: &WKUserContentController,
            message: &WKScriptMessage,
        ) {
            // SAFETY: main thread (WebKit calls its handlers there); plain property reads.
            let (body, main) = unsafe { (message.body(), message.frameInfo().isMainFrame()) };
            let said = body
                .downcast_ref::<NSString>()
                .filter(|_| main)
                .and_then(|text| serde_json::from_str(&text.to_string()).ok());
            if let (Some(said), Some(events)) = (said, &*self.ivars().events.borrow()) {
                let _ = events.unbounded_send(EngineEvent::Said(said));
            }
        }
    }

    // SAFETY: the signatures match
    // `webView:createWebViewWithConfiguration:forNavigationAction:windowFeatures:` and the three panels' of JavaScript.
    unsafe impl WKUIDelegate for BrowserDelegate {
        // A page asks for a new window (a `target="_blank"` link or form, a `window.open` the
        // shim didn't see): load its http(s) address in this window instead, and make none.
        #[unsafe(method_id(webView:createWebViewWithConfiguration:forNavigationAction:windowFeatures:))]
        fn create_web_view(
            &self,
            web_view: &WKWebView,
            _configuration: &WKWebViewConfiguration,
            action: &WKNavigationAction,
            _features: &WKWindowFeatures,
        ) -> Option<Retained<WKWebView>> {
            // SAFETY: main thread (WebKit calls its delegates there); plain property reads.
            let request = unsafe { action.request() };
            let web = request
                .URL()
                .and_then(|url| url.scheme())
                .is_some_and(|scheme| {
                    let scheme = scheme.to_string().to_ascii_lowercase();
                    scheme == "http" || scheme == "https"
                });
            if web {
                // SAFETY: main thread; the view copies the request.
                unsafe { web_view.loadRequest(&request) };
            }
            None
        }

        #[unsafe(method(webView:runJavaScriptAlertPanelWithMessage:initiatedByFrame:completionHandler:))]
        fn alert(
            &self,
            _web_view: &WKWebView,
            words: &NSString,
            frame: &WKFrameInfo,
            done: &block2::DynBlock<dyn Fn()>,
        ) {
            self.asked(frame, words, Asks::Alert, Block::Alert(done.copy()));
        }

        #[unsafe(method(webView:runJavaScriptConfirmPanelWithMessage:initiatedByFrame:completionHandler:))]
        fn confirm(
            &self,
            _web_view: &WKWebView,
            words: &NSString,
            frame: &WKFrameInfo,
            done: &block2::DynBlock<dyn Fn(Bool)>,
        ) {
            self.asked(frame, words, Asks::Confirm, Block::Confirm(done.copy()));
        }

        #[unsafe(method(webView:runJavaScriptTextInputPanelWithPrompt:defaultText:initiatedByFrame:completionHandler:))]
        fn prompt(
            &self,
            _web_view: &WKWebView,
            words: &NSString,
            text: Option<&NSString>,
            frame: &WKFrameInfo,
            done: &block2::DynBlock<dyn Fn(*mut NSString)>,
        ) {
            let text = text.map(ToString::to_string).unwrap_or_default();
            self.asked(frame, words, Asks::Prompt { text }, Block::Prompt(done.copy()));
        }
    }
);

impl BrowserDelegate {
    pub(crate) fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(DelegateState::default());
        // SAFETY: NSObject's `init` has this signature.
        unsafe { msg_send![super(this), init] }
    }

    /// Keep WebKit's reason, unless the navigation was only cancelled (another one replaced it).
    /// WebKit's own error codes are positive, so only NSURLErrorDomain's -999 is a cancel.
    fn navigation_failed(&self, error: &NSError) {
        if error.code() != NSURLErrorCancelled {
            let reason = error.localizedDescription().to_string();
            self.ivars().failure.replace(Some(reason));
        }
        self.changed();
    }

    /// Tell whoever listens that the page changed. Only queued: the listener acts on its next
    /// turn, never inside WebKit's call.
    fn changed(&self) {
        if let Some(events) = &*self.ivars().events.borrow() {
            let _ = events.unbounded_send(EngineEvent::Changed);
        }
    }
}
