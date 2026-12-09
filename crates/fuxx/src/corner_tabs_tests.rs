use super::*;

#[test]
fn a_finished_tab_says_how_many_are_done() {
    assert_eq!(
        done_tip(10, "subagent", "subagents"),
        "10 of 10 subagents done"
    );
    assert_eq!(done_tip(3, "shell", "shells"), "3 of 3 shells done");
    assert_eq!(done_tip(1, "task", "tasks"), "1 of 1 task done");
}
