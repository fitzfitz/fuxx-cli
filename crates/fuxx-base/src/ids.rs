//! Typed ids (Arch 2a): the numbers that name a workspace, a pane and a tab, each its own type so
//! one can't be passed where another is meant. Plain `u64` inside; GPUI-free, shared by every crate.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WorkspaceId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PaneId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TabId(pub u64);

#[cfg(test)]
#[path = "ids_tests.rs"]
mod tests;
