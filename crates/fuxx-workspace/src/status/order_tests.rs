use super::*;

#[test]
fn close_ones_hold_their_order() {
    let prev = [1u32, 2];
    let mut items = vec![(2u32, 105.0), (1, 100.0)];
    steady(&prev, &mut items, |i| i.0, |i| i.1);
    assert_eq!(items, vec![(1, 100.0), (2, 105.0)]);
    let mut items = vec![(3u32, 50.0), (2, 120.0), (1, 100.0)];
    steady(&prev, &mut items, |i| i.0, |i| i.1);
    assert_eq!(items, vec![(2, 120.0), (1, 100.0), (3, 50.0)]);
}

#[test]
fn quiet_is_under_every_limit() {
    let limits = |cpu: f64, mb: f64| [(cpu, 1.0), (mb, 100.0)];
    assert!(quiet(true, &limits(0.5, 80.0)));
    assert!(!quiet(true, &limits(1.0, 80.0)));
    assert!(!quiet(true, &limits(0.5, 100.0)));
}

/// Around the limit a tab would hop in and out at every read.
#[test]
fn quiet_needs_ten_percent_under() {
    let at = |was: bool, mb: f64| quiet(was, &[(0.0, 1.0), (mb, 100.0)]);
    assert!(at(true, 99.0), "quiet stays so to the limit");
    assert!(!at(true, 101.0));
    assert!(!at(false, 99.0), "one that wasn't doesn't turn at once");
    assert!(at(false, 89.0));
}
