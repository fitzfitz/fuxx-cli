//! The marks (Arch 3a): the status mark that says what a session is doing.

mod badge;
pub mod mark_view;
mod slot;
mod status_mark;

pub use badge::{BADGE, BADGE_OUT, BADGE_RING, badge, badge_mark};
pub use slot::{MARK_SLOT, mark_size, mark_slot};
pub use status_mark::*;
