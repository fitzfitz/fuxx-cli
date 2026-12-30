//! Who works in which worktree, and going there: shared by the right sidebar's Worktrees panel and the branch popup.
//!
//! `look` is one look at a repository: `seats` are the tabs, `steps` says where their agents worked, `worked` keeps that with
//! a tab, `place` puts them in the worktrees, `making` leaves out one that is still being made. `opens` goes to one.
//!
//! Must not: know who asks (`worktrees_panel`, `branch_switcher`), or draw.

mod look;
mod making;
pub(crate) mod opens;
mod place;
mod seats;
mod steps;
mod worked;

pub(crate) use look::{Look, look};
pub(crate) use making::Making;
pub(crate) use opens::{Opens, choices, first_choice};
pub(crate) use place::{Held, Placement};
pub(crate) use seats::{Seat, seats_everywhere};
