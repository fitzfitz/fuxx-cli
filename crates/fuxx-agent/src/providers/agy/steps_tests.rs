//! agy's task list on its stream (M11bj Task 3): an `update_steps` step's list, read only once the step is DONE.
//! agy 1.5.30's print mode denies the tool (the recording: `ERROR`, in `auto` and `accept-edits` alike), so today
//! no list shows; an agy that allows it just works.

use crate::providers::agy::AGY;
use crate::providers::{Event, Provider, TodoItem, TodoState};
use serde_json::json;

const TASKS: &str = include_str!("../fixtures/agy-tasks.jsonl");

fn todos(text: &str) -> Vec<Vec<TodoItem>> {
    let mut t = AGY.translator();
    text.lines()
        .flat_map(|l| t.decode(l))
        .filter_map(|e| match e {
            Event::Todo(list) => Some(list),
            _ => None,
        })
        .collect()
}

#[test]
fn a_denied_update_steps_is_no_list() {
    assert!(todos(TASKS).is_empty());
}

/// Hand-written: the DONE step the recording can't show (agy denies the tool in print mode).
#[test]
fn agy_stream_reads_a_list_only_when_its_step_is_done() {
    let step = |state: &str| {
        json!({"event": "step_update", "step_update": {"conversation_id": "c", "step_index": 2,
            "state": state, "step_type": "tool", "tool_name": "update_steps",
            "tool_info": {"name": "update_steps", "parameters": {"steps": [
                {"status": "done", "title": "write a.txt"},
                {"status": "in_progress", "title": "write b.txt"},
                {"status": "pending", "title": "write c.txt"}]}}}})
        .to_string()
    };
    let lists = todos(&format!("{}\n{}", step("ACTIVE"), step("DONE")));
    let item = |text: &str, state| TodoItem {
        text: text.into(),
        state,
    };
    assert_eq!(
        lists,
        vec![vec![
            item("write a.txt", TodoState::Done),
            item("write b.txt", TodoState::Active),
            item("write c.txt", TodoState::Pending),
        ]]
    );
}
