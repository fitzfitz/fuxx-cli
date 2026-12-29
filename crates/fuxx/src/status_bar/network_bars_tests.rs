use super::*;
use crate::status_bar::network_rows::tests::{Net, PLAIN};

#[test]
fn a_gauges_bars_are_split_by_workspace_and_the_closed() {
    let mut net = Net::new(&[2, 1]);
    let flows = |k: u64| {
        [
            (Some(0), 1, PLAIN, 1000 * k, 10 * k),
            (Some(1), 2, PLAIN, 500 * k, 0),
            (Some(2), 3, PLAIN, 250 * k, 0),
            (None, 4, PLAIN, 50 * k, 0),
        ]
    };
    net.read(&flows(1));
    net.model.close_tab(net.tabs[1]).expect("closed");
    net.read(&flows(1));
    let tree = net.tree();
    let bars = gauge_bars(&net.state, &tree, Sort::First);
    let last = |at: usize| bars.iter().map(|(_, v)| v[at]).collect::<Vec<_>>();
    let one = Whose::Space(tree.groups.spaces[0].id);
    let two = Whose::Space(tree.groups.spaces[1].id);
    let whose: Vec<_> = bars.iter().map(|(w, _)| *w).collect();
    assert_eq!(whose, [Some(one), Some(two), Some(Whose::Fuxx), None]);
    assert!(bars.iter().all(|(_, v)| v.len() == READS));
    assert_eq!(last(READS - 2), [200.0, 50.0, 10.0, 100.0], "a second");
    assert_eq!(last(READS - 1), [0.0; 4]);
    assert_eq!(last(0), [0.0; 4], "no read that far back");
}

#[test]
fn a_rows_bars_are_its_last_minute_and_none_when_still() {
    let mut net = Net::new(&[1, 1]);
    net.read(&[(Some(0), 1, PLAIN, 5000, 0)]);
    let bars = |net: &Net, i: usize| row_bars(&net.state, &[Owner::Tab(net.tabs[i])]);
    let mut want = vec![0.0; ROW_READS];
    want[ROW_READS - 1] = 1000.0;
    assert_eq!(bars(&net, 0), Some(want));
    assert_eq!(bars(&net, 1), None);
    net.state.sort = Sort::Second;
    assert_eq!(bars(&net, 0), None, "nothing received");
    net.state.sort = Sort::First;
    for _ in 0..ROW_READS {
        net.read(&[]);
    }
    assert_eq!(bars(&net, 0), None, "over a minute ago");
}

/// The rows' one scale: the busiest workspace's fastest read, whatever is folded.
#[test]
fn all_rows_share_a_scale() {
    let mut net = Net::new(&[2]);
    net.read(&[(Some(0), 1, PLAIN, 5000, 0), (Some(1), 2, PLAIN, 2500, 0)]);
    assert_eq!(row_scale(&net.state, &net.tree()), 1500.0);
}
