//! A tool call as fuxx's rows and activity view show it: the kind's name, the detail (a unified diff or the
//! command), what an edit put in its file, the activity. Pure. Owns: nothing; maps `fuxx_acp`'s tool types.

use crate::agent_activity::{Activity, How, ToolKind as ActivityKind, Touch};
use crate::agent_activity_command::read_command;
use crate::providers::{EditText, ToolDetail};
use fuxx_acp::{ToolCall, ToolContent, ToolKind};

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

/// What the activity view shows for a call: its kind, its words, the files it touched.
pub(super) fn activity(call: &ToolCall, ok: bool, output: Option<&str>) -> Activity {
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
    let (said, derived) = command_words(call).unwrap_or_else(|| (None, summary(call)));
    Activity {
        kind,
        said,
        derived,
        touches,
        failed: if ok {
            None
        } else {
            output.and_then(|o| o.lines().next()).map(String::from)
        },
        ..Activity::default()
    }
}

/// A written command's words (your report, 2026-12-11: the status line read a raw shell line): the call's own
/// description when its input has one (Claude's Bash), and fuxx's short readable form of the command (its input's
/// `command`, else its title), as the stream providers give them. None: not a command, or not written yet.
fn command_words(call: &ToolCall) -> Option<(Option<String>, String)> {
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
    Some((field("description"), read_command(&command).derived))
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
