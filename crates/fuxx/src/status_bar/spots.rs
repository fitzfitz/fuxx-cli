//! What the keyboard's cursor can stand on in each popover, in drawn order (M11bo). Pure. Must not: draw, or say what a key
//! does.

use super::groups::{Group, Groups, Line};
use super::popover::{Fold, Folds, Sort, Spot};
use super::ports_rows::PortGroup;

/// The gauges, every workspace of `groups` with what is open in it, and fuxx itself.
pub(super) fn group_spots<L: Line>(groups: &Groups<L>, folds: &Folds) -> Vec<Spot> {
    let mut all = vec![Spot::Sort(Sort::First), Spot::Sort(Sort::Second)];
    let mut put = |fold: Fold| all.push(Spot::Fold(fold));
    let space = |group: &Group<L>, put: &mut dyn FnMut(Fold)| {
        let title = Fold::Workspace(group.id);
        put(title);
        if !folds.is_open(title) {
            return;
        }
        let tabs = |tabs: &[L], put: &mut dyn FnMut(Fold)| {
            tabs.iter().for_each(|t| put(Fold::Tab(t.id())));
        };
        tabs(&group.tabs, put);
        if !group.quiet.is_empty() {
            let line = Fold::QuietTabs(group.id);
            if folds.is_open(line) {
                tabs(&group.quiet, put);
            }
            put(line);
        }
    };
    groups.spaces.iter().for_each(|g| space(g, &mut put));
    if !groups.quiet.is_empty() {
        if folds.is_open(Fold::QuietWorkspaces) {
            groups.quiet.iter().for_each(|g| space(g, &mut put));
        }
        put(Fold::QuietWorkspaces);
    }
    put(Fold::Fuxx);
    all
}

/// Every workspace's title and its ports.
pub(super) fn port_spots(groups: &[PortGroup], folds: &Folds) -> Vec<Spot> {
    let mut all = Vec::new();
    for group in groups {
        let title = group.fold();
        all.push(Spot::Fold(title));
        if folds.is_open(title) {
            all.extend(group.rows.iter().map(|r| Spot::Port(r.port)));
        }
    }
    all
}

#[cfg(test)]
#[path = "spots_tests.rs"]
mod tests;
