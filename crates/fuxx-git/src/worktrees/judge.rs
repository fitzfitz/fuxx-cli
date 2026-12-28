//! Whether a worktree may go, and what becomes of its branch: facts in, a verdict out. Pure.
//!
//! Must not: run git, or take what couldn't be read for "nothing there": that blocks.

use std::path::Path;

use super::{Base, Holds, Listed};

/// What the caller knows of a worktree's lock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lock {
    None,
    /// The process that locked it runs.
    Live,
    /// The process that locked it is gone: left behind.
    Gone,
    /// Nobody reads this reason (yours, or another program's).
    Unknown(String),
}

pub struct Facts<'a> {
    pub at: &'a Listed,
    /// None: git didn't answer.
    pub holds: Option<&'a Holds>,
    pub base: Option<&'a Base>,
    /// A tab works there.
    pub used: bool,
    pub lock: Lock,
    /// Another worktree has its branch checked out.
    pub shared: bool,
    /// Other worktrees in its folder (`inside`).
    pub inside: usize,
}

/// Why it can't go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    /// The project's own folder.
    Main,
    /// git didn't say what it holds.
    Unread,
    Used,
    /// The lock's reason.
    Locked(String),
    /// This many files not committed.
    Files(usize),
    /// Commits no branch, tag or remote has.
    Orphans,
    /// This many other worktrees lie in its folder and would go with it.
    Inside(usize),
    /// This is half done there ("a rebase"): what it set aside is nowhere else.
    Paused(&'static str),
    /// This many files git was told to overlook: nobody knows whether they changed.
    Hidden(usize),
}

/// How many of `listed` lie in the folder `at`, or 1 when only the repository itself (`home`) does. git takes them along
/// without a word when their folder is ignored.
pub fn inside(at: &Path, home: &Path, listed: &[Listed]) -> usize {
    let within = |path: &Path| path != at && path.starts_with(at);
    let there = listed.iter().filter(|l| within(&l.path)).count();
    there.max(usize::from(within(home)))
}

/// What becomes of its branch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Branch {
    /// The default branch has all of it.
    Goes,
    /// It has this many commits the default branch doesn't.
    Stays(u32),
    /// It is the default branch, another worktree has it, or no default branch is known.
    Kept,
    /// Detached: it has none.
    None,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Blocked(Block),
    /// `sure`: a default branch was there to judge by.
    Goes {
        branch: Branch,
        sure: bool,
    },
}

impl Verdict {
    /// Everything in it is somewhere else too: what Clean up may take.
    pub fn nothing_to_lose(&self) -> bool {
        matches!(self, Verdict::Goes { branch, sure: true } if !matches!(branch, Branch::Stays(_)))
    }
}

/// The first reason of Main, Unread, Used, Locked, Inside, Files, Paused, Orphans; else what becomes of the branch.
pub fn judge(facts: &Facts) -> Verdict {
    match block(facts) {
        Err(block) => Verdict::Blocked(block),
        Ok(ahead) => Verdict::Goes {
            branch: branch(facts, ahead),
            sure: facts.base.is_some(),
        },
    }
}

/// Nothing blocks: the commits the default branch lacks (none: no default branch is known).
fn block(facts: &Facts) -> Result<Option<u32>, Block> {
    if facts.at.main {
        return Err(Block::Main);
    }
    let holds = facts.holds.ok_or(Block::Unread)?;
    if facts.base.is_some() && holds.ahead.is_none() {
        return Err(Block::Unread);
    }
    if facts.used {
        return Err(Block::Used);
    }
    match (&facts.lock, &facts.at.lock) {
        (Lock::Unknown(reason), _) => return Err(Block::Locked(reason.clone())),
        (Lock::Live, reason) => return Err(Block::Locked(reason.clone().unwrap_or_default())),
        // git says locked and nobody looked at why.
        (Lock::None, Some(reason)) => return Err(Block::Locked(reason.clone())),
        (Lock::Gone, _) | (Lock::None, None) => {}
    }
    // Before the files: one that isn't ignored is among them.
    if facts.inside > 0 {
        return Err(Block::Inside(facts.inside));
    }
    match holds.files() {
        0 => {}
        n => return Err(Block::Files(n)),
    }
    if let Some(what) = holds.paused {
        return Err(Block::Paused(what));
    }
    if holds.orphans {
        return Err(Block::Orphans);
    }
    Ok(facts.base.and(holds.ahead))
}

fn branch(facts: &Facts, ahead: Option<u32>) -> Branch {
    let Some(name) = &facts.at.branch else {
        return Branch::None;
    };
    let default = facts.base.is_some_and(|b| b.name == *name);
    match ahead {
        _ if default || facts.shared => Branch::Kept,
        None => Branch::Kept,
        Some(0) => Branch::Goes,
        Some(n) => Branch::Stays(n),
    }
}

#[cfg(test)]
#[path = "judge_tests.rs"]
mod tests;
