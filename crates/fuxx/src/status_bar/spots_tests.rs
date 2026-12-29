use fuxx_workspace::model::{TabId, WorkspaceId};

use super::*;

#[derive(Clone, Debug, PartialEq)]
struct Tab(u64);

impl Line for Tab {
    type Sum = u64;

    fn id(&self) -> TabId {
        TabId(self.0)
    }

    fn sum(&self) -> u64 {
        0
    }

    fn add(a: u64, b: u64) -> u64 {
        a + b
    }
}

fn group(id: u64, tabs: &[u64], quiet: &[u64]) -> Group<Tab> {
    let lines = |ids: &[u64]| ids.iter().map(|n| Tab(*n)).collect();
    Group {
        id: WorkspaceId(id),
        sum: 0,
        tabs: lines(tabs),
        quiet: lines(quiet),
    }
}

/// The folds drawn, without the gauges.
fn drawn(folds: &Folds) -> Vec<Fold> {
    let groups = Groups {
        spaces: vec![group(1, &[10, 11], &[12])],
        quiet: vec![group(2, &[20], &[]), group(3, &[30], &[])],
    };
    let spots = group_spots(&groups, folds);
    let gauges = [Spot::Sort(Sort::First), Spot::Sort(Sort::Second)];
    assert_eq!(spots[..2], gauges);
    let fold = |s: &Spot| match s {
        Spot::Fold(fold) => *fold,
        other => panic!("{other:?} among the rows"),
    };
    spots[2..].iter().map(fold).collect()
}

const ONE: Fold = Fold::Workspace(WorkspaceId(1));
const QUIET: Fold = Fold::QuietTabs(WorkspaceId(1));

fn tab(n: u64) -> Fold {
    Fold::Tab(TabId(n))
}

#[test]
fn every_row_drawn_is_a_spot_in_its_place() {
    let mut folds = Folds::default();
    let rows = [
        ONE,
        tab(10),
        tab(11),
        QUIET,
        Fold::QuietWorkspaces,
        Fold::Fuxx,
    ];
    assert_eq!(drawn(&folds), rows);
    folds.toggle(QUIET);
    folds.toggle(Fold::QuietWorkspaces);
    let (two, three) = (
        Fold::Workspace(WorkspaceId(2)),
        Fold::Workspace(WorkspaceId(3)),
    );
    let all = [
        ONE,
        tab(10),
        tab(11),
        tab(12),
        QUIET,
        two,
        tab(20),
        three,
        tab(30),
        Fold::QuietWorkspaces,
        Fold::Fuxx,
    ];
    assert_eq!(
        drawn(&folds),
        all,
        "a quiet line stands under what it opens"
    );
}

#[test]
fn a_folded_title_hides_its_rows() {
    let mut folds = Folds::default();
    folds.toggle(ONE);
    assert_eq!(drawn(&folds), [ONE, Fold::QuietWorkspaces, Fold::Fuxx]);
}
