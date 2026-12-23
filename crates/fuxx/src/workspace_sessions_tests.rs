//! Which tab or terminal shows a recorded session (the Agents panel redesign, chore 2026-12-21).

use std::collections::HashMap;

use super::{Reach, reach_of};
use crate::layout_model::TabId;

#[test]
fn reach_prefers_this_window_and_agent_tab() {
    let tabs = [(TabId(1), "s1".to_string())];
    let classics = HashMap::from([("s1".to_string(), 7)]);
    assert_eq!(
        reach_of(&tabs, &classics, |_| true, "s1"),
        Some(Reach::Agent(TabId(1)))
    );
}

#[test]
fn reach_falls_back_to_a_live_classic() {
    let tabs = [(TabId(1), "s1".to_string())];
    let classics = HashMap::from([("s2".to_string(), 9)]);
    assert_eq!(
        reach_of(&tabs, &classics, |sid| sid == 9, "s2"),
        Some(Reach::Classic(9))
    );
}

#[test]
fn reach_none_when_classic_terminal_gone() {
    let classics = HashMap::from([("s2".to_string(), 9)]);
    assert_eq!(reach_of(&[], &classics, |_| false, "s2"), None);
}

#[test]
fn reach_none_for_unknown() {
    assert_eq!(reach_of(&[], &HashMap::new(), |_| true, "nope"), None);
}
