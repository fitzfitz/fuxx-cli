//! A person's mouse and keys for the self-test's page, by the way each engine gets them: AppKit's events handed to WebKit's
//! view as the window would, or DevTools' own to Chromium's page. Must not: know what is being checked.

use std::rc::Rc;

use objc2::msg_send;
use objc2::rc::Retained;
use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType, NSView, NSWindow};
use objc2_foundation::{NSNotFound, NSPoint, NSRange, NSString};

use fuxx_browser::cdp::input::{self, Mods, Mouse};
use fuxx_browser_ui::chromium::ChromiumPage;

use super::events::{key_event_of, mouse_event_with, rect, wheel_event};

/// How long and wide the page is in these steps.
const SIZE: (f64, f64) = (400.0, 300.0);

pub(super) trait Hands {
    /// The mouse at `at` of the page, in CSS pixels.
    fn mouse(
        &self,
        kind: NSEventType,
        at: (f64, f64),
        held: NSEventModifierFlags,
    ) -> Result<(), String>;
    /// The wheel turned at `at`, for the page to go `down` CSS pixels.
    fn wheel(&self, at: (f64, f64), down: f64) -> Result<(), String>;
    /// The key at `code` pressed and let go.
    fn key(&self, chars: &str, code: u16, held: NSEventModifierFlags) -> Result<(), String>;
    /// Text without a key: dictation, or a menu's Paste.
    fn insert(&self, text: &str);
}

/// WebKit's.
pub(super) struct Cocoa {
    pub(super) window: Retained<NSWindow>,
    pub(super) view: Retained<NSView>,
}

impl Cocoa {
    /// The page that was last put over GPUI's view, shown where these steps want it.
    pub(super) fn newest(window: Retained<NSWindow>, gpui: &NSView) -> Result<Cocoa, String> {
        // SAFETY: main thread; the superview outlives the call.
        let content = unsafe { gpui.superview() }.ok_or("GPUI's view is in no window")?;
        let views = content.subviews().to_vec();
        let at = views.iter().position(|v| std::ptr::eq(&**v, gpui));
        let view = at.and_then(|at| views.get(at + 1)).ok_or("no page")?;
        view.setFrame(rect(100.0, 100.0, SIZE.0, SIZE.1));
        view.setHidden(false);
        Ok(Cocoa {
            window,
            view: view.clone(),
        })
    }

    /// `x`, `y` of the page as a place in the window.
    fn place(&self, (x, y): (f64, f64)) -> NSPoint {
        let y = if self.view.isFlipped() {
            y
        } else {
            self.view.bounds().size.height - y
        };
        self.view.convertPoint_toView(NSPoint::new(x, y), None)
    }
}

impl Hands for Cocoa {
    fn mouse(
        &self,
        kind: NSEventType,
        at: (f64, f64),
        held: NSEventModifierFlags,
    ) -> Result<(), String> {
        let event = mouse_event_with(&self.window, kind, self.place(at), held)?;
        // A move goes to who has the keyboard, and a window that isn't key passes none on.
        let hear: &NSEvent = &event;
        match kind {
            NSEventType::MouseMoved => self.view.mouseMoved(hear),
            NSEventType::LeftMouseDown => self.view.mouseDown(hear),
            NSEventType::LeftMouseDragged => self.view.mouseDragged(hear),
            _ => self.view.mouseUp(hear),
        }
        Ok(())
    }

    fn wheel(&self, at: (f64, f64), down: f64) -> Result<(), String> {
        self.view
            .scrollWheel(&*wheel_event(self.place(at), down as i32)?);
        Ok(())
    }

    fn key(&self, chars: &str, code: u16, held: NSEventModifierFlags) -> Result<(), String> {
        let event = |kind| key_event_of(&self.window, kind, chars, code, held);
        let down = event(NSEventType::KeyDown)?;
        // As AppKit: a shortcut is offered as one first.
        if !held.contains(NSEventModifierFlags::Command) || !self.window.performKeyEquivalent(&down)
        {
            self.view.keyDown(&down);
        }
        self.view.keyUp(&*event(NSEventType::KeyUp)?);
        Ok(())
    }

    fn insert(&self, text: &str) {
        let text = NSString::from_str(text);
        let nowhere = NSRange::new(NSNotFound as usize, 0);
        // SAFETY: main thread; a web view takes text by `NSTextInputClient`'s own method.
        let _: () =
            unsafe { msg_send![&*self.view, insertText: &*text, replacementRange: nowhere] };
    }
}

/// Chromium's.
pub(super) struct Devtools(pub(super) Rc<ChromiumPage>);

impl Hands for Devtools {
    fn mouse(
        &self,
        kind: NSEventType,
        at: (f64, f64),
        held: NSEventModifierFlags,
    ) -> Result<(), String> {
        let (kind, button, clicks) = match kind {
            NSEventType::MouseMoved => (Mouse::Move, None, 0),
            NSEventType::LeftMouseDown => (Mouse::Down, Some(0), 1),
            NSEventType::LeftMouseDragged => (Mouse::Move, Some(0), 0),
            _ => (Mouse::Up, Some(0), 1),
        };
        self.0
            .input(input::mouse(kind, at, button, clicks, mods(held)));
        Ok(())
    }

    fn wheel(&self, at: (f64, f64), down: f64) -> Result<(), String> {
        let turned = Mouse::Wheel { dx: 0.0, dy: down };
        self.0
            .input(input::mouse(turned, at, None, 0, Mods::default()));
        Ok(())
    }

    fn key(&self, chars: &str, _: u16, held: NSEventModifierFlags) -> Result<(), String> {
        let (name, text) = match chars {
            "\r" => ("enter", None),
            "\u{1b}" => ("escape", None),
            "\u{7f}" => ("backspace", None),
            chars => (chars, Some(chars)),
        };
        for down in [true, false] {
            self.0.input(input::key(name, text, mods(held), down));
        }
        Ok(())
    }

    fn insert(&self, text: &str) {
        self.0.input(input::typed(text));
    }
}

fn mods(held: NSEventModifierFlags) -> Mods {
    Mods {
        cmd: held.contains(NSEventModifierFlags::Command),
        ctrl: held.contains(NSEventModifierFlags::Control),
        alt: held.contains(NSEventModifierFlags::Option),
        shift: held.contains(NSEventModifierFlags::Shift),
    }
}
