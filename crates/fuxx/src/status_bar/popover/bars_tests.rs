use super::*;

#[test]
fn the_tallest_bar_sets_the_scale() {
    let parts = [&[0.0, 30.0, 0.0][..], &[0.0, 70.0, 25.0]];
    let got = heights(&parts, 100.0);
    assert_eq!(got, [vec![0.0, 0.0], vec![30.0, 70.0], vec![0.0, 25.0]]);
}

#[test]
fn nothing_moving_lies_flat() {
    assert_eq!(heights(&[&[0.0, 0.0]], 34.0), [vec![0.0], vec![0.0]]);
    assert!(heights(&[], 34.0).is_empty());
}
