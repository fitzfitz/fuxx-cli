//! The hidden `fuxx __pane-browser-probe` spike (M11b Task 0): a `PaneWebView` over a GPUI
//! placeholder in a GPUI window that is never shown, driven through placing, a bounds change, a
//! window resize, hiding under an overlay, a page load and scripts, shortcuts while the page has
//! the keyboard, and mouse moves; one JSON report line, then it quits.
//!
//! Task 4 added what browser tabs rely on: a click in the page is told (`EngineEvent::Clicked`),
//! navigations are told (`Changed`), ⌃Tab in the page reaches GPUI, the keyboard is handed over
//! and back (AppKit's answers), a page with the keyboard gives it back before it hides, a closed
//! tab's page leaves the window, and Pop Out moves a live page into a browser window.
//!
//! Task 4e binds fuxx's own keymap (`key_bindings`) in place of the probe's stand-ins, and adds
//! the browser keys: ⌘[ and ⌘R in a page with the keyboard go back and reload it, not to fuxx
//! (no previous pane, no rename), ⌘= zooms it, and fuxx's ⌘W / ⌘T / ⌘N / ⌘1 still reach fuxx.
//!
//! The window is never on screen, so GPUI's display link never runs: the probe draws each frame
//! itself (`Window::draw`, what the display link calls). Key and mouse events are made up and
//! handed to the window the way AppKit hands it real ones.
//!
//! `steps` is what is checked on WebKit, in order, `chromium` what is on Chromium (in its tab: `drawn`; what WebKit can't do: `only`) (`over`: what fuxx draws over the page), `view` the window's root, `events` the made-up keys and
//! clicks and what AppKit says of them, `hands` how a page of each engine gets them.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    App, AsyncApp, Bounds, Menu, MenuItem, Pixels, Point, TitlebarOptions, WindowBounds,
    WindowHandle, WindowOptions, point, prelude::*, px, size,
};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};

use crate::workspace::{
    CloseSession, NewTab, NewWorkspace, NextTab, PrevPane, RenameSession, SelectSession1,
};
use fuxx_browser_ui::surface::Surface;
use fuxx_browser_ui::tab::{GoBack, Reload, ResetZoom, Zoom, ZoomIn, zoomed};
use fuxx_browser_ui::webkit::PaneWebView;
use fuxx_ui::platform::reduce_motion;
use fuxx_workspace::actions::Copy;

use events::*;
use view::*;

mod asks;
pub(crate) mod chromium;
mod comments;
mod cursor;
mod cursor_stays;
mod drawn;
mod drive;
mod events;
mod hands;
mod hold;
mod only;
mod over;
mod pick;
mod steps;
mod view;

/// The probe gives up and exits with code 2 after this long, whatever is still pending.
const PROBE_DEADLINE: Duration = Duration::from_secs(60);
/// How long the probe waits for a page to load, and how often it looks.
const SETTLE_LIMIT: Duration = Duration::from_secs(5);
const LOAD_POLL: Duration = Duration::from_millis(50);
/// How long a script may take.
const ANSWER_LIMIT: Duration = Duration::from_secs(2);
/// How long the probe waits for WebKit to send back a shortcut the page didn't use.
const RESEND_WAIT: Duration = Duration::from_millis(300);

/// The window's content size, in points, and the size it is resized to.
const CONTENT: (f32, f32) = (800.0, 600.0);
const TALLER: f64 = 700.0;

/// What the window's root sees.
#[derive(Clone, Default)]
struct WindowSees {
    placed: Rc<Cell<Option<Bounds<Pixels>>>>,
    moves: Rc<RefCell<Vec<Point<Pixels>>>>,
    keys: Rc<RefCell<Vec<String>>>,
}

/// The self-test's window, `web` over a part of it.
fn open_window(web: Rc<dyn Surface>, cx: &mut App) -> (WindowHandle<ProbeView>, WindowSees) {
    let sees = WindowSees::default();
    let root = sees.clone();
    let window = cx.open_window(unseen(), move |_, cx| {
        cx.new(|cx| ProbeView {
            web,
            placeholder: first_place(),
            overlay: false,
            hide_under_overlay: false,
            popups: false,
            placed: root.placed,
            moves: root.moves,
            keys: root.keys,
            focus: cx.focus_handle(),
            context: "Probe",
        })
    });
    (window.expect("open the probe window"), sees)
}

/// A window far off every screen, never shown or focused.
fn unseen() -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(-20000.0), px(-20000.0)),
            size(px(CONTENT.0), px(CONTENT.1)),
        ))),
        // As fuxx's window: the content runs under a transparent title bar.
        titlebar: Some(TitlebarOptions {
            title: None,
            appears_transparent: true,
            traffic_light_position: None,
        }),
        show: false,
        focus: false,
        ..Default::default()
    }
}

/// `fuxx __pane-browser-probe`: never returns. Exits 0 after printing a one-line JSON report, 1
/// with a message on stderr if something that must hold doesn't, 2 if it takes longer than 60 s.
pub fn run_probe() -> ! {
    std::thread::spawn(|| {
        std::thread::sleep(PROBE_DEADLINE);
        eprintln!("fuxx __pane-browser-probe: no answer in 60 s");
        std::process::exit(2);
    });
    gpui_platform::application().run(|cx: &mut App| {
        let mtm = MainThreadMarker::new().expect("GPUI runs its callback on the main thread");
        // GPUI made fuxx a regular app (a Dock icon); the probe shows nothing, so it isn't one.
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        // fuxx's own key bindings, bound as main.rs binds them, and a menu that shows two. The
        // actions the probe watches are logged (nothing else handles them here); a browser
        // tab's page keys also act on the page, as a browser tab does.
        let actions: Rc<RefCell<Vec<&'static str>>> = Rc::default();
        cx.bind_keys(crate::new_bindings());
        cx.bind_keys(crate::key_bindings());
        let log = actions.clone();
        cx.on_action(move |_: &CloseSession, _| log.borrow_mut().push("cmd-w"));
        let log = actions.clone();
        cx.on_action(move |_: &NewTab, _| log.borrow_mut().push("cmd-t"));
        let log = actions.clone();
        cx.on_action(move |_: &NewWorkspace, _| log.borrow_mut().push("cmd-n"));
        let log = actions.clone();
        cx.on_action(move |_: &SelectSession1, _| log.borrow_mut().push("cmd-1"));
        let log = actions.clone();
        cx.on_action(move |_: &Copy, _| log.borrow_mut().push("terminal cmd-c"));
        let log = actions.clone();
        cx.on_action(move |_: &NextTab, _| log.borrow_mut().push("ctrl-tab"));
        let log = actions.clone();
        cx.on_action(move |_: &RenameSession, _| log.borrow_mut().push("rename"));
        let log = actions.clone();
        cx.on_action(move |_: &PrevPane, _| log.borrow_mut().push("previous pane"));
        cx.set_menus([
            Menu::new("fuxx"),
            Menu::new("File").items([
                MenuItem::action("New Tab", NewTab),
                MenuItem::action("Close", CloseSession),
            ]),
        ]);

        let web = Rc::new(PaneWebView::new(false, mtm));
        let page_keys = (actions.clone(), web.clone());
        let (log, page) = page_keys.clone();
        cx.on_action(move |_: &Reload, _| {
            log.borrow_mut().push("page reload");
            page.page().reload();
        });
        let (log, page) = page_keys.clone();
        cx.on_action(move |_: &GoBack, _| {
            log.borrow_mut().push("page back");
            page.page().back();
        });
        let (log, page) = page_keys.clone();
        cx.on_action(move |_: &ZoomIn, _| {
            log.borrow_mut().push("page zoom in");
            page.page().set_zoom(zoomed(page.page().zoom(), Zoom::In));
        });
        let (log, page) = page_keys;
        cx.on_action(move |_: &ResetZoom, _| {
            log.borrow_mut().push("page actual size");
            page.page()
                .set_zoom(zoomed(page.page().zoom(), Zoom::Reset));
        });
        let before = reduce_motion::window_numbers();
        let (window, seen) = open_window(web.clone(), cx);
        let probe = Probe {
            mtm,
            window,
            web,
            placed: seen.placed,
            moves: seen.moves,
            keys: seen.keys,
            actions,
        };
        cx.spawn(
            async move |cx: &mut AsyncApp| match probe.run(&before, cx).await {
                Ok(report) => {
                    println!("{report}");
                    cx.update(|cx| cx.quit());
                }
                Err(message) => {
                    eprintln!("fuxx __pane-browser-probe: {message}");
                    std::process::exit(1);
                }
            },
        )
        .detach();
    });
    // The run loop only ends by exiting the process.
    std::process::exit(0)
}

/// What the probe drives and watches.
struct Probe {
    mtm: MainThreadMarker,
    window: WindowHandle<ProbeView>,
    web: Rc<PaneWebView>,
    placed: Rc<Cell<Option<Bounds<Pixels>>>>,
    moves: Rc<RefCell<Vec<Point<Pixels>>>>,
    keys: Rc<RefCell<Vec<String>>>,
    /// The GPUI actions that ran, in order.
    actions: Rc<RefCell<Vec<&'static str>>>,
}
