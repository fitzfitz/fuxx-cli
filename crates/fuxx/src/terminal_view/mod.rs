//! The terminal tab's view (Arch 4b, on its way to `fuxx-terminal-ui`): its `actions`, the `view` and what a frame
//! `paint`s. Must not: hold what needs the workspace.

pub mod actions;
pub mod paint;
pub mod view;

pub use actions::*;
pub use paint::paint_fixed_screen;
pub use view::{TerminalEvent, TerminalView};
