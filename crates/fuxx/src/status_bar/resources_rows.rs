//! The Resources view's rows (M11bo), worked out from a read: each workspace with its tabs, largest first by what it is
//! sorted by, the quiet ones apart (`groups`), then fuxx itself; what each tab is busy with, in words.
//! Pure. Must not: draw, name a tab or a workspace, or know what is folded.

use std::collections::HashMap;

use fuxx_term::resources::{Breakdown, Cost, Owner, Program};
use fuxx_workspace::model::{Model, TabId, WorkspaceId};
use fuxx_workspace::status::quiet;

use super::groups::{Group, Groups, Line, Places, Rule, counted_tabs, order};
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

impl Line for TabLine {
    type Sum = Cost;

    fn id(&self) -> TabId {
        self.id
    }

    fn sum(&self) -> Cost {
        self.cost
    }

    fn add(a: Cost, b: Cost) -> Cost {
        Cost {
            footprint: a.footprint + b.footprint,
            cpu: a.cpu + b.cpu,
        }
    }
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
    pub groups: Groups<TabLine>,
    pub fuxx: Own,
}

/// Where the rows stood when last read, each tab's programs too.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Ranks {
    places: Places,
    programs: HashMap<TabId, Vec<String>>,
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
        order(
            prev,
            &mut programs,
            |p| p.name.clone(),
            |p| self.weight(&p.cost),
        );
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

    fn is_quiet(&self, tab: &TabLine, was: bool) -> bool {
        let values = [
            (part(self.b, &tab.cost), QUIET_CPU),
            (tab.cost.footprint as f64, QUIET_MEMORY),
        ];
        !tab.sleepy && quiet(was, &values)
    }
}

/// The rows of `read`, in `ranks`' places where they are close.
pub(crate) fn tree(read: &Read, ranks: &Ranks) -> Tree {
    let rule = Rule {
        weight: &|cost| read.weight(cost),
        quiet_tab: &|tab, was| read.is_quiet(tab, was),
        quiet_space: &|space: &Group<TabLine>| space.tabs.is_empty(),
    };
    Tree {
        groups: Groups::new(read.model, &ranks.places, &rule, |id| read.tab(id, ranks)),
        fuxx: Own {
            cost: read.cost(Owner::Fuxx),
            programs: read.programs(Owner::Fuxx),
        },
    }
}

impl Tree {
    /// Where its rows stand, for the next read.
    pub fn ranks(&self) -> Ranks {
        let names = |t: &TabLine| t.programs.iter().map(|p| p.name.clone()).collect();
        Ranks {
            places: self.groups.places(),
            programs: self.groups.lines().map(|t| (t.id, names(t))).collect(),
        }
    }
}

/// `model`'s workspaces, the busiest first: by CPU in whole % of the Mac, then by memory.
pub(crate) fn busiest(b: &Breakdown<TabId>, model: &Model) -> Vec<WorkspaceId> {
    let cost = |ws: WorkspaceId| {
        let tabs = counted_tabs(model, ws);
        let mine = |o: &Owner<TabId>| tabs.iter().any(|t| *o == Owner::Tab(*t));
        let owners = b.owners.iter().filter(|o| mine(&o.owner));
        let cost = owners.fold(Cost::default(), |all, o| TabLine::add(all, o.cost));
        busy(b, &cost)
    };
    let all = model.workspaces().iter().map(|w| w.id);
    let mut all: Vec<_> = (all.filter(|id| !counted_tabs(model, *id).is_empty()))
        .map(|id| (id, cost(id)))
        .collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1));
    all.into_iter().map(|(id, _)| id).collect()
}

/// `cost`'s CPU as % of the whole Mac.
fn part(b: &Breakdown<TabId>, cost: &Cost) -> f64 {
    f64::from(cost.cpu) / f64::from(b.cores().max(1))
}

/// How busy `cost` is: its CPU, under 1% all the same (idle ones would swap places at every read), and between those the
/// larger in memory.
fn busy(b: &Breakdown<TabId>, cost: &Cost) -> f64 {
    let share = cost.footprint as f64 / (b.total.footprint + 1) as f64;
    part(b, cost).max(1.0) + share * 0.1
}

/// Whether a tab row still goes somewhere (a tab closed since the last read doesn't).
pub(crate) fn reachable(model: &Model, tab: TabId) -> bool {
    model.locate(tab).is_some()
}

#[cfg(test)]
#[path = "resources_rows_tests.rs"]
pub(super) mod tests;
