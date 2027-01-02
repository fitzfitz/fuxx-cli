//! Keys and clicks made up and handed to the self-test's window, and who AppKit says has them.

use std::ffi::c_void;
use std::fmt::Debug;

use gpui::{AsyncApp, Bounds, Pixels, Point, prelude::*};
use objc2::encode::{Encoding, RefEncode};
use objc2::rc::Retained;
use objc2::{ClassType, msg_send};
use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType, NSResponder, NSView, NSWindow};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use serde_json::{Value, json};

use super::{Probe, RESEND_WAIT};

/// The key codes (U.S. keyboard places) of W, T, N, 1, C, X, R, [, = and 0.
pub(super) const KEY_W: u16 = 0x0D;
pub(super) const KEY_T: u16 = 0x11;
pub(super) const KEY_N: u16 = 0x2D;
pub(super) const KEY_1: u16 = 0x12;
pub(super) const KEY_C: u16 = 0x08;
pub(super) const KEY_X: u16 = 0x07;
pub(super) const KEY_R: u16 = 0x0F;
pub(super) const KEY_LEFT_BRACKET: u16 = 0x21;
pub(super) const KEY_EQUAL: u16 = 0x18;
pub(super) const KEY_0: u16 = 0x1D;
pub(super) const KEY_TAB: u16 = 0x30;

impl Probe {
    /// Give GPUI's focus to the root, now in key context `context`, and draw; whether it has it.
    pub(super) fn focused_context(
        &self,
        context: &'static str,
        cx: &mut AsyncApp,
    ) -> Result<bool, String> {
        let focused = self
            .window
            .update(cx, |v, window, cx| {
                v.context = context;
                window.focus(&v.focus, cx);
                cx.notify();
                v.focus.is_focused(window)
            })
            .map_err(|e| e.to_string())?;
        self.draw(cx)?;
        Ok(focused)
    }

    /// One frame, as GPUI's display link would draw it.
    pub(super) fn draw(&self, cx: &mut AsyncApp) -> Result<(), String> {
        // The window, not its root view: drawing renders the root, which an update of it holds.
        cx.update_window(self.window.into(), |_, window, cx| window.draw(cx).clear())
            .map_err(|e| e.to_string())
    }

    /// ⌘-`chars` offered to the window's views as AppKit offers a key equivalent: whether a
    /// view took it, the GPUI actions that ran at once and once WebKit had time to send back
    /// what the page didn't use, and how many times the web view handled it itself.
    pub(super) async fn key(
        &self,
        window: &NSWindow,
        chars: &str,
        code: u16,
        ex: &gpui::BackgroundExecutor,
    ) -> Result<Value, String> {
        let event = key_event(window, chars, code, NSEventModifierFlags::Command)?;
        let (actions_before, seen_before) =
            (self.actions.borrow().len(), self.web.key_equivalents_seen());
        let handled = window.performKeyEquivalent(&event);
        let at_once: Vec<&str> = self.actions.borrow()[actions_before..].to_vec();
        ex.timer(RESEND_WAIT).await;
        let later: Vec<&str> = self.actions.borrow()[actions_before + at_once.len()..].to_vec();
        Ok(json!({
            "handled": handled,
            "gpui_actions_at_once": at_once,
            "gpui_actions_later": later,
            "web_view_handled": self.web.key_equivalents_seen() - seen_before,
        }))
    }

    /// A mouse move to `at` (content coordinates) through the window; where GPUI saw it, if it
    /// did.
    pub(super) fn mouse_moved(
        &self,
        window: &NSWindow,
        content: &NSView,
        at: NSPoint,
    ) -> Result<Value, String> {
        let before = self.moves.borrow().len();
        window.sendEvent(&*mouse_event(window, content, NSEventType::MouseMoved, at)?);
        let seen: Vec<[f32; 2]> = self.moves.borrow()[before..]
            .iter()
            .map(|p| [f32::from(p.x), f32::from(p.y)])
            .collect();
        Ok(json!(seen))
    }

    /// A left click at `at` (content coordinates) through the window.
    pub(super) fn click(
        &self,
        window: &NSWindow,
        content: &NSView,
        at: NSPoint,
    ) -> Result<(), String> {
        window.sendEvent(&*mouse_event(
            window,
            content,
            NSEventType::LeftMouseDown,
            at,
        )?);
        window.sendEvent(&*mouse_event(
            window,
            content,
            NSEventType::LeftMouseUp,
            at,
        )?);
        Ok(())
    }
}

/// A view's Objective-C class name.
pub(super) fn class_name(view: &NSView) -> String {
    view.class().name().to_string_lossy().into_owned()
}

/// What the content view's hit test finds at `at` (content coordinates): `web view` (or a view
/// inside it), or the class of what else.
pub(super) fn hit(content: &NSView, at: NSPoint, web: &NSView) -> String {
    // SAFETY: main thread; the content view's superview is the window's frame view.
    let superview = unsafe { content.superview() };
    let at = content.convertPoint_toView(at, superview.as_deref());
    match content.hitTest(at) {
        Some(view) if view.isDescendantOf(web) => "web view".to_string(),
        Some(view) => class_name(&view),
        None => "nothing".to_string(),
    }
}

/// A point in GPUI's coordinates as AppKit's, in a content view `height` high.
pub(super) fn to_content(p: Point<Pixels>, height: f64) -> NSPoint {
    NSPoint::new(
        f64::from(f32::from(p.x)),
        height - f64::from(f32::from(p.y)),
    )
}

pub(super) fn first_responder_is(window: &NSWindow, view: &NSView) -> bool {
    let view: &NSResponder = view;
    window
        .firstResponder()
        .is_some_and(|r| std::ptr::eq(&*r, view))
}

/// Who has the keyboard: `web view`, `GPUIView`, or the responder's class.
pub(super) fn responder_name(window: &NSWindow, web: &NSView, gpui: &NSView) -> String {
    if first_responder_is(window, web) {
        "web view".to_string()
    } else if first_responder_is(window, gpui) {
        "GPUIView".to_string()
    } else {
        window.firstResponder().map_or("none".to_string(), |r| {
            r.class().name().to_string_lossy().into_owned()
        })
    }
}

/// A key-down event for `window` with `flags` held, on the key at `code`.
pub(super) fn key_event(
    window: &NSWindow,
    chars: &str,
    code: u16,
    flags: NSEventModifierFlags,
) -> Result<Retained<NSEvent>, String> {
    key_event_of(window, NSEventType::KeyDown, chars, code, flags)
}

/// A key event of `kind` with no modifiers.
pub(super) fn plain_key_event(
    window: &NSWindow,
    kind: NSEventType,
    chars: &str,
    code: u16,
) -> Result<Retained<NSEvent>, String> {
    key_event_of(window, kind, chars, code, NSEventModifierFlags::empty())
}

pub(super) fn key_event_of(
    window: &NSWindow,
    kind: NSEventType,
    chars: &str,
    code: u16,
    flags: NSEventModifierFlags,
) -> Result<Retained<NSEvent>, String> {
    let chars = NSString::from_str(chars);
    NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
        kind,
        NSPoint::new(0.0, 0.0),
        flags,
        0.0,
        window.windowNumber(),
        None,
        &chars,
        &chars,
        false,
        code,
    )
    .ok_or_else(|| "no key event".to_string())
}

/// A mouse event of `kind` at `at` (content coordinates) for `window`.
pub(super) fn mouse_event(
    window: &NSWindow,
    content: &NSView,
    kind: NSEventType,
    at: NSPoint,
) -> Result<Retained<NSEvent>, String> {
    let at = content.convertPoint_toView(at, None);
    mouse_event_with(window, kind, at, NSEventModifierFlags::empty())
}

/// A mouse event of `kind` at `at` (the window's coordinates) with `flags` held.
pub(super) fn mouse_event_with(
    window: &NSWindow,
    kind: NSEventType,
    at: NSPoint,
    flags: NSEventModifierFlags,
) -> Result<Retained<NSEvent>, String> {
    NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
        kind,
        at,
        flags,
        0.0,
        window.windowNumber(),
        None,
        0,
        1,
        1.0,
    )
    .ok_or_else(|| "no mouse event".to_string())
}

/// CoreGraphics' event, only ever pointed at.
#[repr(C)]
struct CgEvent([u8; 0]);

// SAFETY: how Objective-C writes a `CGEventRef`.
unsafe impl RefEncode for CgEvent {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct("__CGEvent", &[]));
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventCreateScrollWheelEvent2(
        source: *const c_void,
        units: u32,
        wheels: u32,
        down: i32,
        across: i32,
        third: i32,
    ) -> *mut CgEvent;
    fn CGEventSetLocation(event: *mut CgEvent, at: NSPoint);
    fn CGMainDisplayID() -> u32;
    fn CGDisplayBounds(display: u32) -> NSRect;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(it: *const c_void);
}

/// The wheel turned at `at`, for what is there to go `down` points. AppKit makes none for a window, and has one of no
/// window at its place on the screen: `at` is given as that.
pub(super) fn wheel_event(at: NSPoint, down: i32) -> Result<Retained<NSEvent>, String> {
    const PIXELS: u32 = 0;
    // SAFETY: plain values in; the event is checked, released once, and AppKit keeps what it needs of it.
    unsafe {
        let event = CGEventCreateScrollWheelEvent2(std::ptr::null(), PIXELS, 1, -down, 0, 0);
        if event.is_null() {
            return Err("no wheel event".into());
        }
        let screen = CGDisplayBounds(CGMainDisplayID()).size.height;
        CGEventSetLocation(event, NSPoint::new(at.x, screen - at.y));
        let wheel: Option<Retained<NSEvent>> = msg_send![NSEvent::class(), eventWithCGEvent: event];
        CFRelease(event.cast());
        wheel.ok_or_else(|| "no wheel event".to_string())
    }
}

pub(super) fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}

pub(super) fn rect_json(r: NSRect) -> Value {
    json!([r.origin.x, r.origin.y, r.size.width, r.size.height])
}

pub(super) fn bounds_json(b: Bounds<Pixels>) -> Value {
    json!([
        f32::from(b.origin.x),
        f32::from(b.origin.y),
        f32::from(b.size.width),
        f32::from(b.size.height)
    ])
}

/// `Err` naming `what` and showing `got` unless `ok`.
pub(super) fn check(ok: bool, what: &str, got: &impl Debug) -> Result<(), String> {
    if ok {
        Ok(())
    } else {
        Err(format!("{what}: got {got:?}"))
    }
}
