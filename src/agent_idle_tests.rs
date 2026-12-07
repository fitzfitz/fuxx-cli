use super::*;

/// Review focus 3: a model picked and a message typed mid-turn — when the turn ends the change
/// is applied first, then the held message goes to the agent as it now is.
#[test]
fn held_change_goes_before_a_queued_message() {
    assert_eq!(send_order(1, 1), vec!["apply", "flush"]);
    assert_eq!(send_order(2, 3), vec!["apply", "flush"]);
    // Nothing held: the message just goes.
    assert_eq!(send_order(0, 1), vec!["flush"]);
    // Nothing typed: what was picked stays held for your next message.
    assert!(send_order(1, 0).is_empty());
    assert!(send_order(0, 0).is_empty());
}
