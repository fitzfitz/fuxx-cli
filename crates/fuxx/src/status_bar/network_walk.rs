//! The tree the Network view's rows go by. Pure. Must not: know what a row sent.

use fuxx_term::resources::{Breakdown, Owner};
use fuxx_workspace::model::{Model, TabId, WorkspaceId};

use super::popover::Fold;
use super::resources_rows::counted_tabs;
use super::resources_state::Resources;

/// One row of the popover's tree, as the Network view walks it (M11bd): fuxx, each workspace (with
/// all its tabs, for its sum) and, while it's open, each of its tabs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Node {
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

/// The tree's rows as shown: fuxx, then each workspace largest first
/// and, unless you closed it, its tabs; with `state.folds`' opened rows.
pub(super) fn walk(b: &Breakdown<TabId>, model: &Model, state: &Resources) -> Vec<Node> {
    let folds = &state.folds;
    let mut nodes = vec![Node::Fuxx {
        open: folds.is_open(Fold::Fuxx),
    }];
    for (id, tabs) in workspaces(b, model) {
        let open = folds.is_open(Fold::Workspace(id));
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
                open: folds.is_open(Fold::Tab(id)),
            }));
        }
    }
    nodes
}

/// Each workspace with a terminal or agent tab (`true`: an agent tab), most memory first, its tabs too.
fn workspaces(b: &Breakdown<TabId>, model: &Model) -> Vec<(WorkspaceId, Vec<(TabId, bool)>)> {
    let place = |tab: TabId| {
        let at = b.owners.iter().position(|o| o.owner == Owner::Tab(tab));
        at.unwrap_or(usize::MAX)
    };
    let mut all: Vec<_> = (model.workspaces().iter())
        .map(|w| {
            let mut tabs = counted_tabs(model, w.id);
            tabs.sort_by_key(|(t, _)| place(*t));
            (w.id, tabs)
        })
        .filter(|(_, tabs)| !tabs.is_empty())
        .collect();
    let bytes = |tabs: &[(TabId, bool)]| -> u64 {
        let of = |t: &TabId| b.owners.iter().find(|o| o.owner == Owner::Tab(*t));
        let costs = tabs.iter().filter_map(|(t, _)| of(t));
        costs.map(|o| o.cost.footprint).sum()
    };
    all.sort_by_key(|(_, tabs)| std::cmp::Reverse(bytes(tabs)));
    all
}
