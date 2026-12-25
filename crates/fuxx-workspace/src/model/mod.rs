//! The shell's layout rules (Arch 3c): the split tree a workspace's panes sit in, the gaps a drag opens, and the
//! sidebar's groups. Pure, so every rule is unit-tested. Must not: use GPUI, or name a feature (a tab kind, a session).

pub mod drag_gap;
pub mod groups;
pub mod split_tree;
