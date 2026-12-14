//! Claude's Task tools as the one task list (M11bj Task 2): `TaskCreate` / `TaskUpdate` / `TaskList` results read
//! the way `claude-agent-acp` 0.114.0's `tools.js` reads them, and the recorded runs (Claude Code 2.1.346 with
//! `CLAUDE_CODE_ENABLE_TODO_TOOLS=1`).

use super::Tasks;
use crate::providers::claude::CLAUDE;
use crate::providers::{Event, Provider, TodoItem, TodoState};
use proptest::prelude::*;
use serde_json::{Value, json};

const TASKS: &str = include_str!("../fixtures/claude-tasks.jsonl");
const TASKS_SUBAGENT: &str = include_str!("../fixtures/claude-tasks-subagent.jsonl");

fn item(text: &str, state: TodoState) -> TodoItem {
    TodoItem {
        text: text.into(),
        state,
    }
}

/// `TaskCreate` `subject` as task `id`, through its structured result.
fn create(t: &mut Tasks, call: &str, id: &str, subject: &str) -> Option<Vec<TodoItem>> {
    assert!(t.call(call, "TaskCreate", &json!({"subject": subject})));
    let out = json!({"task": {"id": id, "subject": subject}});
    t.result(call, Some(&out), "", true)
}

fn update(
    t: &mut Tasks,
    call: &str,
    input: Value,
    out: Option<Value>,
    text: &str,
) -> Option<Vec<TodoItem>> {
    assert!(t.call(call, "TaskUpdate", &input));
    t.result(call, out.as_ref(), text, true)
}

#[test]
fn create_then_update_ticks_the_task() {
    let mut t = Tasks::default();
    assert_eq!(
        create(&mut t, "c1", "1", "write a.txt"),
        Some(vec![item("write a.txt", TodoState::Pending)])
    );
    let ok = json!({"success": true, "taskId": "1", "updatedFields": ["status"]});
    let list = update(
        &mut t,
        "u1",
        json!({"taskId": "1", "status": "completed"}),
        Some(ok),
        "",
    );
    assert_eq!(list, Some(vec![item("write a.txt", TodoState::Done)]));
}

#[test]
fn a_create_read_from_its_text() {
    let mut t = Tasks::default();
    assert!(t.call("c1", "TaskCreate", &json!({"subject": "write a.txt"})));
    let list = t.result(
        "c1",
        None,
        "Task #7 created successfully: write a.txt",
        true,
    );
    assert_eq!(list, Some(vec![item("write a.txt", TodoState::Pending)]));
}

#[test]
fn an_update_for_an_unknown_task_adds_nothing() {
    let mut t = Tasks::default();
    let input = json!({"taskId": "9", "status": "in_progress"});
    assert_eq!(
        update(&mut t, "u1", input, None, "Updated task #9 status"),
        None
    );
}

#[test]
fn a_refused_update_changes_nothing() {
    let mut t = Tasks::default();
    create(&mut t, "c1", "1", "write a.txt");
    let done = || json!({"taskId": "1", "status": "completed"});
    let refused = json!({"success": false, "taskId": "1", "updatedFields": []});
    assert_eq!(update(&mut t, "u1", done(), Some(refused), ""), None);
    assert_eq!(
        update(&mut t, "u2", done(), None, "Task #1 not found"),
        None
    );
    // A result the agent marks as an error changes nothing either.
    assert!(t.call("u3", "TaskUpdate", &done()));
    assert_eq!(
        t.result("u3", None, "<tool_use_error>boom</tool_use_error>", false),
        None
    );
    assert_eq!(t.list(), vec![item("write a.txt", TodoState::Pending)]);
}

#[test]
fn status_deleted_removes_the_task() {
    let mut t = Tasks::default();
    create(&mut t, "c1", "1", "write a.txt");
    create(&mut t, "c2", "2", "write b.txt");
    let input = json!({"taskId": "1", "status": "deleted"});
    let list = update(&mut t, "u1", input, None, "Updated task #1 deleted");
    assert_eq!(list, Some(vec![item("write b.txt", TodoState::Pending)]));
}

#[test]
fn task_list_replaces_the_list_whole() {
    let mut t = Tasks::default();
    assert!(t.call("l1", "TaskList", &json!({})));
    let out = json!({"tasks": [
        {"id": "1", "subject": "write a.txt", "status": "completed", "blockedBy": []},
        {"id": "2", "subject": "write b.txt", "status": "in_progress", "blockedBy": []},
        {"id": "3", "subject": "write c.txt", "status": "pending", "blockedBy": []}]});
    let list = t.result("l1", Some(&out), "", true);
    assert_eq!(
        list,
        Some(vec![
            item("write a.txt", TodoState::Done),
            item("write b.txt", TodoState::Active),
            item("write c.txt", TodoState::Pending),
        ])
    );
    // Its text form, after a fresh start: the same list.
    let mut t = Tasks::default();
    assert!(t.call("l1", "TaskList", &json!({})));
    let text = "#1 [completed] write a.txt\n#2 [in_progress] write b.txt\n#3 [pending] write c.txt";
    assert_eq!(t.result("l1", None, text, true), list);
}

#[test]
fn in_progress_shows_its_active_form() {
    let mut t = Tasks::default();
    let input = json!({"subject": "Write a.txt", "activeForm": "Writing a.txt"});
    assert!(t.call("c1", "TaskCreate", &input));
    let out = json!({"task": {"id": "1", "subject": "Write a.txt"}});
    t.result("c1", Some(&out), "", true);
    let input = json!({"taskId": "1", "status": "in_progress"});
    let list = update(&mut t, "u1", input, None, "Updated task #1 status");
    assert_eq!(list, Some(vec![item("Writing a.txt", TodoState::Active)]));
}

#[test]
fn other_tools_are_not_held() {
    let mut t = Tasks::default();
    assert!(!t.call("w1", "Write", &json!({"file_path": "a.txt"})));
    assert_eq!(t.result("w1", None, "File created", true), None);
}

proptest! {
    #[test]
    fn an_unknown_status_reads_pending(status in "[a-z_]{1,12}") {
        prop_assume!(!["pending", "in_progress", "completed", "deleted"].contains(&status.as_str()));
        let mut t = Tasks::default();
        create(&mut t, "c1", "1", "write a.txt");
        let input = json!({"taskId": "1", "status": status});
        update(&mut t, "u1", input, None, "Updated task #1 status");
        prop_assert_eq!(t.list(), vec![item("write a.txt", TodoState::Pending)]);
    }
}

/// The lists a recorded run gives, and how many Task tool rows it keeps.
fn todos_of(text: &str) -> (Vec<Vec<TodoItem>>, usize) {
    let mut t = CLAUDE.translator();
    let events: Vec<Event> = text.lines().flat_map(|l| t.decode(l)).collect();
    let lists = events
        .iter()
        .filter_map(|e| match e {
            Event::Todo(l) => Some(l.clone()),
            _ => None,
        })
        .collect();
    let rows = events
        .iter()
        .filter(|e| {
            matches!(e, Event::ToolStarted { name, .. }
                if ["TaskCreate", "TaskUpdate", "TaskList"].contains(&name.as_str()))
        })
        .count();
    (lists, rows)
}

#[test]
fn claude_tasks_fixture_feeds_one_list() {
    let (lists, rows) = todos_of(TASKS);
    let done = |t| item(t, TodoState::Done);
    let all_done = vec![
        done("write a.txt"),
        done("write b.txt"),
        done("write c.txt"),
    ];
    assert_eq!(lists.last(), Some(&all_done));
    // Each step was seen: b in progress once a was done.
    let midway = vec![
        done("write a.txt"),
        item("write b.txt", TodoState::Active),
        item("write c.txt", TodoState::Pending),
    ];
    assert!(lists.contains(&midway), "{lists:?}");
    // 3 creates, 6 updates and the list: every Task call keeps its row.
    assert_eq!(rows, 10);
}

#[test]
fn a_subagents_task_update_feeds_the_tabs_list() {
    let (lists, _) = todos_of(TASKS_SUBAGENT);
    let done = |t| item(t, TodoState::Done);
    let b_by_the_lane = vec![done("write a.txt"), item("write b.txt", TodoState::Active)];
    assert!(lists.contains(&b_by_the_lane), "{lists:?}");
    assert_eq!(
        lists.last(),
        Some(&vec![done("write a.txt"), done("write b.txt")])
    );
}

/// Hand-written: Claude 2.1.346 has no TodoWrite, so no recording can show a subagent's own one.
#[test]
fn a_subagents_todowrite_is_its_own() {
    let line = json!({"type":"assistant","parent_tool_use_id":"toolu_lane","message":{"id":"m",
        "content":[{"type":"tool_use","id":"toolu_t","name":"TodoWrite","input":{"todos":[
            {"content":"scratch","status":"pending","activeForm":"Scratching"}]}}]}})
    .to_string();
    let ev = CLAUDE.translator().decode(&line);
    assert!(!ev.iter().any(|e| matches!(e, Event::Todo(_))), "{ev:?}");
}

/// Headless Claude (how fuxx starts it) has no task-list tools without this (Task 1's finding).
#[test]
fn claude_is_started_with_its_task_tools() {
    for suggestions in [false, true] {
        let env = CLAUDE.process_env(suggestions);
        let on = ("CLAUDE_CODE_ENABLE_TODO_TOOLS".to_string(), "1".to_string());
        assert!(env.contains(&on), "{env:?}");
    }
}

/// Review fix (M11bj): a resumed session's list, as its transcript (`toolUseResult`, Claude's own record) left it,
/// carries over to the live translator, so a later TaskUpdate ticks a task the history showed and a TaskCreate adds
/// to it rather than replacing it. Hand-written transcript lines in Claude Code 2.1.346's record shape.
#[test]
fn a_resumed_session_keeps_its_task_list() {
    let line = |v: Value| v.to_string();
    let transcript = [
        line(json!({"type":"assistant","message":{"content":[
            {"type":"tool_use","id":"t1","name":"TaskCreate","input":{"subject":"write a.txt"}},
            {"type":"tool_use","id":"t2","name":"TaskCreate","input":{"subject":"write b.txt"}}]}})),
        line(json!({"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1",
            "content":"Task #1 created successfully: write a.txt"}]},
            "toolUseResult":{"task":{"id":"1","subject":"write a.txt"}}})),
        line(json!({"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t2",
            "content":"Task #2 created successfully: write b.txt"}]},
            "toolUseResult":{"task":{"id":"2","subject":"write b.txt"}}})),
    ]
    .join("\n");
    let carried = super::super::history::resume_state_of(&transcript);
    let mut t = CLAUDE.translator();
    t.carry_on(carried);
    let live = [
        line(json!({"type":"assistant","message":{"id":"m","content":[
            {"type":"tool_use","id":"u1","name":"TaskUpdate","input":{"taskId":"2","status":"completed"}}]}})),
        line(
            json!({"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"u1",
            "content":"Updated task #2 status"}]},
            "tool_use_result":{"success":true,"taskId":"2","updatedFields":["status"]}}),
        ),
    ];
    let lists: Vec<Vec<TodoItem>> = live
        .iter()
        .flat_map(|l| t.decode(l))
        .filter_map(|e| match e {
            Event::Todo(l) => Some(l),
            _ => None,
        })
        .collect();
    assert_eq!(
        lists,
        vec![vec![
            item("write a.txt", TodoState::Pending),
            item("write b.txt", TodoState::Done)
        ]]
    );
    // A restart hands it on again.
    let mut next = CLAUDE.translator();
    next.carry_on(t.carried().expect("the live list"));
    assert!(next.carried().is_some());
}
