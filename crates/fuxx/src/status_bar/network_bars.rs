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

/// Bars in bytes a second, the oldest first, and as they were before the last read.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Bars {
    pub now: Vec<f64>,
    pub before: Vec<f64>,
}

impl Bars {
    fn new(
        net: &NetworkState,
        count: usize,
        sort: Sort,
        of: impl Fn(&Read<TabId>) -> Traffic,
    ) -> Self {
        Self {
            now: rates(net, count, 0, sort, &of),
            before: rates(net, count, 1, sort, &of),
        }
    }

    fn less(&mut self, part: &Bars) {
        let mine = self.now.iter_mut().chain(&mut self.before);
        for (left, part) in mine.zip(part.now.iter().chain(&part.before)) {
            *left = (*left - part).max(0.0);
        }
    }

    pub fn moved(&self) -> bool {
        self.now.iter().any(|b| *b > 0.0)
    }
}

/// A gauge's bars, `READS` of them in bytes a second, the oldest first: each workspace's part, fuxx's, and what no row has
/// (none).
pub(crate) fn gauge_bars(
    net: &NetworkState,
    tree: &NetTree,
    sort: Sort,
) -> Vec<(Option<Whose>, Bars)> {
    let mut all: Vec<_> = (tree.groups.all())
        .map(|g| (Some(Whose::Space(g.id)), owners(g)))
        .chain([(Some(Whose::Fuxx), vec![Owner::Fuxx])])
        .map(|(whose, of)| (whose, Bars::new(net, READS, sort, |r| moved(r, &of))))
        .collect();
    let mut left = Bars::new(net, READS, sort, Read::total);
    for (_, part) in &all {
        left.less(part);
    }
    all.push((None, left));
    all
}

/// What `of` moved in each of the last `ROW_READS` reads, in bytes a second by what is sorted by; none when nothing did.
pub(crate) fn row_bars(net: &NetworkState, of: &[Owner<TabId>]) -> Option<Bars> {
    let bars = Bars::new(net, ROW_READS, net.sort, |r| moved(r, of));
    bars.moved().then_some(bars)
}

/// The rows' one scale: the fastest any workspace, or fuxx, was in their time. Folding changes nothing in it.
pub(crate) fn row_scale(net: &NetworkState, tree: &NetTree) -> f64 {
    let groups = tree.groups.all().map(owners);
    (groups.chain([vec![Owner::Fuxx]]))
        .filter_map(|of| row_bars(net, &of))
        .flat_map(|bars| bars.now)
        .fold(0.0, f64::max)
}

/// Whose `group`'s traffic is.
pub(crate) fn owners(group: &Group<NetTab>) -> Vec<Owner<TabId>> {
    let tabs = group.tabs.iter().chain(&group.quiet);
    tabs.map(|t| Owner::Tab(t.id)).collect()
}

/// `of` each of the last `count` reads as bytes a second, but for the `back` newest; zeros where there was none.
fn rates(
    net: &NetworkState,
    count: usize,
    back: usize,
    sort: Sort,
    of: &impl Fn(&Read<TabId>) -> Traffic,
) -> Vec<f64> {
    let reads = net.ledger.reads();
    let upto = reads.len().saturating_sub(back);
    let rate = |r: &Read<TabId>| r.per_sec(picked(sort, of(r)));
    let kept = reads.iter().take(upto).skip(upto.saturating_sub(count));
    // A full history has just let its oldest go: the bar in its place stands as it is.
    let gone = (reads.len() == READS).then(|| rate(&reads[0]));
    let none = count.saturating_sub(upto);
    std::iter::repeat_n(gone.unwrap_or(0.0), none)
        .chain(kept.map(rate))
        .collect()
}

/// Whether `of` moved anything in a row's bars' time.
pub(crate) fn stirred(net: &NetworkState, of: &Owner<TabId>) -> bool {
    let reads = net.ledger.reads();
    let lately = reads.iter().rev().take(ROW_READS);
    lately
        .filter_map(|r| r.moved.get(of))
        .any(|t| t.sent + t.received > 0)
}

fn moved(read: &Read<TabId>, of: &[Owner<TabId>]) -> Traffic {
    let mine = of.iter().filter_map(|o| read.moved.get(o));
    mine.fold(Traffic::default(), |all, one| all.plus(*one))
}

#[cfg(test)]
#[path = "network_bars_tests.rs"]
mod tests;
