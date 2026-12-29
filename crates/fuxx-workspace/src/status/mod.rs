//! What stands in the status bar (Arch 3c): each item registers how to make its piece (`StatusItem`), a piece says how wide
//! each of its forms is and when it gives way to the next (`StatusPiece`), and one rule fits them all to the bar's room
//! (`fit`), so a new item is one record and one line in the list. What their popovers share and can be worked out apart from
//! drawing is here too: a gauge's cells (`cells`), who has a colour (`spaces`), order and quiet (`order`). Must not: name an item.

mod cells;
mod fit;
mod order;
mod spaces;

use gpui::{AnyElement, Context, Window};

pub use cells::{Gauge, fill, memory_step, row_cells};
pub use fit::{Form, Side, fit};
pub use order::{quiet, steady};
pub use spaces::{Spaces, assign};

/// Makes an item's piece for this frame; none: it has nothing to show.
pub type PieceFn<H> = fn(&mut H, &mut Window, &mut Context<H>) -> Option<StatusPiece<H>>;

/// Draws a piece in the form (its place in `StatusPiece::forms`) that fitted.
pub type DrawFn<H> = Box<dyn FnOnce(&mut H, usize, &mut Window, &mut Context<H>) -> AnyElement>;

/// One item's part of the bar, for one frame: measured and drawn from the same facts, read once.
pub struct StatusPiece<H> {
    pub side: Side,
    /// How it can be drawn, widest first.
    pub forms: Vec<Form>,
    /// Not called for a form 0 wide.
    pub draw: DrawFn<H>,
}

/// What an item opens over the window (Escape closes it).
pub struct Popover<H> {
    pub is_open: fn(&H) -> bool,
    pub close: fn(&mut H),
}

/// One item of the bar, as its module registers it.
pub struct StatusItem<H> {
    pub piece: PieceFn<H>,
    pub popover: Option<Popover<H>>,
}
