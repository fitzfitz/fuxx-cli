//! Closing a shot app's windows before it drops, and what the runner's startup check
//! (`check_shot_scale`) reads to see they went: the windows AppKit holds and their views.

use std::time::{Duration, Instant};

use gpui::VisualTestAppContext;
use objc2::rc::{Retained, Weak};
use objc2_app_kit::{NSApplication, NSView, NSWindow, NSWindowAnimationBehavior};
use objc2_foundation::{NSDate, NSDefaultRunLoopMode, NSRunLoop};

/// How long `close_windows` turns the run loop for AppKit to close the windows.
const CLOSE_WAIT: Duration = Duration::from_secs(1);

/// Close `cx`'s windows, before it drops. GPUI doesn't close a removed window at once: it queues
/// `close` on the main queue (gpui_macos `MacWindow::drop`), which the runner never turned, so
/// every shot's window stayed open with its Metal drawables (2.8 GB a shard by its 215th shot,
/// found 2026-12-07). The run loop is turned here until none of them is visible (or
/// `CLOSE_WAIT`); while the app lives, as `close` calls back into it (with the app gone it
/// panics: "app was released before async operation completed"). AppKit's close animation
/// would hold each window for about 200 ms more, so it is turned off.
///
/// GPUI's view (and its Metal layer) would still outlive the window: the view holds the
/// window's state, whose AccessKit adapter holds the content view, which holds the view as its
/// subview, and `MacWindow::drop` doesn't drop the adapter. Taken out of the content view, the
/// view goes, and the state, the adapter and the content view after it. The pool around the
/// shot (`render_with`, the runner's around each scene) then frees them all.
pub(super) fn close_windows(cx: &mut VisualTestAppContext) {
    let handles = cx.update(|cx| cx.windows());
    let kept = visible_windows().saturating_sub(handles.len());
    // The process's windows are this app's (shot apps never nest, `HangUp`).
    for window in app_windows() {
        window.setAnimationBehavior(NSWindowAnimationBehavior::None);
        if let Some(content) = window.contentView() {
            for view in content.subviews().iter() {
                view.removeFromSuperview();
            }
        }
    }
    for handle in handles {
        let _ = cx.update_window(handle, |_, window, _| window.remove_window());
    }
    cx.run_until_parked();
    turn_run_loop_until(|| visible_windows() <= kept);
}

/// Turn the main run loop, a pool each turn, until `done` (or `CLOSE_WAIT`).
pub(super) fn turn_run_loop_until(done: impl Fn() -> bool) {
    let deadline = Instant::now() + CLOSE_WAIT;
    while !done() && Instant::now() < deadline {
        objc2::rc::autoreleasepool(|_| {
            // SAFETY: a static AppKit string, there for the life of the process.
            let mode = unsafe { NSDefaultRunLoopMode };
            let soon = NSDate::dateWithTimeIntervalSinceNow(0.001);
            NSRunLoop::currentRunLoop().runMode_beforeDate(mode, &soon);
        });
    }
}

/// This process's AppKit windows: all of them (`open_windows`, a freed one leaves the list), or
/// only those on screen (`visible_windows`, a closed one isn't).
fn app_windows() -> Vec<Retained<NSWindow>> {
    let mtm = objc2::MainThreadMarker::new().expect("the scenes run on the main thread");
    NSApplication::sharedApplication(mtm).windows().to_vec()
}

pub(super) fn open_windows() -> usize {
    app_windows().len()
}

fn visible_windows() -> usize {
    app_windows().iter().filter(|w| w.isVisible()).count()
}

/// Weak references to the views in this process's windows (GPUI draws into one per window,
/// holding its Metal layer), to check that a shot's are freed with it.
pub(super) fn window_views() -> Vec<Weak<NSView>> {
    let mut views = Vec::new();
    for window in app_windows() {
        let Some(content) = window.contentView() else {
            continue;
        };
        views.push(Weak::from_retained(&content));
        views.extend(content.subviews().iter().map(|v| Weak::from_retained(&v)));
    }
    views
}
