use std::time::{Duration, Instant};

use super::*;

/// With nothing to run, a slice still lasts its length (it rests instead of spinning) and no more.
#[test]
fn run_loop_slice_returns_after_the_slice() {
    let started = Instant::now();
    run_loop_slice(Duration::from_millis(20));
    let took = started.elapsed();
    assert!(took >= Duration::from_millis(20), "{took:?}");
    assert!(took < Duration::from_millis(500), "{took:?}");
}
