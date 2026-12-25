//! The one open overlay, whatever its type, asked for by type. Opening one drops the one before it, so two are never open.
//! Must not: move the keyboard, or draw (it hands the host the open one's functions, which take the host whole).

use std::any::Any;

use gpui::{AnyElement, App, Context, FocusHandle, Window};

use super::{Overlay, Refocus};

/// An overlay's `render`.
pub type RenderFn<H> = fn(&mut H, &mut Window, &mut Context<H>) -> Option<AnyElement>;

/// An overlay's `take_close`.
pub type CloseFn<H> = fn(&mut H, &mut Window, &mut Context<H>) -> bool;

/// Any overlay of `H`, its type out of sight.
trait AnyOverlay<H>: Any {
    fn closes_with_focus(&self) -> bool;
    fn stands(&self, host: &H) -> bool;
    fn keeps_keyboard(&self, why: Refocus, window: &Window, cx: &App) -> Option<FocusHandle>;
    fn render_fn(&self) -> RenderFn<H>;
    fn close_fn(&self) -> CloseFn<H>;
}

impl<H: 'static, T: Overlay<H>> AnyOverlay<H> for T {
    fn closes_with_focus(&self) -> bool {
        T::CLOSES_WITH_FOCUS
    }

    fn stands(&self, host: &H) -> bool {
        Overlay::stands(self, host)
    }

    fn keeps_keyboard(&self, why: Refocus, window: &Window, cx: &App) -> Option<FocusHandle> {
        Overlay::keeps_keyboard(self, why, window, cx)
    }

    fn render_fn(&self) -> RenderFn<H> {
        T::render
    }

    fn close_fn(&self) -> CloseFn<H> {
        T::take_close
    }
}

/// The overlay open over host `H`'s window, if one is.
pub struct OverlaySlot<H> {
    open: Option<Box<dyn AnyOverlay<H>>>,
    /// The last one fell (`fall`), and the host hasn't heard yet.
    fell: bool,
}

impl<H> Default for OverlaySlot<H> {
    fn default() -> Self {
        Self {
            open: None,
            fell: false,
        }
    }
}

impl<H: 'static> OverlaySlot<H> {
    /// `overlay` is the open one; what was open goes. (A host closes that first, before `overlay` takes the keyboard: a
    /// box's late "lost focus" then finds itself gone.)
    pub fn open<T: Overlay<H>>(&mut self, overlay: T) {
        self.open = Some(Box::new(overlay));
        self.fell = false;
    }

    /// The open overlay, if it's a `T`.
    pub fn get<T: Overlay<H>>(&self) -> Option<&T> {
        let open: &dyn Any = self.open.as_deref()?;
        open.downcast_ref()
    }

    /// The open overlay to change in place, if it's a `T`.
    pub fn get_mut<T: Overlay<H>>(&mut self) -> Option<&mut T> {
        let open: &mut dyn Any = self.open.as_deref_mut()?;
        open.downcast_mut()
    }

    /// Close it, if it's a `T`, and have it; another type's stays open.
    pub fn take<T: Overlay<H>>(&mut self) -> Option<T> {
        if !self.is::<T>() {
            return None;
        }
        let open: Box<dyn Any> = self.open.take()?;
        open.downcast().ok().map(|open| *open)
    }

    /// Whether a `T` is open.
    pub fn is<T: Overlay<H>>(&self) -> bool {
        self.get::<T>().is_some()
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    pub fn close(&mut self) {
        self.open = None;
    }

    /// Close it because what it was about went (`stands`), maybe with the keyboard: nobody chose where that goes, so the
    /// host asks (`take_fallen`) once it is seen lost.
    pub fn fall(&mut self) {
        self.fell |= self.is_open();
        self.close();
    }

    /// Whether one fell since last asked, with none opened after it.
    pub fn take_fallen(&mut self) -> bool {
        std::mem::take(&mut self.fell)
    }

    /// The keyboard is going to a tab: one that closes with that goes (`Overlay::CLOSES_WITH_FOCUS`).
    pub fn close_with_focus(&mut self) {
        if self.open.as_ref().is_some_and(|o| o.closes_with_focus()) {
            self.close();
        }
    }

    /// What the open one is about is still there (`Overlay::stands`); true with none open.
    pub fn stands(&self, host: &H) -> bool {
        self.open.as_ref().is_none_or(|o| o.stands(host))
    }

    /// Where the keyboard stays when it was about to go to the focused tab (`Overlay::keeps_keyboard`).
    pub fn keeps_keyboard(&self, why: Refocus, window: &Window, cx: &App) -> Option<FocusHandle> {
        self.open.as_ref()?.keeps_keyboard(why, window, cx)
    }

    /// The open one's `render`, to call with the host.
    pub fn render_fn(&self) -> Option<RenderFn<H>> {
        Some(self.open.as_ref()?.render_fn())
    }

    /// The open one's `take_close`, to call with the host.
    pub fn close_fn(&self) -> Option<CloseFn<H>> {
        Some(self.open.as_ref()?.close_fn())
    }
}

#[cfg(test)]
#[path = "slot_tests.rs"]
mod tests;
