//! The browser window's class: the shortcuts it answers itself, and how it comes to the front. Must not: reach fuxx's
//! own key bindings.

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSBackingStoreType, NSEvent, NSEventModifierFlags, NSResponder, NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{NSObject, NSPoint, NSRect};

use super::{WINDOW_SIZE, bar};

/// How `bring_to_front` orders the window.
#[derive(Debug, PartialEq)]
pub(crate) enum FrontOrder {
    TakeKeyboard,
    KeepKeyboard,
}

pub(crate) fn front_order(take_keyboard: bool) -> FrontOrder {
    if take_keyboard {
        FrontOrder::TakeKeyboard
    } else {
        FrontOrder::KeepKeyboard
    }
}

/// A shortcut the browser window answers itself.
#[derive(Debug, PartialEq)]
enum WindowKey {
    Close,
    Undo,
    Redo,
    /// ⌘= / ⌘+ / ⌘- / ⌘0: the terminals' font size, which is not this window's to change.
    FontSize,
    /// ⌘L: the address field.
    FocusAddress,
}

/// The browser window's own shortcuts: ⌘W, ⌘Z and ⇧⌘Z, ⌘L, and the font-size keys it swallows.
/// `key` is the key pressed without
/// modifiers other than shift (⇧⌘Z gives `Z`).
fn window_key(key: &str, cmd: bool, shift: bool, alt: bool, ctrl: bool) -> Option<WindowKey> {
    if !cmd || alt || ctrl {
        return None;
    }
    match (key.to_ascii_lowercase().as_str(), shift) {
        ("w", false) => Some(WindowKey::Close),
        ("z", false) => Some(WindowKey::Undo),
        ("z", true) => Some(WindowKey::Redo),
        // ⌘+ is shift-=, so shift is free for the two that can be typed either way.
        ("=" | "+", _) | ("-" | "0", false) => Some(WindowKey::FontSize),
        ("l", false) => Some(WindowKey::FocusAddress),
        _ => None,
    }
}

/// The key codes (U.S. keyboard places) of W, Z, L, `=`, `-` and 0 (`kVK_ANSI_W` and so on).
const KEY_W: u16 = 0x0D;
const KEY_L: u16 = 0x25;
const KEY_Z: u16 = 0x06;
const KEY_EQUAL: u16 = 0x18;
const KEY_MINUS: u16 = 0x1B;
const KEY_ZERO: u16 = 0x1D;

/// The key a shortcut is read as, the way AppKit's menus read it: the key's own character
/// (`chars`, without modifiers) when the layout types Latin letters, else (another script, or
/// none) the letter at that place on a U.S. keyboard. So ⌘W is the same key for the browser
/// window as for the menus on every layout, and never falls through to Close Tab.
fn shortcut_letter(chars: Option<&str>, key_code: u16) -> Option<char> {
    let mut typed = chars.unwrap_or_default().chars();
    match (typed.next(), typed.next()) {
        (Some(c), None) if c.is_ascii() => Some(c.to_ascii_lowercase()),
        _ => match key_code {
            KEY_W => Some('w'),
            KEY_Z => Some('z'),
            KEY_L => Some('l'),
            KEY_EQUAL => Some('='),
            KEY_MINUS => Some('-'),
            KEY_ZERO => Some('0'),
            _ => None,
        },
    }
}

/// `window_key` for a key event.
fn key_of(event: &NSEvent) -> Option<WindowKey> {
    let flags = event.modifierFlags();
    let chars = event.charactersIgnoringModifiers().map(|c| c.to_string());
    let key = shortcut_letter(chars.as_deref(), event.keyCode())?;
    window_key(
        &key.to_string(),
        flags.contains(NSEventModifierFlags::Command),
        flags.contains(NSEventModifierFlags::Shift),
        flags.contains(NSEventModifierFlags::Option),
        flags.contains(NSEventModifierFlags::Control),
    )
}

/// A titled-or-not window of the browser's size that AppKit doesn't release on close.
/// It answers its own shortcuts (see `ShortcutWindow`).
pub(crate) fn new_window(mtm: MainThreadMarker, style: NSWindowStyleMask) -> Retained<NSWindow> {
    let frame = NSRect::new(NSPoint::new(0.0, 0.0), WINDOW_SIZE);
    let this = ShortcutWindow::alloc(mtm).set_ivars(());
    // SAFETY: main thread; NSWindow's own initialiser, with valid arguments. The window is
    // owned by `Retained`, not by AppKit's close-releases-it rule.
    let window: Retained<ShortcutWindow> = unsafe {
        msg_send![
            super(this),
            initWithContentRect: frame,
            styleMask: style,
            backing: NSBackingStoreType::Buffered,
            defer: false,
        ]
    };
    // SAFETY: as above; AppKit keeps the window until `Retained` lets it go.
    unsafe { window.setReleasedWhenClosed(false) };
    Retained::into_super(window)
}

define_class!(
    // SAFETY: NSWindow may be subclassed; `ShortcutWindow` has no ivars and no `Drop`.
    #[unsafe(super(NSWindow, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    struct ShortcutWindow;

    impl ShortcutWindow {
        #[unsafe(method(performKeyEquivalent:))]
        fn perform_key_equivalent(&self, event: &NSEvent) -> bool {
            self.key_equivalent(event)
        }
    }
);

impl ShortcutWindow {
    /// Most of fuxx's menu items answer only fuxx's own window, so this window takes ⌘W itself
    /// (before the page sees it: closing is the window's, as in Safari), ⌘L likewise when the
    /// bar has its address field, and ⌘Z / ⇧⌘Z once the
    /// page has passed on them (WebKit sends a key the page didn't handle round again). Undo
    /// goes to the window's undo manager. Cut, copy, paste and select all come from fuxx's Edit
    /// menu, as the standard selectors. The exception is View's font size (⌘= ⌘+ ⌘- ⌘0), an
    /// app-wide action that would resize every terminal from here: the window swallows those
    /// keys and does nothing.
    fn key_equivalent(&self, event: &NSEvent) -> bool {
        let key = key_of(event);
        if key == Some(WindowKey::Close) {
            self.close();
            return true;
        }
        if key == Some(WindowKey::FontSize) {
            return true;
        }
        if key == Some(WindowKey::FocusAddress) && bar::focus_address(self) {
            return true;
        }
        // SAFETY: NSWindow's own `performKeyEquivalent:`, with the event it was given.
        let handled: bool = unsafe { msg_send![super(self), performKeyEquivalent: event] };
        if handled {
            return true;
        }
        let action = match key {
            Some(WindowKey::Undo) => sel!(undo:),
            Some(WindowKey::Redo) => sel!(redo:),
            _ => return false,
        };
        // Up the window's own responder chain only (the page's view, the window, which keeps
        // the undo manager): never to the app, whose delegate is GPUI's.
        let sender: &AnyObject = self.as_ref();
        // SAFETY: main thread; standard actions that take any sender.
        unsafe {
            match self.firstResponder() {
                Some(first) => first.tryToPerform_with(action, Some(sender)),
                None => self.tryToPerform_with(action, Some(sender)),
            }
        }
    }
}

#[cfg(test)]
#[path = "keys_tests.rs"]
mod tests;
