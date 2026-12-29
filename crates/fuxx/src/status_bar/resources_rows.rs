//! The Resources view's rows (M11bo), worked out from a read: each workspace with its tabs, largest first by what it is
//! sorted by, its quiet tabs apart and the quiet workspaces too, then fuxx itself; what each tab is busy with, in words.
//! Pure. Must not: draw, name a tab or a workspace, or know what is folded.

use std::collections::{HashMap, HashSet};

use fuxx_term::resources::{Breakdown, Cost, Owner, Program};
use fuxx_terminal_ui::layout::terminal_of;
use fuxx_workspace::model::{Model, TabId, WorkspaceId};
use fuxx_workspace::status::{quiet, steady};

use super::popover::Sort;

/// A tab under both is quiet: % of the Mac, and bytes.
const QUIET_CPU: f64 = 1.0;
const QUIET_MEMORY: f64 = 100.0 * 1024.0 * 1024.0;
/// The second program is named only when it uses this much of what the first does.
const ALSO: f64 = 0.25;

/// What an agent tab is, besides its numbers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Standing {
    /// A terminal, or an agent at work.
    #[default]
    Plain,
    Finished,
    /// Finished, and Sleep is offered (M11ba's rule).
    Sleepy,
    Asleep,
}

/// A tab's row, and its programs, largest first.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TabLine {
    pub id: TabId,
    pub cost: Cost,
    pub second: String,
    pub sleepy: bool,
    pub programs: Vec<Program>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Space {
    pub id: WorkspaceId,
    /// Its tabs', the quiet ones too.
    pub cost: Cost,
    pub tabs: Vec<TabLine>,
    /// Those folded into a line.
    pub quiet: Vec<TabLine>,
}

/// fuxx itself: the app and its background service.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Own {
    pub cost: Cost,
    pub programs: Vec<Program>,
}

/// All the rows there are.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Tree {
    pub spaces: Vec<Space>,
    /// Two or more quiet workspaces, folded into a line.
    pub quiet: Vec<Space>,
    pub fuxx: Own,
}

/// Where the rows stood when last read, so they stay put (`steady`), and which tabs were quiet.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Ranks {
    spaces: Vec<WorkspaceId>,
    tabs: Vec<TabId>,
    programs: HashMap<TabId, Vec<String>>,
    /// None: nothing was read before.
    quiet: Option<HashSet<TabId>>,
}

/// What the rows are worked out from.
pub(crate) struct Read<'a> {
    pub b: &'a Breakdown<TabId>,
    pub programs: &'a HashMap<Owner<TabId>, Vec<Program>>,
    pub model: &'a Model,
    pub sort: Sort,
    pub standing: &'a dyn Fn(TabId) -> Standing,
}

impl Read<'_> {
    fn weight(&self, cost: &Cost) -> f64 {
        match self.sort {
            Sort::First => busy(self.b, cost),
            Sort::Second => cost.footprint as f64,
        }
    }

    fn cost(&self, owner: Owner<TabId>) -> Cost {
        let of = self.b.owners.iter().find(|o| o.owner == owner);
        of.map_or(Cost::default(), |o| o.cost)
    }

    fn programs(&self, owner: Owner<TabId>) -> Vec<Program> {
        self.programs.get(&owner).cloned().unwrap_or_default()
    }

    fn tab(&self, id: TabId, ranks: &Ranks) -> TabLine {
        let cost = self.cost(Owner::Tab(id));
        let mut programs = self.programs(Owner::Tab(id));
        let prev = ranks.programs.get(&id).map_or(&[][..], Vec::as_slice);
        self.order(prev, &mut programs, |p| p.name.clone(), |p| p.cost);
        let standing = (self.standing)(id);
        TabLine {
            id,
            cost,
            second: self.second(standing, &cost, &programs),
            sleepy: standing == Standing::Sleepy,
            programs,
        }
    }

    /// What a tab says under its name.
    fn second(&self, standing: Standing, cost: &Cost, programs: &[Program]) -> String {
        match standing {
            Standing::Asleep => return "Asleep".into(),
            Standing::Finished | Standing::Sleepy => return "Finished".into(),
            Standing::Plain => {}
        }
        let still = self.sort == Sort::First && part(self.b, cost) < QUIET_CPU;
        let Some(first) = programs.first().filter(|_| !still) else {
            return "Quiet".into();
        };
        let amount = |p: &Program| match self.sort {
            Sort::First => p.cost.cpu as f64,
            Sort::Second => p.cost.footprint as f64,
        };
        let also = programs.get(1);
        match also.filter(|p| amount(p) >= amount(first) * ALSO) {
            Some(second) => format!("Mostly {} and {}", first.name, second.name),
            None => format!("Mostly {}", first.name),
        }
    }

    fn is_quiet(&self, tab: &TabLine, ranks: &Ranks) -> bool {
        let was = ranks.quiet.as_ref().is_none_or(|q| q.contains(&tab.id));
        let values = [
            (part(self.b, &tab.cost), QUIET_CPU),
            (tab.cost.footprint as f64, QUIET_MEMORY),
        ];
        !tab.sleepy && quiet(was, &values)
    }

    /// `items` largest first, but in `prev`'s places while they are close.
    fn order<T, K: PartialEq>(
        &self,
        prev: &[K],
        items: &mut [T],
        key: impl Fn(&T) -> K,
        cost: impl Fn(&T) -> Cost,
    ) {
        let weight = |t: &T| self.weight(&cost(t));
        items.sort_by(|a, b| weight(b).total_cmp(&weight(a)));
        steady(prev, items, key, weight);
    }
}

/// The rows of `read`, in `ranks`' places where they are close.
pub(crate) fn tree(read: &Read, ranks: &Ranks) -> Tree {
    let mut spaces: Vec<Space> = (read.model.workspaces().iter())
        .filter_map(|w| {
            let tabs = counted_tabs(read.model, w.id).into_iter();
            let mut tabs: Vec<TabLine> = tabs.map(|(t, _)| read.tab(t, ranks)).collect();
            if tabs.is_empty() {
                return None;
            }
            read.order(&ranks.tabs, &mut tabs, |t| t.id, |t| t.cost);
            let cost = sum(tabs.iter().map(|t| t.cost));
            let (quiet, tabs) = tabs.into_iter().partition(|t| read.is_quiet(t, ranks));
            Some(Space {
                id: w.id,
                cost,
                tabs,
                quiet,
            })
        })
        .collect();
    read.order(&ranks.spaces, &mut spaces, |s| s.id, |s| s.cost);
    let (mut quiet, loud): (Vec<Space>, Vec<Space>) =
        spaces.iter().cloned().partition(|s| s.tabs.is_empty());
    if quiet.len() < 2 {
        quiet.clear();
    } else {
        spaces = loud;
        // Behind their own line already: opened, they show their tabs.
        for space in &mut quiet {
            space.tabs = std::mem::take(&mut space.quiet);
        }
    }
    Tree {
        spaces,
        quiet,
        fuxx: Own {
            cost: read.cost(Owner::Fuxx),
            programs: read.programs(Owner::Fuxx),
        },
    }
}

impl Tree {
    /// Where its rows stand, for the next read.
    pub fn ranks(&self) -> Ranks {
        let spaces = || self.spaces.iter().chain(&self.quiet);
        let tabs = || spaces().flat_map(|s| s.tabs.iter().chain(&s.quiet));
        let names = |t: &TabLine| t.programs.iter().map(|p| p.name.clone()).collect();
        let quiet = (self.spaces.iter().flat_map(|s| &s.quiet))
            .chain(self.quiet.iter().flat_map(|s| &s.tabs))
            .map(|t| t.id);
        Ranks {
            spaces: spaces().map(|s| s.id).collect(),
            tabs: tabs().map(|t| t.id).collect(),
            programs: tabs().map(|t| (t.id, names(t))).collect(),
            quiet: Some(quiet.collect()),
        }
    }

    /// The quiet workspaces' together.
    pub fn quiet_cost(&self) -> Cost {
        sum(self.quiet.iter().map(|s| s.cost))
    }
}

/// `model`'s workspaces, the busiest first: by CPU in whole % of the Mac, then by memory.
pub(crate) fn busiest(b: &Breakdown<TabId>, model: &Model) -> Vec<WorkspaceId> {
    let cost = |ws: WorkspaceId| {
        let tabs = counted_tabs(model, ws);
        let mine = |o: &Owner<TabId>| tabs.iter().any(|(t, _)| *o == Owner::Tab(*t));
        let owners = b.owners.iter().filter(|o| mine(&o.owner));
        busy(b, &sum(owners.map(|o| o.cost)))
    };
    let all = model.workspaces().iter().map(|w| w.id);
    let mut all: Vec<_> = (all.filter(|id| !counted_tabs(model, *id).is_empty()))
        .map(|id| (id, cost(id)))
        .collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1));
    all.into_iter().map(|(id, _)| id).collect()
}

/// The tabs of `ws` that programs run in, terminals and agents (`true`), in the tab bars' order.
pub(super) fn counted_tabs(model: &Model, ws: WorkspaceId) -> Vec<(TabId, bool)> {
    let counted = |t: TabId| {
        let tab = model.tab(t)?;
        let agent = crate::agent_tab::tab_item::is_agent(tab.data.as_ref());
        (agent || terminal_of(tab).is_some()).then_some((t, agent))
    };
    model.tabs_of(ws).into_iter().filter_map(counted).collect()
}

/// `cost`'s CPU as % of the whole Mac.
fn part(b: &Breakdown<TabId>, cost: &Cost) -> f64 {
    f64::from(cost.cpu) / f64::from(b.cores().max(1))
}

/// How busy `cost` is: its CPU in whole %, and between those with the same its share of fuxx's memory.
fn busy(b: &Breakdown<TabId>, cost: &Cost) -> f64 {
    let share = cost.footprint as f64 / (b.total.footprint + 1) as f64;
    part(b, cost).round() + share
}

fn sum(costs: impl Iterator<Item = Cost>) -> Cost {
    costs.fold(Cost::default(), |a, b| Cost {
        footprint: a.footprint + b.footprint,
        cpu: a.cpu + b.cpu,
    })
}

/// Whether a tab row still goes somewhere (a tab closed since the last read doesn't).
pub(crate) fn reachable(model: &Model, tab: TabId) -> bool {
    model.locate(tab).is_some()
}

#[cfg(test)]
#[path = "resources_rows_tests.rs"]
pub(super) mod tests;
