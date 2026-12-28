use super::*;

#[test]
fn one_row_is_open_at_a_time() {
    let mut shells = ShellsOpen::default();
    shells.click("b1");
    assert_eq!(shells.open.as_deref(), Some("b1"));
    shells.end = Some(FileEnd::Text("step 1".into()));
    shells.click("b2");
    assert_eq!(shells.open.as_deref(), Some("b2"));
    assert_eq!(
        shells.end, None,
        "the other one's output isn't shown under it"
    );
    shells.click("b2");
    assert_eq!(shells.open, None, "a second click closes it");
}

/// At most 60% of the window, header and footer in it; a tiny window still shows a few rows.
#[test]
fn the_popover_takes_at_most_60_percent_of_the_window() {
    let max = |window_h| {
        ShellsOpen {
            window_h,
            ..ShellsOpen::default()
        }
        .list_max()
    };
    assert_eq!(max(1000.0) + HEAD_AND_FOOT, 600.0);
    assert_eq!(max(100.0), 3.0 * popover::ROW_H);
}
