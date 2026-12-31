//! How a page is shown in its tab, whatever draws it (Browser 3): placed over its part of the window or hidden, and who has
//! the keyboard. What is done with the page itself is `Engine`'s. Must not: name an engine but for what only one can do, or know the tab.

use std::rc::Rc;

use gpui::{Bounds, Pixels, Point};

use crate::chromium::ChromiumPage;
use crate::engine::Engine;
use crate::webkit::Page;

pub trait Surface {
    /// The page: loading, scripts, its state.
    fn page(&self) -> &dyn Engine;

    /// Cover the placeholder at `bounds` in a window whose content is `content_height` high, or hide (`hidden`). Called
    /// from the placeholder's prepaint, every frame. A page that has the keyboard gives it back before it hides.
    fn place(&self, bounds: Bounds<Pixels>, content_height: Pixels, hidden: bool);
    /// Hide it (not placed this frame, or the hide rule), giving the keyboard back first if it had it.
    fn hide(&self);
    /// Take it out of the window now, the page stopped (its tab closed): it never shows again, whoever still holds it.
    fn remove(&self);

    /// Whether the page has the keyboard.
    fn has_keyboard(&self) -> bool;
    /// Give the page the keyboard; false when it couldn't be.
    fn take_keyboard(&self) -> bool;
    /// Give the keyboard back to fuxx; false when it couldn't be.
    fn give_keyboard_back(&self) -> bool;

    /// Where the page was clicked, in GPUI's coordinates, while fuxx hasn't caught up yet (its keyboard isn't to be taken
    /// away meanwhile); `settle_click` once it has.
    fn clicked_at(&self) -> Option<Point<Pixels>>;
    fn settle_click(&self);

    /// The page takes macOS's light or dark (its `prefers-color-scheme`), as it is now.
    fn follow_appearance(&self);

    /// The page when GPUI is to draw it and gives it its mouse and keys; none for one that does both itself, in a view of
    /// its own over the window.
    fn drawn(self: Rc<Self>) -> Option<Rc<ChromiumPage>> {
        None
    }

    /// The page for a browser window (Pop Out), out of fuxx's own; itself again when it can't move there.
    fn into_window(self: Rc<Self>) -> Result<Page, Rc<dyn Surface>>;
}
