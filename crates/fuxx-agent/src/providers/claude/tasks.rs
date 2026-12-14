//! Claude's Task tools (M11bj): `TaskCreate` / `TaskUpdate` / `TaskList` keep one task list per session, shared by
//! Main and its subagents (`claude-agent-acp`'s `plans.js` says so). Each call is held until its result, which is
//! read as the adapter's `tools.js` reads it (structured `tool_use_result` first, else the result's text): a create
//! adds the task the result names, an update applies only when its result doesn't refuse it, a list replaces the
//! whole list (which repairs a resumed session). The provider-neutral `Event::Todo` carries the list whole.

use std::collections::HashMap;

use serde_json::Value;

use crate::providers::{TodoItem, TodoState};

/// One task as the list keeps it.
#[derive(Clone, Debug, PartialEq)]
struct Task {
    id: String,
    subject: String,
    status: String,
    active_form: Option<String>,
}

impl Task {
    fn item(&self) -> TodoItem {
        let state = match self.status.as_str() {
            "completed" => TodoState::Done,
            "in_progress" => TodoState::Active,
            _ => TodoState::Pending,
        };
        let text = match (&self.active_form, state) {
            (Some(form), TodoState::Active) => form.clone(),
            _ => self.subject.clone(),
        };
        TodoItem { text, state }
    }
}

/// A Task tool call waiting for its result.
#[derive(Clone)]
enum Held {
    Create(Value),
    Update(Value),
    List,
}

/// The session's task list, and the Task calls waiting for their results.
#[derive(Clone, Default)]
pub(super) struct Tasks {
    tasks: Vec<Task>,
    held: HashMap<String, Held>,
}

impl Tasks {
    /// Tool call `id` started: a Task tool is held for its result (true).
    pub(super) fn call(&mut self, id: &str, name: &str, input: &Value) -> bool {
        let held = match name {
            "TaskCreate" => Held::Create(input.clone()),
            "TaskUpdate" => Held::Update(input.clone()),
            "TaskList" => Held::List,
            _ => return false,
        };
        self.held.insert(id.to_string(), held);
        true
    }

    /// Call `call`'s result (`structured`: its `tool_use_result`; `ok`: not an error): the whole list when it
    /// changed.
    pub(super) fn result(
        &mut self,
        call: &str,
        structured: Option<&Value>,
        text: &str,
        ok: bool,
    ) -> Option<Vec<TodoItem>> {
        let held = self.held.remove(call)?;
        if !ok {
            return None;
        }
        let before = self.list();
        match held {
            Held::Create(input) => self.create(&input, structured, text),
            Held::Update(input) => {
                if took(&input, structured, text) {
                    self.update(&input);
                }
            }
            Held::List => {
                if let Some(tasks) = listed(structured, text) {
                    self.replace(tasks);
                }
            }
        }
        let after = self.list();
        (after != before).then_some(after)
    }

    /// The list as shown.
    pub(super) fn list(&self) -> Vec<TodoItem> {
        self.tasks.iter().map(Task::item).collect()
    }

    fn create(&mut self, input: &Value, structured: Option<&Value>, text: &str) {
        let (id, subject) = match structured.filter(|v| v["task"]["id"].is_string()) {
            Some(v) => (
                str_of(&v["task"]["id"]),
                v["task"]["subject"].as_str().map(String::from),
            ),
            None => match created(text) {
                Some((id, subject)) => (id, Some(subject)),
                None => return,
            },
        };
        let Some(subject) = subject.or_else(|| input["subject"].as_str().map(String::from)) else {
            return;
        };
        self.tasks.retain(|t| t.id != id);
        self.tasks.push(Task {
            id,
            subject,
            status: "pending".into(),
            active_form: input["activeForm"].as_str().map(String::from),
        });
    }

    fn update(&mut self, input: &Value) {
        let Some(id) = input["taskId"].as_str() else {
            return;
        };
        if input["status"] == "deleted" {
            self.tasks.retain(|t| t.id != id);
            return;
        }
        // An update for a task never seen has no title to show: the next TaskList brings it.
        let Some(task) = self.tasks.iter_mut().find(|t| t.id == id) else {
            return;
        };
        if let Some(subject) = input["subject"].as_str() {
            task.subject = subject.to_string();
        }
        if let Some(status) = input["status"].as_str() {
            task.status = status.to_string();
        }
        if let Some(form) = input["activeForm"].as_str() {
            task.active_form = Some(form.to_string());
        }
    }

    /// A `TaskList`'s tasks, keeping what only the calls said (their active forms).
    fn replace(&mut self, tasks: Vec<(String, String, String)>) {
        let old = std::mem::take(&mut self.tasks);
        self.tasks = tasks
            .into_iter()
            .map(|(id, subject, status)| {
                let active_form = old
                    .iter()
                    .find(|t| t.id == id)
                    .and_then(|t| t.active_form.clone());
                Task {
                    id,
                    subject,
                    status,
                    active_form,
                }
            })
            .collect();
    }
}

/// A JSON id as text (Claude's are strings; a number reads the same).
fn str_of(v: &Value) -> String {
    v.as_str().map_or_else(|| v.to_string(), String::from)
}

/// `Task #N created successfully: <subject>`.
fn created(text: &str) -> Option<(String, String)> {
    let rest = text.trim().strip_prefix("Task #")?;
    let (id, subject) = rest.split_once(" created successfully: ")?;
    Some((id.to_string(), subject.to_string()))
}

/// Whether an update's result says it took effect: not when it says `success: false` (or names another task), nor
/// "Task #N not found" / "Failed to delete task"; a result it can't read is taken (as the adapter does).
fn took(input: &Value, structured: Option<&Value>, text: &str) -> bool {
    if let Some(v) = structured.filter(|v| v["success"].is_boolean()) {
        return v["success"] == true && v["taskId"] == input["taskId"];
    }
    let text = text.trim();
    !(text.starts_with("Task #") && text.ends_with(" not found") || text == "Failed to delete task")
}

/// A `TaskList` result's tasks as (id, subject, status): structured, else its `#N [status] subject` lines (or "No
/// tasks found").
fn listed(structured: Option<&Value>, text: &str) -> Option<Vec<(String, String, String)>> {
    if let Some(tasks) = structured.and_then(|v| v["tasks"].as_array()) {
        return tasks
            .iter()
            .map(|t| {
                Some((
                    str_of(&t["id"]),
                    t["subject"].as_str()?.to_string(),
                    t["status"].as_str()?.to_string(),
                ))
            })
            .collect();
    }
    let text = text.trim();
    if text == "No tasks found" {
        return Some(Vec::new());
    }
    text.lines()
        .map(|line| {
            let rest = line.strip_prefix('#')?;
            let (id, rest) = rest.split_once(" [")?;
            let (status, subject) = rest.split_once("] ")?;
            Some((id.to_string(), subject.to_string(), status.to_string()))
        })
        .collect::<Option<Vec<_>>>()
        .filter(|t| !t.is_empty())
}

#[cfg(test)]
#[path = "tasks_tests.rs"]
mod tests;
