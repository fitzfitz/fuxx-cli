use super::*;
use crate::detector::fixtures::*;

#[test]
fn fast_scanners_match_bytewise_at_every_split() {
    let _ = ClearCounter::default().at_rest();
    for seed in 1..=200u64 {
        let stream = random_stream(seed);
        let mut slow = ClearCounter::default();
        for c in stream.chunks(1) {
            slow.feed_bytewise(c);
        }
        let mut fast = ClearCounter::default();
        for c in random_chunks(seed, &stream) {
            fast.feed(c);
        }
        assert_eq!(
            (fast.count, fast.state),
            (slow.count, slow.state),
            "seed {seed}"
        );
    }
}

#[test]
fn fast_scanners_match_bytewise_split_at_every_offset() {
    let stream = every_sequence();
    let mut slow = ClearCounter::default();
    slow.feed_bytewise(&stream);
    assert!(slow.count >= 3);
    for cut in 0..=stream.len() {
        let (a, b) = stream.split_at(cut);
        let mut fast = ClearCounter::default();
        fast.feed(a);
        fast.feed(b);
        assert_eq!(
            (fast.count, fast.state),
            (slow.count, slow.state),
            "cut {cut}"
        );
    }
}
