//! The resources popover's rows (M11bb), worked out from a breakdown: fuxx's own row, then
//! each workspace (open unless you closed it) with its terminal and agent tabs (closed unless
//! you opened one) and, opened, their processes; workspaces and tabs largest first, a tab with
//! nothing counted still listed so every tab can be found. The foot line while a browser tab is
//! open (its pages aren't counted). Pure.

use fuxx_term::resources::{Breakdown, Cost, Owner, OwnerCost, Row};
use fuxx_terminal_ui::layout::terminal_of;
use gpui::SharedString;

use super::resources_state::{EnergyShown, Resources, steady};
use fuxx_workspace::model::{Model, TabId, WorkspaceId};

/// A row you open or close (`toggled`: workspaces start open, the rest closed).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum OpenKey {
    Fuxx,
    Workspace(WorkspaceId),
    Tab(TabId),
}

/// What a row costs, and the processes it sums (for the Energy column).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Line {
    pub cost: Cost,
    pub pids: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum PopRow {
    Fuxx {
        line: Line,
        open: bool,
    },
    Workspace {
        id: WorkspaceId,
        name: SharedString,
        line: Line,
        open: bool,
    },
    Tab {
        id: TabId,
        name: SharedString,
        agent: bool,
        line: Line,
        open: bool,
        /// Sleep is offered (an agent tab M11ba would let sleep now).
        sleep: bool,
    },
    Process(Row),
    /// "Web pages run in macOS's own processes and aren't counted."
    Foot,
}

/// A workspace's terminal and agent tabs (`true`: an agent tab) and their sum.
type WorkspaceTabs = (WorkspaceId, Vec<(TabId, bool)>, Line);

/// The foot line's words (the spec's, verbatim).
pub(crate) const FOOT: &str = "Web pages run in macOS's own processes and aren't counted.";

/// One row of the popover's tree, as both its views walk it (M11bd): fuxx, each workspace (with
/// all its tabs, for its sum) and, while it's open, each of its tabs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Node {
    Fuxx {
        open: bool,
    },
    Workspace {
        id: WorkspaceId,
        tabs: Vec<TabId>,
        open: bool,
    },
    Tab {
        id: TabId,
        agent: bool,
        open: bool,
    },
}

/// The tree's rows as shown: fuxx, then each workspace in its steady order (`state.ws_order`)
/// and, unless you closed it, its tabs; with `state.toggled`'s opened rows.
pub(crate) fn walk(b: &Breakdown<TabId>, model: &Model, state: &Resources) -> Vec<Node> {
    let toggled = &state.toggled;
    let mut nodes = vec![Node::Fuxx {
        open: toggled.contains(&OpenKey::Fuxx),
    }];
    for (id, tabs, _) in workspaces(b, model, &state.ws_order) {
        let open = !toggled.contains(&OpenKey::Workspace(id));
        let ids = tabs.iter().map(|(t, _)| *t).collect();
        nodes.push(Node::Workspace {
            id,
            tabs: ids,
            open,
        });
        if open {
            nodes.extend(tabs.into_iter().map(|(id, agent)| Node::Tab {
                id,
                agent,
                open: toggled.contains(&OpenKey::Tab(id)),
            }));
        }
    }
    nodes
}

/// The popover's rows from `b` over `model`'s workspaces (`walk`), with `state`'s Sleep offers.
pub(crate) fn pop_rows(
    b: &Breakdown<TabId>,
    model: &Model,
    ws_name: impl Fn(WorkspaceId) -> SharedString,
    tab_name: impl Fn(TabId) -> SharedString,
    state: &Resources,
    browsers: bool,
) -> Vec<PopRow> {
    let of = |owner: Owner<TabId>| b.owners.iter().find(|o| o.owner == owner);
    let processes = |owner| of(owner).into_iter().flat_map(|o| o.rows.iter().cloned());
    let mut rows = Vec::new();
    for node in walk(b, model, state) {
        match node {
            Node::Fuxx { open } => {
                let line = line_of(of(Owner::Fuxx).into_iter());
                rows.push(PopRow::Fuxx { line, open });
                if open {
                    rows.extend(processes(Owner::Fuxx).map(PopRow::Process));
                }
            }
            Node::Workspace { id, tabs, open } => rows.push(PopRow::Workspace {
                id,
                name: ws_name(id),
                line: line_of(tabs.iter().filter_map(|t| of(Owner::Tab(*t)))),
                open,
            }),
            Node::Tab { id, agent, open } => {
                rows.push(PopRow::Tab {
                    id,
                    name: tab_name(id),
                    agent,
                    line: line_of(of(Owner::Tab(id)).into_iter()),
                    open,
                    sleep: state.sleepy.contains(&id),
                });
                if open {
                    rows.extend(processes(Owner::Tab(id)).map(PopRow::Process));
                }
            }
        }
    }
    if browsers {
        rows.push(PopRow::Foot);
    }
    rows
}

/// The workspaces' order in the popover: largest first, but one moves above another only
/// once it's 10% bigger than in `prev` (`resources_state::steady`), so close ones don't swap
/// on every read.
pub(crate) fn workspace_order(
    b: &Breakdown<TabId>,
    model: &Model,
    prev: &[WorkspaceId],
) -> Vec<WorkspaceId> {
    workspaces(b, model, prev)
        .into_iter()
        .map(|(id, _, _)| id)
        .collect()
}

/// Each workspace with a terminal or agent tab, in `prev`'s steady order: its tabs in the
/// breakdown's (steady) order, then the ones with nothing counted in tab-bar order.
fn workspaces(b: &Breakdown<TabId>, model: &Model, prev: &[WorkspaceId]) -> Vec<WorkspaceTabs> {
    let of = |owner: Owner<TabId>| b.owners.iter().find(|o| o.owner == owner);
    let place = |tab: TabId| {
        let at = b.owners.iter().position(|o| o.owner == Owner::Tab(tab));
        at.unwrap_or(usize::MAX)
    };
    let mut workspaces: Vec<WorkspaceTabs> = model
        .workspaces()
        .iter()
        .map(|w| {
            let mut tabs: Vec<(TabId, bool)> = model
                .tabs_of(w.id)
                .into_iter()
                .filter_map(|t| {
                    let tab = model.tab(t)?;
                    let agent = crate::agent_tab::tab_item::is_agent(tab.data.as_ref());
                    (agent || terminal_of(tab).is_some()).then_some((t, agent))
                })
                .collect();
            tabs.sort_by_key(|(t, _)| place(*t));
            let line = line_of(tabs.iter().filter_map(|(t, _)| of(Owner::Tab(*t))));
            (w.id, tabs, line)
        })
        .filter(|(_, tabs, _)| !tabs.is_empty())
        .collect();
    workspaces.sort_by_key(|(_, _, line)| std::cmp::Reverse(line.cost.footprint));
    steady(prev, &mut workspaces, |w| w.0, |w| w.2.cost.footprint);
    workspaces
}

/// The sum of `owners`' costs and their processes.
fn line_of<'a>(owners: impl Iterator<Item = &'a OwnerCost<TabId>>) -> Line {
    owners.fold(Line::default(), |mut line, o| {
        line.cost.footprint += o.cost.footprint;
        line.cost.cpu += o.cost.cpu;
        line.pids.extend(o.rows.iter().map(|r| r.pid));
        line
    })
}

/// Whether a tab row still goes somewhere (a tab closed since the last read doesn't).
pub(crate) fn reachable(model: &Model, tab: TabId) -> bool {
    model.locate(tab).is_some()
}

/// The Energy cell for `pids`: `…` before the first read, `—` when it failed, else their
/// Energy Impact summed, one decimal.
pub(crate) fn energy_text(energy: &EnergyShown, pids: &[u32]) -> String {
    match energy {
        EnergyShown::Pending => "\u{2026}".into(),
        EnergyShown::Failed => "\u{2014}".into(),
        EnergyShown::Ready(by_pid) => {
            let sum: f32 = pids.iter().filter_map(|p| by_pid.get(p)).sum();
            format!("{sum:.1}")
        }
    }
}

#[cfg(test)]
#[path = "resources_rows_tests.rs"]
pub(super) mod tests;
