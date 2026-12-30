//! Making, renaming and deleting a local branch. Each reads its facts again right before git changes anything, and nothing
//! is forced: what git refuses stays refused.
//!
//! Must not: touch origin, or a branch it wasn't asked about.

mod create;
mod delete;
mod held;
mod rename;

use crate::branch_name::BadName;

pub use create::create;
pub use delete::{DeleteFacts, NoDelete, ahead, delete, may_delete};
pub use held::held;
pub use rename::{NoRename, may_rename, rename};

/// Why nothing was done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotDone {
    Name(BadName),
    Rename(NoRename),
    Delete(NoDelete),
    /// It isn't at the commit it was asked about any more, or gone.
    Moved,
    /// git's own words.
    Git(String),
}

impl NotDone {
    fn silent() -> Self {
        NotDone::Git("git gave no answer".into())
    }
}
