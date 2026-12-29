//! The CPU time fuxx's processes used between two samples (M11bo): a running one's growth, all of a new one's, and
//! what ended ones used, which macOS adds to their parent's children time once it collects them. Pure.
//!
//! An ended process was partly counted while it ran: what it had at the sample before comes off its nearest running
//! ancestor's children time. A process that is only new to fuxx (it started before the last sample) is a base, and one
//! that left fuxx's tree but runs on (`Sample::elsewhere`) takes nothing back.
//!
//! What macOS won't tell of (`Sample::refused`: `top`, `sudo`) is in no one's numbers while it runs. When it ends, all its time
//! comes to its parent at once, however long ago it was used: that read's children time is only a base. Must not: read
//! processes.

use std::collections::HashMap;

use super::{Sample, Usage};

/// CPU nanoseconds a process answers for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Spent {
    /// It used them itself.
    pub own: u64,
    /// Programs it ran used them, and have ended.
    pub ended: u64,
}

/// What each running process of `now` answers for since `before`. A zombie has no row, so its share is its nearest
/// running ancestor's.
pub(super) fn spent(now: &Sample, before: &Sample) -> HashMap<u32, Spent> {
    let last = |pid: u32, u: &Usage| before.usage.get(&pid).filter(|b| b.started == u.started);
    let dead: HashMap<u32, u32> = (now.procs.iter())
        .filter(|p| p.is_zombie())
        .map(|p| (p.pid, p.ppid))
        .collect();
    let parents: HashMap<u32, u32> = (before.procs.iter())
        .chain(&now.procs)
        .map(|p| (p.pid, p.ppid))
        .collect();
    let running = |pid: u32| {
        let u = now.usage.get(&pid).filter(|_| !dead.contains_key(&pid))?;
        // The same process as before, or one that is new: not another on an ended one's pid.
        (last(pid, u).is_some() || !before.usage.contains_key(&pid)).then_some(())
    };
    // The nearest running process above `pid`.
    let above = |pid: u32| {
        let mut at = *parents.get(&pid)?;
        for _ in 0..parents.len() {
            if running(at).is_some() {
                return Some(at);
            }
            at = *parents.get(&at)?;
        }
        None
    };
    // Growth of the process itself and of its children time; what comes off the latter.
    let mut all: HashMap<u32, (u64, u64, u64)> = HashMap::new();
    for (&pid, u) in &now.usage {
        let (own, children) = match last(pid, u) {
            Some(b) => (
                u.cpu_ns.saturating_sub(b.cpu_ns),
                u.children_ns.saturating_sub(b.children_ns),
            ),
            None if u.started > before.mark => (u.cpu_ns, u.children_ns),
            None => (0, 0),
        };
        if !dead.contains_key(&pid) {
            let at = all.entry(pid).or_default();
            at.0 += own;
            at.1 += children;
        } else if let Some(up) = above(pid) {
            all.entry(up).or_default().1 += own + children;
        }
    }
    for (&pid, b) in &before.usage {
        let still = now.usage.get(&pid).is_some_and(|u| u.started == b.started);
        if still || now.elsewhere.contains(&pid) {
            continue;
        }
        if let Some(up) = above(pid) {
            all.entry(up).or_default().2 += b.cpu_ns + b.children_ns;
        }
    }
    for pid in &before.refused {
        let still = now.procs.iter().any(|p| p.pid == *pid);
        if let Some(up) = above(*pid).filter(|_| !still) {
            all.entry(up).or_default().1 = 0;
        }
    }
    (all.into_iter())
        .map(|(pid, (own, children, counted))| {
            let ended = children.saturating_sub(counted);
            (pid, Spent { own, ended })
        })
        .collect()
}

#[cfg(test)]
#[path = "spent_tests.rs"]
mod tests;
