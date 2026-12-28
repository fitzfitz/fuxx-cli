//! Which processes keep an agent tab awake (M11ba): what a turn left running under the agent, not the
//! agent's own helpers.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use fuxx_term::procs::Proc;

use super::left::{HelperOf, left_running};

/// The processes under `root` (by parent, all the way down, or still in its process group —
/// the sleep ends the whole group) still running that weren't there once the agent had started
/// (`baseline`) — a dev server or a watcher a turn left behind. The agent's own helpers aren't:
/// a process directly under it, in its group, that isn't a shell (an MCP server, started with it
/// or on first use), with what's under it down to a shell; a tool's command runs in a shell, even
/// under such a helper (Claude through its ACP adapter: the `claude` CLI under the adapter runs
/// the tools, chore 2026-12-08). Zombies have ended. In the table's order.
pub(crate) fn new_descendants(table: &[Proc], root: u32, baseline: &HashSet<u32>) -> Vec<u32> {
    let mut under: HashSet<u32> = [root].into();
    under.extend(table.iter().filter(|p| p.pgid == root).map(|p| p.pid));
    let under = closure(table, under);
    let own = own_processes(table, root);
    table
        .iter()
        .filter(|p| p.pid != root && under.contains(&p.pid) && !own.contains(&p.pid))
        .filter(|p| !p.is_zombie() && !baseline.contains(&p.pid))
        .map(|p| p.pid)
        .collect()
}

/// `ps` tells an age in whole seconds, and a call can be told just after its command began.
const A_SECOND: Duration = Duration::from_secs(1);

/// What runs under agent `root` once it has settled that counts as its own from then on (the baseline). `ages`: how long
/// each has run; `since_call`: how long ago its first tool call began — what started with it or later is a turn's, not
/// the agent's. Without either, all of it.
pub(crate) fn own_at_start(
    table: &[Proc],
    root: u32,
    ages: Option<&HashMap<u32, Duration>>,
    since_call: Option<Duration>,
) -> HashSet<u32> {
    let before_call = |pid: &u32| match (ages, since_call) {
        (Some(ages), Some(since)) => ages.get(pid).is_some_and(|age| *age > since + A_SECOND),
        _ => true,
    };
    let there = new_descendants(table, root, &HashSet::new());
    there.into_iter().filter(before_call).collect()
}

/// The agent's own processes but itself: those directly under it, in its group, that are no shell, with what's under
/// them down to a shell.
pub(super) fn own_processes(table: &[Proc], root: u32) -> HashSet<u32> {
    let own = table
        .iter()
        .filter(|p| p.ppid == root && p.pgid == root && !is_shell(&p.args))
        .map(|p| p.pid)
        .collect();
    closure_to_shells(table, own)
}

/// `from` and every process under one of them (by parent, all the way down).
pub(super) fn closure(table: &[Proc], mut from: HashSet<u32>) -> HashSet<u32> {
    // Parents can come after their children in the table: go round until nothing is added.
    loop {
        let before = from.len();
        for p in table {
            if from.contains(&p.ppid) {
                from.insert(p.pid);
            }
        }
        if from.len() == before {
            return from;
        }
    }
}

/// `from` and every process under one of them down to a shell: a shell, and all under it, left out.
fn closure_to_shells(table: &[Proc], mut from: HashSet<u32>) -> HashSet<u32> {
    // Parents can come after their children in the table: go round until nothing is added.
    loop {
        let before = from.len();
        for p in table {
            if from.contains(&p.ppid) && !is_shell(&p.args) {
                from.insert(p.pid);
            }
        }
        if from.len() == before {
            return from;
        }
    }
}

/// The agent may be ended: the process list was read and shows no work left running under it.
/// Unread: it stays awake.
pub(crate) fn may_sleep(
    table: Option<&[Proc]>,
    root: u32,
    baseline: &HashSet<u32>,
    helper_of: HelperOf,
) -> bool {
    table.is_some_and(|t| left_running(t, root, baseline, helper_of).work.is_empty())
}

/// The tab may sleep now: its agent (`pid`) runs, it is `still` (not paused, not asleep, quiet),
/// its own helpers were read for this very process (`baseline`), and `table` shows no work left
/// under it. The 10-minute timer and M11bb's Sleep both ask this.
pub(crate) fn sleepable(
    pid: Option<u32>,
    still: bool,
    baseline: Option<&(u32, HashSet<u32>)>,
    table: &[Proc],
    helper_of: HelperOf,
) -> bool {
    let Some(pid) = pid else {
        return false;
    };
    still
        && baseline
            .filter(|(p, _)| *p == pid)
            .is_some_and(|(_, own)| may_sleep(Some(table), pid, own, helper_of))
}

/// The tab falls asleep on `fresh` (the process list read just now; none: it couldn't be): its
/// agent is still the process `asked` about and `sleepable` holds on it. The 10-minute timer and
/// M11bb's Sleep both decide here.
pub(crate) fn sleeps_on(
    asked: u32,
    pid: Option<u32>,
    still: bool,
    baseline: Option<&(u32, HashSet<u32>)>,
    fresh: Option<&[Proc]>,
    helper_of: HelperOf,
) -> bool {
    pid == Some(asked) && fresh.is_some_and(|t| sleepable(pid, still, baseline, t, helper_of))
}

/// A shell (what a tool's command runs in), by its command line's program.
pub(crate) fn is_shell(args: &str) -> bool {
    let program = args.split_whitespace().next().unwrap_or_default();
    let name = program.rsplit('/').next().unwrap_or(program);
    let name = name.trim_start_matches('-');
    matches!(
        name,
        "sh" | "bash" | "zsh" | "fish" | "dash" | "ksh" | "csh" | "tcsh"
    )
}
