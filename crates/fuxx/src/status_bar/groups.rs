//! Tabs under their workspaces, for the views whose rows have two figures (M11bo, Resources and Network): largest first but
//! steady between reads, a workspace's quiet tabs apart, and two or more quiet workspaces apart too. Pure. Must not: know
//! what a figure is, what makes a tab quiet, or what is folded.

use std::collections::HashSet;
use std::fmt::Debug;

use fuxx_terminal_ui::layout::terminal_of;
use fuxx_workspace::model::{Model, TabId, WorkspaceId};
use fuxx_workspace::status::steady;

/// A tab's row, and how what it amounts to adds up.
pub(crate) trait Line: Clone {
    type Sum: Copy + Default + Debug + PartialEq;
    fn id(&self) -> TabId;
    fn sum(&self) -> Self::Sum;
    fn add(a: Self::Sum, b: Self::Sum) -> Self::Sum;
}

/// A workspace and its tabs' rows.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Group<L: Line> {
    pub id: WorkspaceId,
    /// Its tabs', the quiet ones too.
    pub sum: L::Sum,
    pub tabs: Vec<L>,
    /// Those folded into a line.
    pub quiet: Vec<L>,
}

/// Every workspace that has a row.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Groups<L: Line> {
    pub spaces: Vec<Group<L>>,
    /// Two or more quiet workspaces, folded into a line.
    pub quiet: Vec<Group<L>>,
}

/// Where the rows stood when last read, so they stay put (`steady`), and which tabs were quiet.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Places {
    spaces: Vec<WorkspaceId>,
    tabs: Vec<TabId>,
    /// None: nothing was read before.
    quiet: Option<HashSet<TabId>>,
}

impl Places {
    /// Whether `tab` was folded away; nothing read before: it was.
    pub fn was_quiet(&self, tab: TabId) -> bool {
        self.quiet.as_ref().is_none_or(|q| q.contains(&tab))
    }
}

/// How a view weighs its rows.
pub(crate) struct Rule<'a, L: Line> {
    pub weight: &'a dyn Fn(&L::Sum) -> f64,
    /// Whether a tab is quiet, and whether it was.
    pub quiet_tab: &'a dyn Fn(&L, bool) -> bool,
    /// Whether a whole workspace is.
    pub quiet_space: &'a dyn Fn(&Group<L>) -> bool,
}

impl<L: Line> Groups<L> {
    /// `model`'s workspaces with a row for each of their tabs, in `places` where they are close.
    pub fn new(model: &Model, places: &Places, rule: &Rule<L>, line: impl Fn(TabId) -> L) -> Self {
        let weigh = |l: &L| (rule.weight)(&l.sum());
        let mut spaces: Vec<Group<L>> = (model.workspaces().iter())
            .filter_map(|w| {
                let mut tabs: Vec<L> = counted_tabs(model, w.id).into_iter().map(&line).collect();
                if tabs.is_empty() {
                    return None;
                }
                order(&places.tabs, &mut tabs, L::id, weigh);
                let sum = total(tabs.iter().map(L::sum), L::add);
                let (quiet, tabs) = tabs
                    .into_iter()
                    .partition(|l| (rule.quiet_tab)(l, places.was_quiet(l.id())));
                Some(Group {
                    id: w.id,
                    sum,
                    tabs,
                    quiet,
                })
            })
            .collect();
        order(
            &places.spaces,
            &mut spaces,
            |s| s.id,
            |s| (rule.weight)(&s.sum),
        );
        let (mut quiet, loud): (Vec<_>, Vec<_>) =
            spaces.iter().cloned().partition(|s| (rule.quiet_space)(s));
        if quiet.len() < 2 {
            quiet.clear();
        } else {
            spaces = loud;
            // Behind their own line already: opened, they show their tabs.
            for space in &mut quiet {
                space.tabs.append(&mut space.quiet);
                order(&places.tabs, &mut space.tabs, L::id, weigh);
            }
        }
        Self { spaces, quiet }
    }

    /// Where the rows stand, for the next read.
    pub fn places(&self) -> Places {
        let quiet = (self.spaces.iter().flat_map(|s| &s.quiet))
            .chain(self.quiet.iter().flat_map(|s| &s.tabs))
            .map(L::id);
        Places {
            spaces: self.all().map(|s| s.id).collect(),
            tabs: self.lines().map(L::id).collect(),
            quiet: Some(quiet.collect()),
        }
    }

    pub fn all(&self) -> impl Iterator<Item = &Group<L>> {
        self.spaces.iter().chain(&self.quiet)
    }

    /// Every tab's row.
    pub fn lines(&self) -> impl Iterator<Item = &L> {
        self.all().flat_map(|s| s.tabs.iter().chain(&s.quiet))
    }

    /// The quiet workspaces' together.
    pub fn quiet_sum(&self) -> L::Sum {
        total(self.quiet.iter().map(|s| s.sum), L::add)
    }
}

fn total<S: Default>(all: impl Iterator<Item = S>, add: impl Fn(S, S) -> S) -> S {
    all.fold(S::default(), add)
}

/// `items` largest first, but in `prev`'s places while they are close.
pub(super) fn order<T, K: PartialEq>(
    prev: &[K],
    items: &mut [T],
    key: impl Fn(&T) -> K,
    weight: impl Fn(&T) -> f64,
) {
    items.sort_by(|a, b| weight(b).total_cmp(&weight(a)));
    steady(prev, items, key, weight);
}

/// The tabs of `ws` that programs run in, terminals and agents, in the tab bars' order.
pub(super) fn counted_tabs(model: &Model, ws: WorkspaceId) -> Vec<TabId> {
    let counted = |t: &TabId| {
        model.tab(*t).is_some_and(|tab| {
            crate::agent_tab::tab_item::is_agent(tab.data.as_ref()) || terminal_of(tab).is_some()
        })
    };
    model.tabs_of(ws).into_iter().filter(counted).collect()
}
