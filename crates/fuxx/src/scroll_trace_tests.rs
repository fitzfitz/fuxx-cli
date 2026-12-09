use super::*;

#[test]
fn lines_read_as_time_then_what_happened() {
    assert_eq!(
        frame_line(1520, (118, 12.5), true, 125, 0.0),
        "1520 frame top=118+12.5 follow=true rows=125 gap=0.0"
    );
    assert_eq!(
        wheel_line(1523, -42.0, "Moved"),
        "1523 wheel dy=-42.0 phase=Moved"
    );
    assert_eq!(sync_line(1530, 1, 125), "1530 sync dirty=1 rows=125");
}

#[test]
fn off_without_the_variable() {
    // The test process doesn't set FUXX_SCROLL_TRACE.
    if std::env::var_os("FUXX_SCROLL_TRACE").is_none() {
        assert!(!on());
        assert_eq!(now_ms(), 0);
    }
}
