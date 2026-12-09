use super::*;

#[test]
fn a_stall_is_said_once_and_its_end_once() {
    let mut w = Watch::default();
    assert_eq!(w.look(1_000, 900, 0), None, "a fresh beat");
    assert_eq!(w.look(4_000, 900, 0), Some(Found::Stalled { ms: 3_100 }));
    assert_eq!(w.look(5_000, 900, 0), None, "said once");
    assert_eq!(w.look(9_000, 900, 0), None, "still once");
    assert_eq!(
        w.look(10_000, 9_800, 0),
        Some(Found::Recovered { ms: 8_900 })
    );
    assert_eq!(w.look(11_000, 10_900, 0), None);
}

#[test]
fn a_late_look_judges_nothing() {
    let mut w = Watch::default();
    // The Mac slept: the watcher woke 20 s late, the beat as old.
    assert_eq!(w.look(21_000, 900, 20_000), None);
    // The next look is on time and the beat came back.
    assert_eq!(w.look(22_000, 21_400, 0), None);
}

#[test]
fn no_beat_yet_is_no_stall() {
    let mut w = Watch::default();
    assert_eq!(w.look(60_000, 0, 0), None);
}

#[test]
fn the_newest_samples_stay() {
    let names: Vec<PathBuf> = (1..=7)
        .rev()
        .map(|i| PathBuf::from(format!("/l/stall-{}.txt", 1_000 + i)))
        .collect();
    let gone = to_prune(names);
    assert_eq!(
        gone,
        vec![
            PathBuf::from("/l/stall-1001.txt"),
            PathBuf::from("/l/stall-1002.txt")
        ]
    );
    assert!(to_prune(vec![PathBuf::from("/l/stall-1.txt")]).is_empty());
    assert!(is_sample(Path::new("/l/stall-9.txt")));
    assert!(!is_sample(Path::new("/l/fuxx.log")));
}
