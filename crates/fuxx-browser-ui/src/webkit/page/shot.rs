//! A picture of the page, all that shows or a part of it, without what fuxx draws over it.
//! Must not: scroll the page to get one.

use block2::RcBlock;
use objc2::{MainThreadMarker, Message};
use objc2_app_kit::NSImage;
use objc2_foundation::{NSError, NSPoint, NSRect, NSSize, NSString};
use objc2_web_kit::{WKSnapshotConfiguration, WKWebView};

use fuxx_browser::pick::{self, PageRect};
use fuxx_ui::platform::png::{png_of_tiff, tiff_bytes};

use super::answers::{Slot, answer, answer_from};
use super::content_world;
use crate::engine::World;

/// The error for a picture of a part of the page that isn't on screen.
const OFF_SCREEN: &str = "that part of the page isn't on screen";

/// The picture of `rect` of `view`'s page, or of all that shows, as a PNG into `slot`.
pub(super) fn take(view: &WKWebView, rect: Option<PageRect>, slot: Slot<Vec<u8>>) {
    // SAFETY: main thread; a configuration's own initialiser and a plain property write.
    let part = rect.map(|rect| unsafe {
        let config = WKSnapshotConfiguration::new(MainThreadMarker::from(view));
        on_screen(rect, view.pageZoom(), view.bounds().size).map(|rect| {
            config.setRect(rect);
            config
        })
    });
    if let Some(None) = part {
        answer(&slot, Err(OFF_SCREEN.to_string()));
        return;
    }
    let part = part.flatten();
    // The picture waits for the page's next drawing, which this comes before; without an answer to wait for.
    hide_layer(view, true);
    let drawn = view.retain();
    let block = RcBlock::new(move |image: *mut NSImage, error: *mut NSError| {
        hide_layer(&drawn, false);
        // SAFETY: WebKit passes a valid object or nil for each.
        let shot = match unsafe { (image.as_ref(), error.as_ref()) } {
            (_, Some(error)) => Err(format!(
                "the screenshot failed: {}",
                error.localizedDescription()
            )),
            (Some(image), None) => tiff_bytes(image),
            (None, None) => Err("the screenshot came back empty".to_string()),
        };
        // Encoding a whole window's picture takes longer than a frame.
        answer_from(&slot, move || png_of_tiff(&shot?));
    });
    // SAFETY: main thread; no configuration means the whole visible view.
    unsafe { view.takeSnapshotWithConfiguration_completionHandler(part.as_deref(), &block) };
}

/// What fuxx draws over `view`'s page is out of sight (`hides`), or back.
fn hide_layer(view: &WKWebView, hides: bool) {
    let world = content_world(World::Fuxx, MainThreadMarker::from(view));
    let script = NSString::from_str(&pick::hide_js(hides));
    // SAFETY: main thread; no frame means the main one, and no block that nobody waits.
    unsafe {
        view.evaluateJavaScript_inFrame_inContentWorld_completionHandler(
            &script, None, &world, None,
        );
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

#[cfg(test)]
#[path = "shot_tests.rs"]
mod tests;
