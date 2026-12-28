//! Claude's background shells (chore 16, note 93): a `run_in_background` Bash call is a
//! `local_bash` task with `is_backgrounded: true` (a foreground Bash is one too, not
//! backgrounded); its tool_result names the file its output goes to; `task_notification` ends
//! it. Its Monitor's command is one too. A foreground command that outlives its timeout goes on in the background:
//! `task_updated` says so (M11bl). `background_tasks_changed` lists what runs now, whole, on every change. Read into
//! the provider-neutral `Event::ShellStarted` / `Event::ShellEnded` / `Event::ShellsLive`.

use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Instant;

use super::shell_words::{end_of, output_named};
use crate::providers::{Event, LiveTask, ShellSignals};
use fuxx_acp::profiles::claude::is_command;

/// The request id of ■ on shell `id` (`stop_task`, as a subagent's stop; recorded in the
/// background-shells fixture: answered `success`, then a `stopped` notification).
pub(super) fn stop_request(id: &str) -> String {
    format!("{STOP_PREFIX}{id}")
}

pub(super) const STOP_PREFIX: &str = "fuxx-stop-shell-";

/// The tools whose command can run on in the background.
const COMMAND_TOOLS: [&str; 2] = ["Bash", "Monitor"];

/// A command that started: its result (naming the file) comes next.
#[derive(Clone)]
struct Held {
    id: String,
    description: String,
    command: String,
    /// When it started, for one that started in the foreground (it is told only once it moves).
    since: Option<Instant>,
}

/// Where a started command is, until its call's result.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    /// In the background from its start: told with its result.
    Background,
    /// In the foreground: no shell.
    Foreground,
    /// Moved to the background, told then: its result tells it again, with its file.
    Moved,
}

/// What the translator keeps of the background shells.
#[derive(Default)]
pub(super) struct Shells {
    /// The command of each Bash and Monitor call by its id, until its result.
    commands: HashMap<String, String>,
    /// Started, by their call's id, until its result.
    held: HashMap<String, (Place, Held)>,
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

    /// A tool call started: a command's is kept, for the shell it can become.
    pub(super) fn call(&mut self, id: &str, name: &str, input: &Value) {
        if COMMAND_TOOLS.contains(&name) {
            let command = input["command"].as_str().unwrap_or_default();
            self.commands.insert(id.to_string(), command.to_string());
        }
    }

    /// A `task_started`: true when it is a command's (kept until its call's result). An `ambient` one is Claude's
    /// "not activity": never a shell.
    pub(super) fn started(&mut self, v: &Value) -> bool {
        if !is_command(v) {
            return false;
        }
        let (Some(id), Some(call)) = (v["task_id"].as_str(), v["tool_use_id"].as_str()) else {
            return false;
        };
        let (place, since) = if v["is_backgrounded"] == true {
            (Place::Background, None)
        } else {
            (Place::Foreground, Some(Instant::now()))
        };
        let held = Held {
            id: id.to_string(),
            description: v["description"].as_str().unwrap_or_default().to_string(),
            command: self.commands.remove(call).unwrap_or_default(),
            since,
        };
        self.held.insert(call.to_string(), (place, held));
        true
    }

    /// A `task_updated`: a foreground command that moved to the background is told.
    pub(super) fn updated(&mut self, v: &Value) -> Option<Event> {
        if v["patch"]["is_backgrounded"] != true {
            return None;
        }
        let call = self.call_of(v["task_id"].as_str()?)?;
        let (place, held) = self.held.get_mut(&call)?;
        if *place != Place::Foreground {
            return None;
        }
        *place = Place::Moved;
        let held = held.clone();
        Some(self.tell(&call, held, None))
    }

    /// A `background_tasks_changed`: the commands that run now (its subagents are lanes).
    pub(super) fn list(&self, v: &Value) -> Event {
        let tasks = v["tasks"].as_array().map_or(&[][..], Vec::as_slice);
        let live = tasks.iter().filter(|t| is_command(t)).filter_map(|t| {
            Some(LiveTask {
                id: t["task_id"].as_str()?.to_string(),
                description: t["description"].as_str().unwrap_or_default().to_string(),
                stop: !self.native,
            })
        });
        Event::ShellsLive(live.collect())
    }

    /// Tool call `call`'s result: a shell it started is told, with the file its result names.
    pub(super) fn result(&mut self, call: &str, text: &str) -> Option<Event> {
        self.commands.remove(call);
        let (place, held) = self.held.remove(call)?;
        (place != Place::Foreground).then(|| self.tell(call, held, output_named(text)))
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
        if let Some(call) = self.call_of(id)
            && let Some((Place::Background, held)) = self.held.remove(&call)
        {
            out.push(self.tell(&call, held, output.clone()));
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

    /// The call that started task `id`, while it is held.
    fn call_of(&self, id: &str) -> Option<String> {
        let (call, _) = self.held.iter().find(|(_, (_, h))| h.id == id)?;
        Some(call.clone())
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
            since: h.since,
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
            Some("task_updated") => self.updated(message).into_iter().collect(),
            Some("background_tasks_changed") => vec![self.list(message)],
            Some("task_notification") => self.ended(message),
            _ => Vec::new(),
        }
    }

    fn result(&mut self, call: &str, text: &str) -> Option<Event> {
        Shells::result(self, call, text)
    }
}

#[cfg(test)]
#[path = "shells_tests.rs"]
mod tests;
