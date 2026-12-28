//! What runs under an agent, told apart (M11bl): the work a turn left behind, and the helpers the agent runs for itself in
//! a shell (Claude's git monitor), which its provider names. Must not: know any agent's helpers, or read the process list.

use std::collections::HashSet;

use fuxx_term::procs::Proc;

use super::own::{closure, is_shell, new_descendants, own_processes};

/// Asks the agent's provider which helper of its own a shell and all under it are (`Provider::own_helper`).
pub(crate) type HelperOf<'a> = &'a dyn Fn(&[&str]) -> Option<&'static str>;

/// What runs under an agent besides itself and the helpers it started with.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Left {
    /// What a turn left running: it keeps the tab awake. In the table's order.
    pub work: Vec<u32>,
    /// The agent's own helpers that run in a shell, by name, each once.
    pub helpers: Vec<&'static str>,
}

/// `new_descendants`, with every shell that is wholly a helper of the agent's own (`helper_of`) told apart: a shell
/// directly under the agent or one of its own processes, with all under it. A helper is named even when the baseline
/// holds it.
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
    for shell in table
        .iter()
        .filter(|p| own.contains(&p.ppid) && is_shell(&p.args) && !p.is_zombie())
    {
        let group = closure(table, [shell.pid].into());
        let under = table
            .iter()
            .filter(|p| p.pid != shell.pid && group.contains(&p.pid) && !p.is_zombie())
            .map(|p| p.args.as_str());
        let lines: Vec<&str> = std::iter::once(shell.args.as_str()).chain(under).collect();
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
