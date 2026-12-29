//! The ports popover's rows (M11bc), worked out from `lsof`'s listeners and M11bb's sample:
//! one row per port (its topmost holder), its process's label, the tab it's under, and whether
//! Stop is offered; what Stop sends. Pure.

use std::collections::HashSet;

use fuxx_term::procs::{Listener, Proc, descendants, is_known_agent, program_name};
use fuxx_term::resources::{Owner, Roots, Sample, breakdown, program_label};

use fuxx_workspace::model::{Model, TabId, WorkspaceId};

use super::popover::Fold;

/// Whether a row offers Stop.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum StopOffer {
    Yes,
    /// fuxx, its service, a terminal's shell or an agent tab's agent: ending it is another
    /// thing (closing the tab, Sleep).
    Root,
    /// One of agent `.0`'s own processes (its CLI, its MCP servers): it would break the agent.
    Helper(String),
}

/// One listening port.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PortRow {
    pub port: u16,
    pub pid: u32,
    /// The process's start (M11bb's `Usage::started`): Stop checks it's still the same one.
    pub started: u64,
    pub label: String,
    pub owner: Owner<TabId>,
    pub stop: StopOffer,
}

/// What Stop sends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StopSignal {
    /// Ctrl-C to a terminal's foreground group.
    Interrupt { pgid: u32 },
    /// A polite end to the process alone.
    Terminate { pid: u32 },
}

/// The rows for `listeners` (all under fuxx: `sample`'s processes): one per port, its topmost
/// holder (none above it holds that port too), sorted by port, each under the tab it was
/// under in `sample` itself (not a breakdown from another read). A holder with no usage read
/// (gone since) is skipped. `agent_roots`: each agent tab's agent process and its name.
pub(crate) fn port_rows(
    listeners: &[Listener],
    sample: &Sample,
    roots: &Roots<TabId>,
    agent_roots: &[(u32, String)],
) -> Vec<PortRow> {
    let b = breakdown(sample, None, roots);
    let find = |pid: u32| sample.procs.iter().find(|p| p.pid == pid);
    let mut rows: Vec<PortRow> = Vec::new();
    for l in listeners {
        let holds = |pid: u32| listeners.iter().any(|o| o.port == l.port && o.pid == pid);
        // Topmost: no process above it holds the port (through a `sh -c` between them too).
        let mut seen = HashSet::from([l.pid]);
        let mut up = find(l.pid).and_then(|p| find(p.ppid));
        let mut topmost = true;
        while let Some(p) = up.filter(|p| seen.insert(p.pid)) {
            if holds(p.pid) {
                topmost = false;
                break;
            }
            up = find(p.ppid);
        }
        if !topmost || rows.iter().any(|r| r.port == l.port) {
            continue;
        }
        let (Some(usage), Some(p)) = (sample.usage.get(&l.pid), find(l.pid)) else {
            continue;
        };
        let owner = (b.owners.iter())
            .find(|o| o.rows.iter().any(|r| r.pid == l.pid))
            .map_or(Owner::Fuxx, |o| o.owner);
        rows.push(PortRow {
            port: l.port,
            pid: l.pid,
            started: usage.started,
            label: program_label(&p.args),
            owner,
            stop: stop_offer(&sample.procs, l.pid, roots, agent_roots),
        });
    }
    rows.sort_by_key(|r| r.port);
    rows
}

/// Whether Stop is offered for `pid`: not on a root (the app, the service, a tab's shell or
/// agent), not on a known agent, not on a process in the same group as an agent above it (its
/// helpers); everything else (a dev server, what a turn started in a group of its own) yes.
pub(crate) fn stop_offer(
    procs: &[Proc],
    pid: u32,
    roots: &Roots<TabId>,
    agent_roots: &[(u32, String)],
) -> StopOffer {
    let is_root = |pid: u32| {
        pid == roots.app || roots.service == Some(pid) || roots.tabs.iter().any(|t| t.0 == pid)
    };
    if is_root(pid) {
        return StopOffer::Root;
    }
    let find = |pid: u32| procs.iter().find(|p| p.pid == pid);
    // An agent: an agent tab's agent (by its tab's name), or a known agent by its program.
    let agent = |p: &Proc| match agent_roots.iter().find(|(root, _)| *root == p.pid) {
        Some((_, name)) => Some(name.clone()),
        None => Some(program_name(&p.args)).filter(|name| is_known_agent(name)),
    };
    let Some(me) = find(pid) else {
        return StopOffer::Yes;
    };
    if let Some(name) = agent(me) {
        return StopOffer::Helper(name);
    }
    let mut seen = HashSet::from([pid]);
    let mut up = find(me.ppid);
    while let Some(p) = up.filter(|p| seen.insert(p.pid)) {
        if let Some(name) = agent(p).filter(|_| p.pgid == me.pgid) {
            return StopOffer::Helper(name);
        }
        if is_root(p.pid) {
            break;
        }
        up = find(p.ppid);
    }
    StopOffer::Yes
}

/// What Stop sends to `pid` on `procs` (read just now), `shell` being its terminal tab's shell
/// (none for an agent tab's or fuxx's): Ctrl-C to the terminal's foreground group when `pid` is
/// in it and no known agent is; else `SIGTERM` to `pid` alone. None: `pid` is gone.
pub(crate) fn stop_signal(procs: &[Proc], pid: u32, shell: Option<u32>) -> Option<StopSignal> {
    let me = procs.iter().find(|p| p.pid == pid)?;
    let foreground = shell
        .and_then(|s| procs.iter().find(|p| p.pid == s))
        .filter(|s| s.tpgid != 0 && s.tpgid != s.pgid && s.tpgid == me.pgid)
        .map(|s| s.tpgid);
    let agent_in =
        |fg: u32| (procs.iter()).any(|p| p.pgid == fg && is_known_agent(&program_name(&p.args)));
    Some(match foreground.filter(|&fg| !agent_in(fg)) {
        Some(pgid) => StopSignal::Interrupt { pgid },
        None => StopSignal::Terminate { pid },
    })
}

/// Force Stop's processes: `pid`, then those below it in `procs` that hold `port` too (a
/// reloader's worker, which would else be left listening on its own), by `listening` (an `lsof`
/// of them read just now).
pub(crate) fn force_targets(
    procs: &[Proc],
    listening: &[Listener],
    pid: u32,
    port: u16,
) -> Vec<u32> {
    let below = descendants(procs, pid);
    let holds = |p: &u32| (listening.iter()).any(|l| l.pid == *p && l.port == port);
    std::iter::once(pid)
        .chain(below.into_iter().filter(holds))
        .collect()
}

/// The ports of one workspace, or fuxx's own.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PortGroup {
    pub workspace: Option<WorkspaceId>,
    /// By number.
    pub rows: Vec<PortRow>,
}

impl PortGroup {
    /// What its title folds.
    pub fn fold(&self) -> Fold {
        self.workspace.map_or(Fold::OwnPorts, Fold::Workspace)
    }
}

/// `rows` under their tabs' workspaces, in the sidebar's order; fuxx's own last, with those whose tab is gone from `model`
/// since the read.
pub(crate) fn port_groups(rows: &[PortRow], model: &Model) -> Vec<PortGroup> {
    let workspace = |row: &PortRow| match row.owner {
        Owner::Tab(tab) => model.locate(tab).map(|(ws, _)| ws),
        Owner::Fuxx => None,
    };
    let places = model.workspaces().iter().map(|w| Some(w.id));
    places
        .chain([None])
        .filter_map(|place| {
            let its = rows.iter().filter(|r| workspace(r) == place);
            let mut its: Vec<PortRow> = its.cloned().collect();
            its.sort_by_key(|r| r.port);
            (!its.is_empty()).then_some(PortGroup {
                workspace: place,
                rows: its,
            })
        })
        .collect()
}

/// The bar's words for `count` ports; none: not read yet.
pub(crate) fn chip_text(count: Option<usize>) -> Option<String> {
    count.map(|n| match n {
        1 => "1 port".into(),
        n => format!("{n} ports"),
    })
}

#[cfg(test)]
#[path = "ports_rows_tests.rs"]
mod tests;
