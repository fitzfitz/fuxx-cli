use std::f32::consts::{FRAC_PI_2, TAU};

use super::*;

const TOP: f32 = -FRAC_PI_2;

fn to(used: u8) -> f32 {
    let (from, to) = arc_of(used).expect("an arc");
    assert_eq!(from, TOP, "{used}: from the top");
    to - from
}

#[test]
fn the_arc_is_the_used_share_of_a_turn() {
    assert!((to(25) - TAU / 4.0).abs() < 1e-5);
    assert!((to(50) - TAU / 2.0).abs() < 1e-5);
    assert!(to(1) > 0.0);
}

#[test]
fn nothing_used_has_no_arc() {
    assert_eq!(arc_of(0), None);
}

#[test]
fn it_never_goes_round_twice() {
    for used in [100, 101, 255] {
        assert!((to(used) - TAU).abs() < 1e-5, "{used}");
    }
}
