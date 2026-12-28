//! What joins `fuxx-terminal-ui` to the workspace (Arch 4b): `restore` (the layout from a saved file). Here until the
//! shell leaves too (4e). Must not: draw a terminal, or hold a rule only terminals have.

mod restore;

#[cfg(test)]
pub use restore::from_saved;
pub use restore::{SavedFocus, from_state, saved_focus};
