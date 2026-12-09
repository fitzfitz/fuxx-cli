use super::*;

#[test]
fn sel_bar_y_below_above_inside_and_hidden() {
    let y = |first: f32, last: f32| sel_bar_y(first, last, 400.0, 28.0, 6.0);
    // Room below the last row: the gap under it.
    assert_eq!(y(80.0, 100.0), Some(106.0));
    // No room below: above the first row, a gap over it.
    assert_eq!(y(200.0, 390.0), Some(166.0));
    // No room above either: inside, a gap off the bottom.
    assert_eq!(y(10.0, 395.0), Some(366.0));
    // The last row off the bottom or the top: hidden.
    assert_eq!(y(10.0, 420.0), None);
    assert_eq!(y(-60.0, 0.0), None);
    assert_eq!(y(-60.0, -20.0), None);
}

#[test]
fn ask_names_its_agent_or_is_not_offered() {
    assert_eq!(
        ask_words(AskTo::Agent("claude")).as_deref(),
        Some("Ask claude \u{2318}\u{21b5}")
    );
    assert_eq!(
        ask_words(AskTo::Agent("agy")).as_deref(),
        Some("Ask agy \u{2318}\u{21b5}")
    );
    assert_eq!(ask_words(AskTo::CopyOnly), None);
}
