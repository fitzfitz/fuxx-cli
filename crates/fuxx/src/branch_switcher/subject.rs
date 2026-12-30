//! The branch a step is about, and where a new one may start. Pure.
//!
//! Must not: draw, or run git.

use fuxx_git::branch_list::{Head, Mark, Row, Target, typed_name};
use fuxx_git::worktrees::Base;

/// Where a new branch starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Stem {
    /// The default branch: the one here, or origin's where there is none.
    Main(Target),
    /// Where you are: your branch, or the commit when you are on none. `full` is what git is given: a worktree is made
    /// from the main folder, whose HEAD may be another.
    Here { name: String, full: String },
}

impl Stem {
    pub fn name(&self) -> &str {
        match self {
            Stem::Main(target) => target.name(),
            Stem::Here { name, .. } => name,
        }
    }

    pub fn full(&self) -> String {
        match self {
            Stem::Main(target) => target.full(),
            Stem::Here { full, .. } => full.clone(),
        }
    }
}

/// Where a new branch may start, the one that is chosen unless you say first; none: there is no commit yet.
pub(super) fn stems(head: &Head, base: Option<&Base>) -> Vec<Stem> {
    let here = match head {
        Head::Branch(name) => Stem::Here {
            name: name.clone(),
            full: format!("refs/heads/{name}"),
        },
        Head::Detached(commit) => Stem::Here {
            name: commit.clone(),
            full: commit.clone(),
        },
        Head::Unborn(_) => return Vec::new(),
    };
    let on_it = |base: &&Base| matches!(head, Head::Branch(name) if *name == base.name);
    let main = base.filter(|base| !on_it(base)).map(|base| {
        let here = Target::Local(base.name.clone());
        match base.refs.contains(&here.full()) {
            true => Stem::Main(here),
            false => Stem::Main(Target::Origin(base.name.clone())),
        }
    });
    main.into_iter().chain([here]).collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Subject {
    There(Target),
    New { name: String, from: Stem },
}

impl Subject {
    pub fn name(&self) -> &str {
        match self {
            Subject::There(target) => target.name(),
            Subject::New { name, .. } => name,
        }
    }

    /// The branch whose files a switch to it brings; none: those you have.
    pub fn counts(&self) -> Option<Target> {
        match self {
            Subject::There(target)
            | Subject::New {
                from: Stem::Main(target),
                ..
            } => Some(target.clone()),
            Subject::New { .. } => None,
        }
    }

    /// Whether `rows` still have it to go to; a new one: whether they still don't have it.
    pub fn stands(&self, rows: &[Row]) -> bool {
        match self {
            Subject::There(target) => rows
                .iter()
                .any(|r| r.target == *target && r.mark != Mark::Current),
            Subject::New { name, .. } => typed_name(rows, name).is_some(),
        }
    }
}

#[cfg(test)]
#[path = "subject_tests.rs"]
mod tests;
