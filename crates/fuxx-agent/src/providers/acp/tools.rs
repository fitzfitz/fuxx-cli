//! A tool call as fuxx's rows and activity view show it: the kind's name, the detail (a unified diff or the
//! command), what an edit put in its file, the activity. Pure. Owns: nothing; maps `fuxx_acp`'s tool types.

use crate::agent_activity::{
    Activity, Finish, How, ToolKind as ActivityKind, Touch, command_activity, finished,
};
use crate::providers::{EditText, ToolDetail};
use fuxx_acp::{ToolCall, ToolContent, ToolKind};
use fuxx_calls::tools::{Step, is_step, step_words};
use serde_json::Value;

/// How an agent names a call of one of fuxx's own tools (M11bf): the step a title is, its input parsed only when the
/// title could be one.
pub(super) type OwnStep = fn(&str, &dyn Fn() -> Value) -> Option<Step>;

/// The step of fuxx's that `call` is, when `own` reads it as one.
fn own_step(call: &ToolCall, own: Option<OwnStep>) -> Option<Step> {
    let input = || {
        let text = call.raw_input.as_deref();
        text.and_then(|t| serde_json::from_str(t).ok())
            .unwrap_or(Value::Null)
    };
    own.and_then(|own| own(&call.title, &input))
}

/// Whether `call` is of one of fuxx's own tools.
pub(super) fn is_ours(call: &ToolCall, own: Option<OwnStep>) -> bool {
    own_step(call, own).is_some()
}

/// `call`, named as a step of fuxx's ("Ask tab" and the tab) when `own` reads it as one.
pub(super) fn as_step(mut call: ToolCall, own: Option<OwnStep>) -> ToolCall {
    if let Some(step) = own_step(&call, own) {
        call.kind = ToolKind::Other(step.name.to_string());
        call.title = step.line().to_string();
    }
    call
}

/// A tool kind as fuxx's rows name it.
pub(super) fn kind_name(kind: &ToolKind) -> String {
    match kind {
        ToolKind::Read => "read",
        ToolKind::Edit => "edit",
        ToolKind::Delete => "delete",
        ToolKind::Move => "move",
        ToolKind::Search => "search",
        ToolKind::Execute => "execute",
        ToolKind::Think => "think",
        ToolKind::Fetch => "fetch",
        ToolKind::SwitchMode => "switch_mode",
        ToolKind::Other(name) if !name.is_empty() => name,
        ToolKind::Other(_) => "tool",
    }
    .to_string()
}

/// A call's words on its row: its title; a command the agent hasn't written yet (its input still to come, the title a
/// placeholder such as Claude's "Terminal") says so instead.
pub(super) fn summary(call: &ToolCall) -> String {
    if call.kind == ToolKind::Execute && call.input_pending {
        return "Writing the command…".into();
    }
    call.title.clone()
}

/// A call's detail: its first file change as a unified diff, else a command's own words (none while it isn't
/// written yet).
pub(super) fn detail(call: &ToolCall) -> Option<ToolDetail> {
    let diff = call.content.iter().find_map(|c| match c {
        ToolContent::Diff { path, old, new } => Some(ToolDetail::Diff {
            path: path.display().to_string(),
            unified: unified(old.as_deref().unwrap_or(""), new),
        }),
        _ => None,
    });
    diff.or_else(|| {
        (call.kind == ToolKind::Execute && !call.title.is_empty() && !call.input_pending)
            .then(|| ToolDetail::Command(call.title.clone()))
    })
}

fn unified(old: &str, new: &str) -> String {
    similar::TextDiff::from_lines(old, new)
        .unified_diff()
        .context_radius(3)
        .to_string()
}

/// What an edit put in its file: the whole file for a new one, else its added lines (none: it only removed).
pub(super) fn edit_text(old: Option<&str>, new: &str) -> EditText {
    let Some(old) = old else {
        return EditText::WholeFile;
    };
    let diff = similar::TextDiff::from_lines(old, new);
    let added: String = diff
        .iter_all_changes()
        .filter(|c| c.tag() == similar::ChangeTag::Insert)
        .map(|c| c.value())
        .collect();
    if added.is_empty() {
        EditText::Removed
    } else {
        EditText::Inserted(added)
    }
}

/// What the activity view shows for a call: its kind, its words, the files it touched; at its `end` (ok, output), how
/// it ended. A written command reads as every agent's does (M11bj: `command_activity`, as Claude's Bash).
pub(super) fn activity(call: &ToolCall, end: Option<(bool, Option<&str>)>) -> Activity {
    if let Some(Command {
        command,
        said,
        folder,
    }) = command_of(call)
    {
        let (mut start, exit_hidden) = command_activity(&command, said);
        start.ran_in = folder;
        return match end {
            None => start,
            Some((ok, output)) => finished(
                start,
                Finish {
                    ok,
                    exit: None,
                    output: output.unwrap_or_default(),
                    error: None,
                    not_run: false,
                    exit_hidden,
                },
            ),
        };
    }
    let (ok, output) = end.unwrap_or((true, None));
    let (kind, how) = match call.kind {
        ToolKind::Read => (ActivityKind::Read, Some(How::Read { lines: None })),
        ToolKind::Edit => (
            ActivityKind::Edit,
            Some(How::Changed {
                plus: None,
                minus: None,
                at: None,
            }),
        ),
        ToolKind::Delete => (
            ActivityKind::Delete,
            Some(How::Changed {
                plus: None,
                minus: None,
                at: None,
            }),
        ),
        ToolKind::Move => (
            ActivityKind::Move,
            Some(How::Changed {
                plus: None,
                minus: None,
                at: None,
            }),
        ),
        ToolKind::Search => (ActivityKind::Search, Some(How::Searched { matches: None })),
        ToolKind::Execute => (ActivityKind::Execute, None),
        ToolKind::Fetch => (ActivityKind::Fetch, None),
        ToolKind::Think => (ActivityKind::Think, None),
        ToolKind::SwitchMode | ToolKind::Other(_) => (ActivityKind::Other, None),
    };
    let touches = how
        .map(|how| {
            call.locations
                .iter()
                .map(|p| Touch {
                    path: p.display().to_string(),
                    how: how.clone(),
                })
                .collect()
        })
        .unwrap_or_default();
    Activity {
        kind,
        said: None,
        derived: match &call.kind {
            ToolKind::Other(name) if is_step(name) => step_words(name, &call.title),
            _ => summary(call),
        },
        touches,
        failed: if ok {
            None
        } else {
            output.and_then(|o| o.lines().next()).map(String::from)
        },
        ..Activity::default()
    }
}

/// A written command, as its call says it.
struct Command {
    command: String,
    /// The agent's own words for it.
    said: Option<String>,
    /// Where it runs (opencode's `cwd`), when the call says so.
    folder: Option<String>,
}

/// A written command (your report, 2026-12-11: the status line read a raw shell line): its input's `command`, else its
/// title, and the call's own description when its input has one (Claude's Bash). None: not a command, or not written
/// yet.
fn command_of(call: &ToolCall) -> Option<Command> {
    if call.kind != ToolKind::Execute || call.input_pending {
        return None;
    }
    let input: Option<serde_json::Value> = call
        .raw_input
        .as_deref()
        .and_then(|text| serde_json::from_str(text).ok());
    let field = |key: &str| {
        input
            .as_ref()
            .and_then(|v| v[key].as_str())
            .filter(|s| !s.trim().is_empty())
            .map(String::from)
    };
    let command = field("command").unwrap_or_else(|| call.title.clone());
    Some(Command {
        command,
        said: field("description"),
        folder: field("cwd"),
    })
}

/// A command's output as text: one code fence around all of it (Claude's adapter sends ```` ```console ````) taken off.
pub(super) fn plain_output(text: &str) -> String {
    let lines: Vec<&str> = text.trim_end().lines().collect();
    match (lines.first(), lines.last()) {
        (Some(open), Some(close))
            if lines.len() >= 2 && open.starts_with("```") && close.trim() == "```" =>
        {
            lines[1..lines.len() - 1].join("\n")
        }
        _ => text.to_string(),
    }
}
