//! What runs under an agent, told apart (M11bl): the work a turn left behind, and the helpers the agent runs for itself in
//! a shell or a process group of their own (Claude's git monitor, Codex's code runner), which its provider names. Must not: know any agent's helpers, or read the process list.

use std::collections::HashSet;

use fuxx_term::procs::Proc;

use super::own::{closure, new_descendants, own_processes};

/// Asks the agent's provider which helper of its own a process and all under it are (`Provider::own_helper`).
pub(crate) type HelperOf<'a> = &'a dyn Fn(&[&str]) -> Option<&'static str>;

/// What runs under an agent besides itself and the helpers it started with.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Left {
    /// What a turn left running: it keeps the tab awake. In the table's order.
    pub work: Vec<u32>,
    /// The agent's own helpers its provider names, each once.
    pub helpers: Vec<&'static str>,
}

/// `new_descendants`, with every tree that is wholly a helper of the agent's own (`helper_of`) told apart: a process
/// directly under the agent or one of its own processes that isn't plainly its own too (it runs in a shell, or in a group
/// of its own), with all under it. A helper is named even when the baseline holds it.
pub(crate) fn left_running(
    table: &[Proc],
    root: u32,
    baseline: &HashSet<u32>,
    helper_of: HelperOf,
) -> Left {
    let mut own = own_processes(table, root);
    own.insert(root);
    let mut left = Left::default();
    let mut helping = HashSet::new();
    for top in table
        .iter()
        .filter(|p| own.contains(&p.ppid) && !own.contains(&p.pid) && !p.is_zombie())
    {
        let group = closure(table, [top.pid].into());
        let under = table
            .iter()
            .filter(|p| p.pid != top.pid && group.contains(&p.pid) && !p.is_zombie())
            .map(|p| p.args.as_str());
        let lines: Vec<&str> = std::iter::once(top.args.as_str()).chain(under).collect();
        if let Some(name) = helper_of(&lines) {
            helping.extend(group);
            if !left.helpers.contains(&name) {
                left.helpers.push(name);
            }
        }
    }
    left.work = new_descendants(table, root, baseline);
    left.work.retain(|pid| !helping.contains(pid));
    left
}
