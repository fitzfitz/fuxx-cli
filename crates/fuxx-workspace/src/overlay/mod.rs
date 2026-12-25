//! What opens over the window (Arch 3c): a box you type in, a menu, a popover, a panel. The shell shows one at a time and
//! holds it in one slot (`OverlaySlot`); each says for itself how it is drawn, when it falls, and whether it keeps the
//! keyboard (`Overlay`), so a new one is one type with one `impl`. Must not: name an overlay.

mod slot;

use gpui::{AnyElement, App, Context, FocusHandle, Window};

pub use slot::{CloseFn, OverlaySlot, RenderFn};

/// Why the keyboard is about to go to the focused tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refocus {
    /// Something asked for it (a pick, a click, a closed box).
    Any,
    /// The tab that had the focus closed under the overlay (a script, a program that ended).
    TabClosed,
}

/// Something open over host `H`'s window. The value owns what belongs to it (its view, what it is about, its
/// subscriptions): they go with it.
pub trait Overlay<H>: 'static {
    /// It closes when the keyboard goes to a tab (a menu, a popover); a box ends on losing it itself.
    const CLOSES_WITH_FOCUS: bool = false;

    /// Drawn over the window; none: it draws itself in place (a rename box, in its row or tab), or has nothing to show.
    fn render(host: &mut H, window: &mut Window, cx: &mut Context<H>) -> Option<AnyElement>;

    /// What it is about is still there (a menu's tab).
    fn stands(&self, _host: &H) -> bool {
        true
    }

    /// The keyboard is about to go to the focused tab: this keeps it instead, there.
    fn keeps_keyboard(&self, _why: Refocus, _window: &Window, _cx: &App) -> Option<FocusHandle> {
        None
    }

    /// ⌘W closes it, not the tab behind it. False: it doesn't take ⌘W.
    fn take_close(_host: &mut H, _window: &mut Window, _cx: &mut Context<H>) -> bool {
        false
    }
}
