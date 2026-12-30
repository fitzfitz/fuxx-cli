//! What a new branch, or a renamed one, may be called.
//!
//! Must not: change anything.

use std::path::Path;

use crate::branches::valid_branch;

/// Why a name can't be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BadName {
    Empty,
    /// git takes no branch of that name.
    Refused,
    /// A branch has it.
    Branch,
    /// This branch is in the way: git can't have both `feat` and `feat/x`.
    Beside(String),
    /// Something is in its folder already.
    Folder,
    /// It would go inside this worktree.
    Inside(String),
}

/// Why no branch can be called `name` beside these `branches`; none: one can.
pub fn bad_branch(git: &Path, root: &Path, name: &str, branches: &[String]) -> Option<BadName> {
    if !name.is_empty() && !valid_branch(git, root, name) {
        return Some(BadName::Refused);
    }
    clash(name, branches)
}

/// `bad_branch` but for what only git can say of the name (`Refused`).
pub fn clash(name: &str, branches: &[String]) -> Option<BadName> {
    if name.is_empty() {
        return Some(BadName::Empty);
    }
    if branches.iter().any(|b| same(b, name)) {
        return Some(BadName::Branch);
    }
    let low = |s: &str| s.to_lowercase();
    let under = |a: &str, b: &str| low(a).starts_with(&format!("{}/", low(b)));
    let beside = branches.iter().find(|b| under(b, name) || under(name, b));
    beside.map(|b| BadName::Beside(b.clone()))
}

/// A Mac's disk takes `Feat` and `feat` for one, for the branch's file as for a folder of its name.
pub(crate) fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// `typed` as a name: the spaces around it gone, those inside a `-`.
pub fn tidy(typed: &str) -> String {
    typed.split_whitespace().collect::<Vec<_>>().join("-")
}

#[cfg(test)]
#[path = "branch_name_tests.rs"]
mod tests;
