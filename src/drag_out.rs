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

/// What a pointer move does to a press on a link.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Moved {
    /// No link is pressed (or the button is up): the move is the chat's (a selection).
    NotLink,
    /// Still within the slop: the move is the link's (nothing selects on it).
    Held,
    /// Past the slop: drag link `.0`, pressed at `.1`, out of fuxx (once).
    Drag(String, Point<Pixels>),
}

/// A press on a chat link, from the press to the drag out or the click (chore 42, the review's
/// Important 1 and minor 7).
#[derive(Default)]
pub struct LinkPress {
    at: Option<(String, Point<Pixels>)>,
    /// A drag out just ended: the click its made-up mouse-up makes on the link isn't yours.
    swallow: bool,
}

impl LinkPress {
    /// A press at `at`, on `link` (none: not on a link). A new press ends any swallowing.
    pub fn press(&mut self, link: Option<String>, at: Point<Pixels>) {
        self.at = link.map(|url| (url, at));
        self.swallow = false;
    }

    /// The pointer moved to `to`, the left button `held` or not.
    pub fn moved(&mut self, to: Point<Pixels>, held: bool) -> Moved {
        let Some((_, from)) = &self.at else {
            return Moved::NotLink;
        };
        if !held {
            self.at = None;
            return Moved::NotLink;
        }
        if !drags(*from, to) {
            return Moved::Held;
        }
        let (url, from) = self.at.take().expect("pressed");
        Moved::Drag(url, from)
    }

    /// The button went up: the press is over.
    pub fn released(&mut self) {
        self.at = None;
    }

    /// The link was dragged out: the next click is the drag's own.
    pub fn dragged_out(&mut self) {
        self.swallow = true;
    }

    /// A click on a link: whether to follow it (not the one a drag out made).
    pub fn click(&mut self) -> bool {
        !std::mem::take(&mut self.swallow)
    }
}

/// Start the drag of `item` from the event being handled now (a mouse drag in the chat), its
/// image `label`. When it ends, the window gets the mouse-up it never saw (at `pressed`, in the
/// window's points from its top left): GPUI otherwise keeps replaying the held-button move.
/// False, doing nothing, when there is no such event, window or address (an address macOS
/// can't read).
pub fn start(item: &DragOut, label: &str, pressed: Point<Pixels>) -> bool {
    native::start(item, label, (f32::from(pressed.x), f32::from(pressed.y)))
}

mod native {
    use std::cell::RefCell;

    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Bool, NSObject, NSObjectProtocol, ProtocolObject};
    use objc2::{
        AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    };
    use objc2_app_kit::{
        NSApplication, NSColor, NSDragOperation, NSDraggingContext, NSDraggingItem,
        NSDraggingSession, NSDraggingSource, NSEvent, NSEventModifierFlags, NSEventType, NSImage,
        NSRectFill, NSStringDrawing, NSWindow,
    };
    use objc2_foundation::{NSArray, NSPoint, NSRect, NSSize, NSString, NSURL};

    use super::DragOut;

    /// Where the drag began: its window, the press (window coordinates) and its event's time.
    pub struct Began {
        window: Retained<NSWindow>,
        at: NSPoint,
        time: f64,
    }

    define_class!(
        // SAFETY: NSObject has no subclassing requirements, and `DragSource` has no `Drop`.
        #[unsafe(super = NSObject)]
        #[thread_kind = MainThreadOnly]
        #[ivars = Began]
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

            // The session had the mouse: GPUI never saw the button go up, so it would keep
            // replaying the held move (and its text keeps the press). Give the window that
            // mouse-up, where the press was; the click it makes is swallowed (`LinkPress`).
            #[unsafe(method(draggingSession:endedAtPoint:operation:))]
            fn ended(
                &self,
                _session: &NSDraggingSession,
                _screen_point: NSPoint,
                _operation: NSDragOperation,
            ) {
                let began = self.ivars();
                let up = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
                    NSEventType::LeftMouseUp,
                    began.at,
                    NSEventModifierFlags::empty(),
                    began.time,
                    began.window.windowNumber(),
                    None,
                    0,
                    1,
                    0.0,
                );
                if let Some(up) = up {
                    began.window.sendEvent(&up);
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

    pub(super) fn start(item: &DragOut, label: &str, pressed: (f32, f32)) -> bool {
        let Some(mtm) = MainThreadMarker::new() else {
            return false;
        };
        let app = NSApplication::sharedApplication(mtm);
        let Some(event) = app.currentEvent() else {
            return false;
        };
        let Some(window) = event.window(mtm) else {
            return false;
        };
        let Some(view) = window.contentView() else {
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
        // GPUI's points run down from the content's top; the window's run up from its bottom.
        let height = view.frame().size.height;
        let began = Began {
            window: window.clone(),
            at: NSPoint::new(f64::from(pressed.0), height - f64::from(pressed.1)),
            time: event.timestamp(),
        };
        let source = DragSource::alloc(mtm).set_ivars(began);
        // SAFETY: NSObject's `init`, on a freshly allocated object with its ivars set.
        let source: Retained<DragSource> = unsafe { msg_send![super(source), init] };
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

    fn link() -> Option<String> {
        Some("https://x.dev/pr/12".into())
    }

    /// The review's Important 1 and minor 7: a press on a link drags it once past the slop;
    /// within it, the move is the link's (no selection starts on it).
    #[test]
    fn a_held_press_drags_its_link_once() {
        let mut p = LinkPress::default();
        p.press(link(), point(px(10.), px(10.)));
        assert_eq!(p.moved(point(px(12.), px(10.)), true), Moved::Held);
        assert_eq!(
            p.moved(point(px(15.), px(10.)), true),
            Moved::Drag("https://x.dev/pr/12".into(), point(px(10.), px(10.)))
        );
        assert_eq!(
            p.moved(point(px(30.), px(10.)), true),
            Moved::NotLink,
            "once"
        );
    }

    #[test]
    fn a_press_off_a_link_or_let_go_is_nothing() {
        let mut p = LinkPress::default();
        p.press(None, point(px(10.), px(10.)));
        assert_eq!(p.moved(point(px(40.), px(10.)), true), Moved::NotLink);
        p.press(link(), point(px(10.), px(10.)));
        assert_eq!(
            p.moved(point(px(40.), px(10.)), false),
            Moved::NotLink,
            "button up"
        );
        assert_eq!(
            p.moved(point(px(40.), px(10.)), true),
            Moved::NotLink,
            "forgotten"
        );
    }

    /// Minor 7: a mouse-up forgets the press, so a later drag elsewhere (the box) never drags
    /// that link out.
    #[test]
    fn a_release_forgets_the_press() {
        let mut p = LinkPress::default();
        p.press(link(), point(px(10.), px(10.)));
        p.released();
        assert_eq!(p.moved(point(px(40.), px(10.)), true), Moved::NotLink);
    }

    /// Important 1: the drag ends with a made-up mouse-up on the link (GPUI never saw the real
    /// one); the click it makes is swallowed, once, and a new press ends the swallowing.
    #[test]
    fn the_click_after_a_drag_out_is_swallowed_once() {
        let mut p = LinkPress::default();
        assert!(p.click(), "a plain click opens");
        p.dragged_out();
        assert!(!p.click(), "the drag's own mouse-up");
        assert!(p.click(), "then clicks open again");
        p.dragged_out();
        p.press(link(), point(px(1.), px(1.)));
        assert!(p.click(), "a new press: no stale swallowing");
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
