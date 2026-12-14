//! Claude's background shells (chore 16, note 93): a `run_in_background` Bash call is a
//! `local_bash` task with `is_backgrounded: true` (a foreground Bash is one too, not
//! backgrounded); its tool_result names the file its output goes to; `task_notification` ends
//! it. Read into the provider-neutral `Event::ShellStarted` / `Event::ShellEnded`.

use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use crate::providers::{Event, ShellEnd, ShellSignals};

/// The request id of ■ on shell `id` (`stop_task`, as a subagent's stop; recorded in the
/// background-shells fixture: answered `success`, then a `stopped` notification).
pub(super) fn stop_request(id: &str) -> String {
    format!("{STOP_PREFIX}{id}")
}

pub(super) const STOP_PREFIX: &str = "fuxx-stop-shell-";

/// The words before the output file in a background Bash's tool_result (Claude Code 2.1.331:
/// "Command running in background with ID: b1. Output is being written to: <path>. You will be
/// notified when it completes. …").
const OUTPUT_SAYS: &str = "Output is being written to: ";

/// A shell started and not yet told: its result (naming the file) comes next.
struct Held {
    id: String,
    description: String,
    command: String,
}

/// What the translator keeps of the background shells.
#[derive(Default)]
pub(super) struct Shells {
    /// Background Bash calls by id: their command.
    commands: HashMap<String, String>,
    /// Started, by their call's id, until its result.
    held: HashMap<String, Held>,
    /// Told, by task id, until they end.
    live: HashSet<String>,
    /// Read on the native path (M11bj): Claude's adapter has no stop, so ■ isn't offered.
    native: bool,
}

impl Shells {
    /// The reader for Claude's native path (M11bj): no ■ (its adapter has no stop).
    pub(super) fn native() -> Self {
        Shells {
            native: true,
            ..Shells::default()
        }
    }

    /// A tool call started: a Bash with `run_in_background` keeps its command.
    pub(super) fn call(&mut self, id: &str, name: &str, input: &Value) {
        if name == "Bash" && input["run_in_background"] == true {
            let command = input["command"].as_str().unwrap_or_default();
            self.commands.insert(id.to_string(), command.to_string());
        }
    }

    /// A `task_started`: true when it is a background shell (held for its call's result).
    pub(super) fn started(&mut self, v: &Value) -> bool {
        if v["task_type"] != "local_bash" || v["is_backgrounded"] != true {
            return false;
        }
        let (Some(id), Some(call)) = (v["task_id"].as_str(), v["tool_use_id"].as_str()) else {
            return false;
        };
        let held = Held {
            id: id.to_string(),
            description: v["description"].as_str().unwrap_or_default().to_string(),
            command: self.commands.remove(call).unwrap_or_default(),
        };
        self.held.insert(call.to_string(), held);
        true
    }

    /// Tool call `call`'s result: a held shell is told, with the file its result names.
    pub(super) fn result(&mut self, call: &str, text: &str) -> Option<Event> {
        let held = self.held.remove(call)?;
        Some(self.tell(call, held, output_named(text)))
    }

    /// A `task_notification`: a shell's end (told first if its result never came); nothing for
    /// any other task.
    pub(super) fn ended(&mut self, v: &Value) -> Vec<Event> {
        let Some(id) = v["task_id"].as_str() else {
            return Vec::new();
        };
        let output = v["output_file"]
            .as_str()
            .filter(|p| !p.is_empty())
            .map(PathBuf::from);
        let mut out = Vec::new();
        let held = self
            .held
            .iter()
            .find(|(_, h)| h.id == id)
            .map(|(call, _)| call.clone());
        if let Some(call) = held
            && let Some(h) = self.held.remove(&call)
        {
            out.push(self.tell(&call, h, output.clone()));
        }
        if !self.live.remove(id) {
            return out;
        }
        out.push(Event::ShellEnded {
            id: id.to_string(),
            end: end_of(v),
            output,
        });
        out
    }

    fn tell(&mut self, call: &str, h: Held, output: Option<PathBuf>) -> Event {
        self.live.insert(h.id.clone());
        Event::ShellStarted {
            id: h.id,
            call: call.to_string(),
            description: h.description,
            command: h.command,
            output,
            stop: !self.native,
            pid: None,
        }
    }
}

/// The same reading on Claude's native path (M11bj): its adapter forwards these messages as they are.
impl ShellSignals for Shells {
    fn call(&mut self, id: &str, input: &Value) {
        if input["command"].is_string() {
            Shells::call(self, id, "Bash", input);
        }
    }

    fn signal(&mut self, message: &Value) -> Vec<Event> {
        match message["subtype"].as_str() {
            Some("task_started") => {
                self.started(message);
                Vec::new()
            }
            Some("task_notification") => self.ended(message),
            _ => Vec::new(),
        }
    }

    fn result(&mut self, call: &str, text: &str) -> Option<Event> {
        Shells::result(self, call, text)
    }
}

/// The output file a background Bash's result names.
fn output_named(text: &str) -> Option<PathBuf> {
    let rest = &text[text.find(OUTPUT_SAYS)? + OUTPUT_SAYS.len()..];
    let end = rest
        .find(".output")
        .map(|i| i + ".output".len())
        .or_else(|| rest.find(". "))
        .unwrap_or(rest.len());
    let path = rest[..end].trim();
    (!path.is_empty()).then(|| PathBuf::from(path))
}

/// How a notification says it ended: `completed` with a non-zero exit in its summary
/// ("… completed (exit code 1)") failed.
fn end_of(v: &Value) -> ShellEnd {
    match v["status"].as_str() {
        Some("failed") => ShellEnd::Failed,
        Some("killed") | Some("stopped") => ShellEnd::Stopped,
        _ => match exit_code(v["summary"].as_str().unwrap_or_default()) {
            Some(code) if code != 0 => ShellEnd::Failed,
            _ => ShellEnd::Done,
        },
    }
}

fn exit_code(summary: &str) -> Option<i64> {
    let rest = &summary[summary.rfind("(exit code ")? + "(exit code ".len()..];
    rest[..rest.find(')')?].trim().parse().ok()
}

#[cfg(test)]
#[path = "shells_tests.rs"]
mod tests;
