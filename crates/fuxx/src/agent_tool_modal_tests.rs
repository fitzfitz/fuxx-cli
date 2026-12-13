use super::*;
use fuxx_agent::agent_conversation::Item;
use fuxx_agent::providers::ToolDetail;

fn tool(id: &str, name: &str, parent: Option<&str>, detail: Option<ToolDetail>) -> Item {
    Item::Tool {
        id: id.into(),
        name: name.into(),
        summary: String::new(),
        parent: parent.map(String::from),
        running: false,
        ok: Some(true),
        result: String::new(),
        detail,
        output: Some("out".into()),
        dropped_lines: 0,
        activity: None,
    }
}

fn bash(id: &str, parent: Option<&str>) -> Item {
    tool(id, "Bash", parent, Some(ToolDetail::Command("ls".into())))
}

/// A read (nothing to show), two Bash, a Task with two steps, another Bash.
fn items() -> Vec<Item> {
    vec![
        tool("r", "Read", None, None),
        bash("a", None),
        bash("b", None),
        tool("task", "Task", None, None),
        bash("t1", Some("task")),
        bash("t2", Some("task")),
        bash("c", None),
    ]
}

fn open(stack: &[&str]) -> ToolModal {
    ToolModal::new(stack.iter().map(|s| s.to_string()).collect(), 0)
}

#[test]
fn a_read_opens_nothing_and_a_task_opens_its_steps() {
    let items = items();
    assert!(!openable(&items, 0), "a read shows nothing more");
    assert!(openable(&items, 1));
    assert!(openable(&items, 3), "a task with output");
}

#[test]
fn a_subagent_row_opens_its_lane_not_the_modal() {
    // M11ar: a task's steps are its lane's (its row opens the lane), not the modal's.
    let mut task = tool("task", "Agent", None, None);
    if let Item::Tool { output, .. } = &mut task {
        *output = None;
    }
    let items = vec![task, bash("t1", Some("task"))];
    assert!(!openable(&items, 0));
}

#[test]
fn siblings_are_the_level_s_openable_tools() {
    let items = items();
    assert_eq!(siblings(&items, None), ["a", "b", "task", "c"]);
    assert_eq!(siblings(&items, Some("task")), ["t1", "t2"]);
}

#[test]
fn a_lane_steps_window_walks_its_own_steps() {
    // M11ar review: a step opened from a lane's view (its stack is just the step) walks the
    // lane's steps, not Main's tools.
    let items = items();
    assert_eq!(step(&items, &open(&["t1"]), 1).as_deref(), Some("t2"));
    assert_eq!(step(&items, &open(&["t2"]), -1).as_deref(), Some("t1"));
}

#[test]
fn up_and_down_stop_at_the_ends() {
    let items = items();
    assert_eq!(step(&items, &open(&["a"]), -1), None);
    assert_eq!(step(&items, &open(&["a"]), 1).as_deref(), Some("b"));
    assert_eq!(step(&items, &open(&["c"]), 1), None);
    assert_eq!(step(&items, &open(&["c"]), -1).as_deref(), Some("task"));
    // Inside a step: its siblings, not the conversation's.
    assert_eq!(
        step(&items, &open(&["task", "t1"]), 1).as_deref(),
        Some("t2")
    );
    assert_eq!(step(&items, &open(&["task", "t2"]), 1), None);
}

#[test]
fn a_vanished_tool_closes_or_backs_out_of_the_modal() {
    let items = items();
    let mut m = open(&["task", "t2"]);
    assert!(m.prune(&items));
    assert_eq!(m.shown(), Some("t2"));
    let without_step: Vec<Item> = items.iter().filter(|i| !is(i, "t2")).cloned().collect();
    assert!(m.prune(&without_step));
    assert_eq!(m.shown(), Some("task"), "back to the step's parent");
    assert!(!m.prune(&[]), "the conversation emptied: closed");
}

fn is(item: &Item, id: &str) -> bool {
    matches!(item, Item::Tool { id: i, .. } if i == id)
}

#[test]
fn the_modal_is_720_wide_at_most_and_hugs_narrow_panes() {
    assert_eq!(modal_width(1000.0), 720.0);
    assert_eq!(modal_width(600.0), 552.0);
    assert_eq!(modal_width(340.0), 324.0);
}

#[test]
fn the_body_follows_the_bottom_until_you_scroll_up() {
    // Output grew: it keeps following if it was.
    assert!(follows(true, true, false));
    assert!(!follows(false, true, false));
    // Nothing grew: following is being near the bottom (24 px).
    assert!(!follows(true, false, false));
    assert!(follows(false, false, true));
    assert!(near_bottom(-100.0, 110.0));
    assert!(!near_bottom(-50.0, 110.0));
}

#[test]
fn the_header_says_elapsed_lines_changed_or_the_failure() {
    assert_eq!(
        right_of(true, None, "", None, "31s"),
        Right::Elapsed("31s".into())
    );
    assert_eq!(
        right_of(false, Some(true), "updated", Some((12, 3)), ""),
        Right::Diff(12, 3)
    );
    assert_eq!(
        right_of(false, Some(false), "✗ exit 1", Some((1, 1)), ""),
        Right::Failed("exit 1".into()),
        "a failure says so, without the ✗ (the mark carries it)"
    );
    assert_eq!(
        right_of(false, Some(true), "ok", None, ""),
        Right::Plain("ok".into())
    );
}

#[test]
fn a_tool_finishing_while_shown_pops_once() {
    let mut m = open(&["a"]);
    assert!(!m.saw(true), "running");
    assert!(m.saw(false), "it finished while open");
    assert!(!m.saw(false), "only once");
    let mut done = open(&["b"]);
    assert!(!done.saw(false), "opened finished: no pop");
}

/// The review's finding 3: a long tool opens at its top. The body's first measurements
/// (before it is laid out, then its first layout) are not growth; it follows the bottom
/// only from there, while near it.
#[test]
fn a_long_tool_opens_at_its_top_and_follows_only_from_the_bottom() {
    let mut m = open(&["a"]);
    assert!(!m.measured(false, 0.0, 0.0), "not laid out yet: nothing");
    assert!(
        !m.measured(true, 0.0, 800.0),
        "first layout: no jump to the bottom"
    );
    assert!(!m.follow, "at the top of a long body: not following");
    assert!(!m.measured(true, 0.0, 900.0), "it grows: still at the top");
    // Scrolled to the bottom, it follows the growth.
    assert!(!m.measured(true, -900.0, 900.0));
    assert!(
        m.measured(true, -900.0, 950.0),
        "grew while at the bottom: follow"
    );
    // A short body (all in view) follows from the start.
    let mut short = open(&["b"]);
    assert!(!short.measured(true, 0.0, 10.0));
    assert!(short.follow);
    assert!(short.measured(true, 0.0, 60.0));
}
