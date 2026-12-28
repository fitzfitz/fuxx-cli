//! What joins `fuxx-terminal-ui` to the workspace (Arch 4b): `tab_item` (the terminal tab on the registry), `seats` (its
//! view put in its tab, and let go with its session), `restore` (the layout from a saved file), `command` (what the
//! prompt's command does to a session), `ssh` (opening, holding and reconnecting an SSH session). Here until the shell
//! leaves too (4e). Must not: draw a terminal, or hold a rule only terminals have.

mod command;
mod restore;
mod seats;
mod ssh;
pub(crate) mod tab_item;

#[cfg(test)]
pub use restore::from_saved;
pub use restore::{SavedFocus, from_state, saved_focus};
pub use ssh::Place;
pub(crate) use ssh::{Disconnected, check_restored, checked_launches};
