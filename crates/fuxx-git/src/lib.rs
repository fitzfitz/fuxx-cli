//! fuxx's git code (Arch 2a, design 2026-12-09, layer 1): finding and running git with a cap (`run`),
//! a work tree's status and a file's changes (`status`), staging and committing (`stage`, `commit`),
//! branches, switching and syncing (`branches`, `branch_list`, `sync`), making, renaming and deleting one
//! (`branch_edit`, `branch_name`), the worktrees and whether one may
//! go (`worktrees`), and the history graph and its lanes (`graph`, `graph_layout`). GPUI-free; builds on `fuxx-text` for diffs and matching.
//! Must not: depend on GPUI or on the app.

pub mod branch_edit;
pub mod branch_list;
pub mod branch_name;
pub mod branches;
pub mod commit;
pub mod graph;
pub mod graph_layout;
mod in_way;
pub mod run;
pub mod stage;
pub mod status;
pub mod sync;
mod track;
pub mod worktrees;
