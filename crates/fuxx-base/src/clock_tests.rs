use super::*;

/// Frozen (the screenshot scenes), the clock says one instant and one offset, whatever the time
/// and the machine's timezone; thawed, the wall clock again.
#[test]
fn a_frozen_clock_says_its_instant_and_offset() {
    let wall = now_unix_ms();
    assert!(wall > 1_700_000_000_000, "the wall clock: {wall}");
    freeze(1_794_390_060_000, 3600);
    assert_eq!(now_unix_ms(), 1_794_390_060_000);
    assert_eq!(now_unix(), 1_794_390_060);
    assert_eq!(utc_offset(0), 3600);
    assert_eq!(
        now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis(),
        1_794_390_060_000
    );
    thaw();
    assert!(now_unix_ms() >= wall);
}
