//! Chore 42: a link in the agent tab's chat dragged out of fuxx, to another app (a browser, Finder,
//! Notes, a chat app), as its URL. The pinned GPUI only takes drops in; this starts the macOS
//! drag itself (`beginDraggingSessionWithItems:event:source:` on the window's view).

use std::path::{Path, PathBuf};

use gpui::{Pixels, Point};

use crate::md_preview::{LinkTarget, link_target};

/// How far (in points, either way) a press on a link moves before it is a drag, not a click.
pub const DRAG_SLOP: f32 = 4.0;

/// What a dragged link carries out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DragOut {
    /// A web or mail address.
    Url(String),
    /// A file on disk (as a file URL: Finder copies it, a browser opens it).
    File(PathBuf),
}

/// What link `url`, in a chat whose agent works in `cwd`, drags out: a web or mail address, or
/// a file that is one on disk; nothing for a heading, another scheme, or a file that isn't there.
pub fn drag_out_of(cwd: &Path, url: &str) -> Option<DragOut> {
    match link_target(cwd, url) {
        LinkTarget::Web(url) => Some(DragOut::Url(url)),
        LinkTarget::File(path, _) if path.is_file() => Some(DragOut::File(path)),
        _ => None,
    }
}

/// Whether the pointer, pressed at `from`, has moved far enough at `to` to drag.
pub fn drags(from: Point<Pixels>, to: Point<Pixels>) -> bool {
    let (dx, dy) = (f32::from(to.x - from.x), f32::from(to.y - from.y));
    dx.abs() >= DRAG_SLOP || dy.abs() >= DRAG_SLOP
}

/// Start the drag of `item` from the event being handled now (a mouse drag in the chat), its
/// image the link's text `label`. False, doing nothing, when there is no such event, window or
/// address (an address macOS can't read).
pub fn start(item: &DragOut, label: &str) -> bool {
    native::start(item, label)
}

mod native {
    use std::cell::RefCell;

    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Bool, NSObject, NSObjectProtocol, ProtocolObject};
    use objc2::{AnyThread, MainThreadMarker, MainThreadOnly, define_class, msg_send};
    use objc2_app_kit::{
        NSApplication, NSColor, NSDragOperation, NSDraggingContext, NSDraggingItem,
        NSDraggingSession, NSDraggingSource, NSImage, NSRectFill, NSStringDrawing,
    };
    use objc2_foundation::{NSArray, NSPoint, NSRect, NSSize, NSString, NSURL};

    use super::DragOut;

    define_class!(
        // SAFETY: NSObject has no subclassing requirements, and `DragSource` has no `Drop`.
        #[unsafe(super = NSObject)]
        #[thread_kind = MainThreadOnly]
        pub struct DragSource;

        // SAFETY: NSObjectProtocol has no safety requirements.
        unsafe impl NSObjectProtocol for DragSource {}

        // SAFETY: the signature matches
        // `draggingSession:sourceOperationMaskForDraggingContext:`.
        unsafe impl NSDraggingSource for DragSource {
            // Out of fuxx, the other app copies or links the address; fuxx takes nothing in.
            #[unsafe(method(draggingSession:sourceOperationMaskForDraggingContext:))]
            fn operations(
                &self,
                _session: &NSDraggingSession,
                context: NSDraggingContext,
            ) -> NSDragOperation {
                if context == NSDraggingContext::OutsideApplication {
                    NSDragOperation::Copy | NSDragOperation::Link
                } else {
                    NSDragOperation::None
                }
            }
        }
    );

    thread_local! {
        /// The source of the drag in progress, held while it runs (one at a time).
        static SOURCE: RefCell<Option<Retained<DragSource>>> = const { RefCell::new(None) };
    }

    /// The link's text drawn on a light plate (readable over any background), 12 pt.
    fn label_image(label: &str) -> Retained<NSImage> {
        let text = NSString::from_str(label);
        // SAFETY: main thread; default attributes (12 pt Helvetica, black).
        let size = unsafe { text.sizeWithAttributes(None) };
        let pad = 6.0;
        let size = NSSize::new(size.width.min(360.0) + pad * 2.0, size.height + pad);
        let draw = block2::RcBlock::new(move |rect: NSRect| -> Bool {
            NSColor::colorWithWhite_alpha(0.97, 0.95).set();
            NSRectFill(rect);
            // SAFETY: called by AppKit with the image's context current.
            unsafe { text.drawAtPoint_withAttributes(NSPoint::new(pad, pad / 2.0), None) };
            Bool::YES
        });
        NSImage::imageWithSize_flipped_drawingHandler(size, false, &draw)
    }

    pub(super) fn start(item: &DragOut, label: &str) -> bool {
        let Some(mtm) = MainThreadMarker::new() else {
            return false;
        };
        let app = NSApplication::sharedApplication(mtm);
        let Some(event) = app.currentEvent() else {
            return false;
        };
        let Some(view) = event.window(mtm).and_then(|w| w.contentView()) else {
            return false;
        };
        let url = match item {
            DragOut::Url(url) => NSURL::URLWithString(&NSString::from_str(url)),
            DragOut::File(path) => Some(NSURL::fileURLWithPath(&NSString::from_str(
                &path.to_string_lossy(),
            ))),
        };
        let Some(url) = url else {
            return false;
        };
        let dragged = NSDraggingItem::initWithPasteboardWriter(
            NSDraggingItem::alloc(),
            ProtocolObject::from_ref(&*url),
        );
        let image = label_image(label);
        let at = view.convertPoint_fromView(event.locationInWindow(), None);
        let size = image.size();
        let frame = NSRect::new(NSPoint::new(at.x, at.y - size.height / 2.0), size);
        // SAFETY: `contents` is an NSImage, as the drag item takes.
        unsafe {
            dragged.setDraggingFrame_contents(frame, Some(image.as_ref() as &AnyObject));
        }
        let source: Retained<DragSource> = unsafe { msg_send![DragSource::alloc(mtm), init] };
        let items = NSArray::from_retained_slice(&[dragged]);
        view.beginDraggingSessionWithItems_event_source(
            &items,
            &event,
            ProtocolObject::from_ref(&*source),
        );
        SOURCE.with(|s| *s.borrow_mut() = Some(source));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, px};

    #[test]
    fn web_and_mail_links_drag_as_addresses() {
        let cwd = Path::new("/w/my-app");
        assert_eq!(
            drag_out_of(cwd, "https://x.dev/a"),
            Some(DragOut::Url("https://x.dev/a".into()))
        );
        assert_eq!(
            drag_out_of(cwd, "mailto:a@b.c"),
            Some(DragOut::Url("mailto:a@b.c".into()))
        );
    }

    #[test]
    fn only_a_file_on_disk_drags_as_a_file() {
        let dir = crate::test_temp::dir("drag-out");
        std::fs::create_dir_all(dir.join("src")).unwrap();
        let file = dir.join("src/api.rs");
        std::fs::write(&file, "fn main() {}\n").unwrap();
        assert_eq!(drag_out_of(&dir, "src/api.rs"), Some(DragOut::File(file)));
        assert_eq!(drag_out_of(&dir, "src/gone.rs"), None, "not on disk");
        assert_eq!(drag_out_of(&dir, "src"), None, "a folder");
        assert_eq!(drag_out_of(&dir, "#setup"), None, "a heading");
        assert_eq!(drag_out_of(&dir, "ftp://x.dev"), None, "another scheme");
    }

    #[test]
    fn a_drag_needs_the_slop() {
        let from = point(px(100.), px(100.));
        assert!(!drags(from, point(px(103.), px(100.))), "3 pt: a click");
        assert!(drags(from, point(px(104.), px(100.))), "4 pt across");
        assert!(drags(from, point(px(100.), px(96.))), "4 pt up");
        assert!(!drags(from, point(px(103.), px(103.))), "3 pt each way");
    }
}
