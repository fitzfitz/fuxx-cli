use std::time::{Duration, Instant};

use super::*;

const READ: Duration = Duration::from_secs(5);

fn moved(sent: u64) -> HashMap<Owner<u32>, Traffic> {
    let traffic = Traffic { sent, received: 0 };
    HashMap::from([(Owner::Tab(1), traffic)])
}

/// What each kept read moved, the oldest first.
fn bars(h: &History<u32>) -> Vec<u64> {
    h.reads.iter().map(|r| r.total().sent).collect()
}

#[test]
fn a_bar_is_what_moved_since_the_last_read() {
    let t0 = Instant::now();
    let mut h = History::default();
    h.note(moved(9_999), t0);
    assert!(h.reads.is_empty(), "the first read is a base");
    h.note(moved(10_000), t0 + READ);
    let read = &h.reads[0];
    assert_eq!((read.secs, read.per_sec(read.total().sent)), (5.0, 2_000.0));
}

#[test]
fn the_oldest_makes_room() {
    let t0 = Instant::now();
    let mut h = History::default();
    for i in 0..=25 {
        h.note(moved(i), t0 + READ * i as u32);
    }
    let want: Vec<u64> = (2..=25).collect();
    assert_eq!(bars(&h), want);
    assert_eq!(bars(&h).len(), READS);
}

/// Minutes unseen in one read would show as a spike that never was.
#[test]
fn a_gap_starts_the_bars_over() {
    let t0 = Instant::now();
    let mut h = History::default();
    h.note(moved(1), t0);
    h.note(moved(2), t0 + READ);
    let back = t0 + READ + Duration::from_secs(60);
    h.note(moved(9_000_000), back);
    assert!(h.reads.is_empty());
    h.note(moved(3), back + READ);
    assert_eq!(bars(&h), [3]);
}

/// `nettop` failed once: the read after it comes over 10 s after the last good one, and covers both.
#[test]
fn a_failed_read_keeps_the_bars() {
    let t0 = Instant::now();
    let mut h = History::default();
    h.note(moved(1), t0);
    h.note(moved(2), t0 + READ);
    h.missed(t0 + READ * 2);
    assert_eq!(bars(&h), [2], "no bar of its own");
    let late = Duration::from_millis(200);
    h.note(moved(3), t0 + READ * 3 + late);
    assert_eq!(bars(&h), [2, 3]);
    assert!(
        (h.reads[1].secs - 10.2).abs() < 0.01,
        "since the last good one"
    );
}

#[test]
fn a_closed_owners_bars_turn_to_closed() {
    let t0 = Instant::now();
    let mut h = History::default();
    h.note(moved(1), t0);
    h.note(moved(7), t0 + READ);
    h.close(|o| *o != Owner::Tab(1));
    assert!(h.reads[0].moved.is_empty());
    assert_eq!((h.reads[0].closed.sent, h.reads[0].total().sent), (7, 7));
}

#[test]
fn rates_in_words() {
    for (rate, text) in [
        (0.0, "nothing now"),
        (1023.0, "nothing now"),
        (1024.0, "1 KB/s"),
        (340.0 * 1024.0, "340 KB/s"),
        (1023.7 * 1024.0, "1.0 MB/s"),
        (2.1 * 1024.0 * 1024.0, "2.1 MB/s"),
    ] {
        assert_eq!(rate_text(rate), text, "{rate}");
    }
}
