//! The Sessions group's views in Settings → Agents (M11az). This file is the views' door.

mod group;
mod list;
mod shared;
mod side_foot;
mod side_row;
mod sidebar;

#[cfg(test)]
pub(crate) use group::EMPTY;
pub(crate) use group::{SessionsGroup, keep_switch};
#[cfg(test)]
pub(crate) use side_row::row_meta;
