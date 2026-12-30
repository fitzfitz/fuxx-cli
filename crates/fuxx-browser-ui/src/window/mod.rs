//! A browser window (M10c): a page popped out of its pane, in an `NSWindow` of its own with a top bar.
//!
//! `keys` is the window's class and its own shortcuts, `look` how its bar looks, `bar` the bar, `question` what the page asks. The hidden
//! `fuxx __browser-probe` self-test lives in `probe`. Must not: know the tab the page came from.

use fuxx_browser::pick::PageRect;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker};
use objc2_app_kit::{
    NSApplication, NSAutoresizingMaskOptions, NSView, NSWindow, NSWindowOcclusionState,
    NSWindowStyleMask,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use objc2_web_kit::WKWebView;
use serde_json::Value;

use bar::TopBar;
use keys::{FrontOrder, front_order, new_window};

use crate::engine::{Answer, Engine, PageState};
use crate::webkit::Page;

pub(crate) mod bar;
mod keys;
mod look;
pub mod probe;
pub(crate) mod question;

pub use look::{BarLook, bar_look};

/// A browser window's content size, in points.
pub(crate) const WINDOW_SIZE: NSSize = NSSize::new(1100.0, 800.0);
/// One browser window holding a page (an M10c agent window, now a browser tab popped out of
/// its pane). Main thread only (it isn't `Send`). Dropping it (or `close`) closes the window, and
/// every script or screenshot still waiting answers `browser closed`.
pub struct Browser {
    window: Retained<NSWindow>,
    page: Page,
    /// The top bar (the toolbar and the field hold it weakly, so it lives here).
    bar: Retained<TopBar>,
}

impl Browser {
    /// A browser window titled `title` around `page` (a browser tab's, popped out of its pane:
    /// the page, its history and what it is doing come with it), not yet shown (see
    /// `bring_to_front`): 1100 × 800 points, cascaded from the key (or else main) window, centred
    /// when there is none; its top bar looks as `look` says.
    pub fn adopt(page: Page, title: &str, look: &BarLook, mtm: MainThreadMarker) -> Browser {
        let window = new_window(
            mtm,
            NSWindowStyleMask::Titled
                | NSWindowStyleMask::Closable
                | NSWindowStyleMask::Resizable
                | NSWindowStyleMask::Miniaturizable,
        );
        // Placed once the bar has given the window its final size.
        let browser = Browser::in_window(mtm, window, page, look);
        let window = &browser.window;
        let app = NSApplication::sharedApplication(mtm);
        match app.keyWindow().or_else(|| app.mainWindow()) {
            Some(beside) => {
                let frame = beside.frame();
                let top_left = NSPoint::new(frame.origin.x, frame.origin.y + frame.size.height);
                // The first call puts the window on that corner and answers the next cascade
                // step (down and to the right), where the second puts it.
                let next = window.cascadeTopLeftFromPoint(top_left);
                window.cascadeTopLeftFromPoint(next);
            }
            None => window.center(),
        }
        browser.set_title(title);
        browser
    }

    /// A browser in a window that is never shown (the probe's). Titled, as a toolbar needs a
    /// title bar to sit in.
    fn offscreen(mtm: MainThreadMarker, keep_data: bool, look: &BarLook) -> Browser {
        let style =
            NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::Resizable;
        let page = new_page(mtm, keep_data);
        Browser::in_window(mtm, new_window(mtm, style), page, look)
    }

    /// Fill `window` with `page`'s web view under a top bar that looks as `look` says, and
    /// take them on.
    fn in_window(
        mtm: MainThreadMarker,
        window: Retained<NSWindow>,
        page: Page,
        look: &BarLook,
    ) -> Browser {
        let view = &page.view;
        let bar = TopBar::new(mtm, view, &page.delegate, look);
        bar.install(&window, look);
        // The bar keeps the window's content size; the page fills it, with the loading line
        // over its top edge.
        window.setContentSize(WINDOW_SIZE);
        let frame = NSRect::new(NSPoint::new(0.0, 0.0), WINDOW_SIZE);
        let content = NSView::initWithFrame(mtm.alloc(), frame);
        view.setHidden(false);
        view.setFrame(frame);
        view.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        content.addSubview(view);
        content.addSubview(bar.line());
        window.setContentView(Some(&content));
        // The page has the keyboard when the window first shows, never the address field (it
        // takes it only on ⌘L or a click).
        window.setInitialFirstResponder(Some(view));
        window.makeFirstResponder(Some(view));
        window.setDelegate(Some(ProtocolObject::from_ref(&*page.delegate)));
        // The bar follows each change to the page at once (its timer only catches the rest).
        page.delegate
            .ivars()
            .bar
            .replace(Some(objc2::rc::Weak::from_retained(&bar)));
        let browser = Browser { window, page, bar };
        browser.refresh_bar();
        browser
    }

    /// Go to `url` (already normalised to http or https). Returns at once; `state` tells when
    /// the page has loaded, or that it failed to.
    pub fn load(&self, url: &str) {
        self.page.load(url);
        self.refresh_bar();
    }

    /// `Engine::show_again`.
    pub fn show_again(&self, url: &str) {
        self.page.show_again(url);
        self.refresh_bar();
    }

    /// `Engine::eval`.
    pub fn eval(&self, js: &str) -> Answer<Value> {
        self.page.eval(js)
    }

    /// `Engine::state`.
    pub fn state(&self) -> PageState {
        self.page.state()
    }

    /// `Engine::screenshot`, at the window's backing scale.
    pub fn screenshot(&self, rect: Option<PageRect>) -> Answer<Vec<u8>> {
        self.page.screenshot(rect)
    }

    /// Go back a page (nothing happens on the first page).
    pub fn back(&self) {
        self.page.back();
        self.refresh_bar();
    }

    /// Load the page again.
    pub fn reload(&self) {
        self.page.reload();
        self.refresh_bar();
    }

    /// The window's title (shown in the bar when the address field isn't).
    pub fn set_title(&self, title: &str) {
        self.window.setTitle(&NSString::from_str(title));
    }

    /// Bring the top bar up to date with the page: the buttons, the address (unless the person
    /// is typing one) and the loading line.
    pub fn refresh_bar(&self) {
        self.bar.refresh();
    }

    /// Restyle the top bar (a theme or setting changed).
    pub fn set_look(&self, look: &BarLook) {
        self.bar.set_look(&self.window, look);
    }

    /// Show the window (again, if the user closed or minimised it) in front of the others.
    /// `take_keyboard` makes it the key window (the person asked for it); without, it only comes
    /// forward, so what they are typing in a terminal keeps going there. Not
    /// `orderFrontRegardless`: an agent's browser may sit behind other apps rather than jump over
    /// whatever the person is using.
    pub fn bring_to_front(&self, take_keyboard: bool) {
        match front_order(take_keyboard) {
            FrontOrder::TakeKeyboard => self.window.makeKeyAndOrderFront(None),
            FrontOrder::KeepKeyboard => self.window.orderFront(None),
        }
        self.page.delegate.ivars().closed.set(false);
    }

    /// Whether any of the window can be seen on screen (not hidden, minimised or covered).
    pub fn can_be_seen(&self) -> bool {
        self.window
            .occlusionState()
            .contains(NSWindowOcclusionState::Visible)
    }

    /// Whether it was opened with `browser-keep-data` on, so it uses the saved data store.
    pub fn keeps_data(&self) -> bool {
        self.page.keeps_data()
    }

    /// Whether the user has closed the window (the browser itself still works until dropped).
    pub fn is_closed(&self) -> bool {
        self.page.delegate.ivars().closed.get()
    }

    /// Close the window and stop the page; what is still waiting answers `browser closed`.
    pub fn close(self) {
        drop(self);
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        // The page stops (and what waits on it answers) as it drops, after this.
        self.page.delegate.ivars().bar.take();
        self.bar.detach(&self.window);
        self.window.setDelegate(None);
        self.window.close();
    }
}

/// A page in a plain web view (a browser window's), on the data store `keep_data` picks.
fn new_page(mtm: MainThreadMarker, keep_data: bool) -> Page {
    let config = Page::configuration(keep_data, mtm);
    let frame = NSRect::new(NSPoint::new(0.0, 0.0), WINDOW_SIZE);
    // SAFETY: main thread; WKWebView's own initialiser, with valid arguments.
    let view = unsafe { WKWebView::initWithFrame_configuration(mtm.alloc(), frame, &config) };
    Page::new(view, keep_data, mtm)
}
