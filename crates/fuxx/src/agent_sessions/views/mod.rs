//! The Sessions group's views in Settings → Agents (M11az). This file is the views' door.

mod group;
mod list;
mod shared;
mod sidebar;

#[cfg(test)]
pub(crate) use group::EMPTY;
pub(crate) use group::{SessionsGroup, keep_switch};
