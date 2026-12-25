//! One popup (Arch 3a): **where** a popup or tip sits (`Placement`) and **when** a popup closes
//! (`dismiss`); what is inside stays the caller's. Every anchored element in fuxx goes through
//! here, so `anchored(` appears only in the kit (`source_scan`). Must not: draw a popup's inside.

mod dismiss;
mod placement;

pub use dismiss::{Buttons, ClosedAt, Press, backdrop, closes_unless_busy, on_press, outside};
pub use placement::{Placement, TOP_PANEL_TOP, flip_at, placed, top_centre};
