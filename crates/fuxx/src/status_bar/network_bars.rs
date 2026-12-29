//! The Network view's bars (M11bo), worked out from the ledger's last reads: a gauge's, split by whose they are, and a
//! row's own, all rows on one scale. Pure. Must not: draw, or hold a colour.

use fuxx_term::network::{READS, Read, Traffic};
use fuxx_term::resources::Owner;
use fuxx_workspace::model::TabId;

use super::groups::Group;
use super::network_rows::{NetTab, NetTree, picked};
use super::network_state::NetworkState;
use super::popover::{Sort, Whose};

/// A row's bars: its last minute.
const ROW_READS: usize = 12;

/// A gauge's bars, `READS` of them in bytes a second, the oldest first: each workspace's part, fuxx's, and what no row has
/// (none).
pub(crate) fn gauge_bars(
    net: &NetworkState,
    tree: &NetTree,
    sort: Sort,
) -> Vec<(Option<Whose>, Vec<f64>)> {
    let mut all: Vec<_> = (tree.groups.all())
        .map(|g| (Some(Whose::Space(g.id)), owners(g)))
        .chain([(Some(Whose::Fuxx), vec![Owner::Fuxx])])
        .map(|(whose, of)| (whose, rates(net, READS, sort, |r| moved(r, &of))))
        .collect();
    let mut left = rates(net, READS, sort, Read::total);
    for (_, part) in &all {
        for (left, part) in left.iter_mut().zip(part) {
            *left = (*left - part).max(0.0);
        }
    }
    all.push((None, left));
    all
}

/// What `of` moved in each of the last `ROW_READS` reads, in bytes a second by what is sorted by; none when nothing did.
pub(crate) fn row_bars(net: &NetworkState, of: &[Owner<TabId>]) -> Option<Vec<f64>> {
    let bars = rates(net, ROW_READS, net.sort, |r| moved(r, of));
    bars.iter().any(|b| *b > 0.0).then_some(bars)
}

/// The rows' one scale: the fastest any workspace, or fuxx, was in their time. Folding changes nothing in it.
pub(crate) fn row_scale(net: &NetworkState, tree: &NetTree) -> f64 {
    let groups = tree.groups.all().map(owners);
    (groups.chain([vec![Owner::Fuxx]]))
        .filter_map(|of| row_bars(net, &of))
        .flatten()
        .fold(0.0, f64::max)
}

/// Whose `group`'s traffic is.
pub(crate) fn owners(group: &Group<NetTab>) -> Vec<Owner<TabId>> {
    let tabs = group.tabs.iter().chain(&group.quiet);
    tabs.map(|t| Owner::Tab(t.id)).collect()
}

/// `of` each of the last `count` reads as bytes a second, zeros where there was none.
fn rates(
    net: &NetworkState,
    count: usize,
    sort: Sort,
    of: impl Fn(&Read<TabId>) -> Traffic,
) -> Vec<f64> {
    let reads = net.ledger.reads();
    let none = count.saturating_sub(reads.len());
    let kept = reads.iter().skip(reads.len().saturating_sub(count));
    std::iter::repeat_n(0.0, none)
        .chain(kept.map(|r| r.per_sec(picked(sort, of(r)))))
        .collect()
}

fn moved(read: &Read<TabId>, of: &[Owner<TabId>]) -> Traffic {
    let mine = of.iter().filter_map(|o| read.moved.get(o));
    mine.fold(Traffic::default(), |all, one| all.plus(*one))
}

#[cfg(test)]
#[path = "network_bars_tests.rs"]
mod tests;
