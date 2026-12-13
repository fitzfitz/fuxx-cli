//! Claude's tool calls as activities (the agent activity chore): what each call reads, searches
//! or changes from its input, and how it ended from its result (`Exit code N`,
//! `<tool_use_error>`). Claude-only: the generic readers are `agent_activity*`.

use serde_json::Value;

use crate::agent_activity::{
    Activity, Check, Finish, How, Outcome, ToolKind, Touch, derived_words, finished,
};
use crate::agent_activity_command::{looks_like_path, read_command};

/// A call between its start and its result: the activity as planned, whether a check's output
/// goes into a pipe, and a Grep's input (its files are read from its result).
pub(super) struct Call {
    start: Activity,
    exit_hidden: bool,
    grep: Option<Value>,
}

/// A call's activity at its start, and what its finish needs.
pub(super) fn call_started(name: &str, input: &Value) -> (Activity, Call) {
    let start = activity_at_start(name, input);
    let exit_hidden = name == "Bash"
        && input["command"]
            .as_str()
            .is_some_and(|c| !read_command(c).exit_trusted);
    let grep = (name == "Grep").then(|| input.clone());
    (
        start.clone(),
        Call {
            start,
            exit_hidden,
            grep,
        },
    )
}

/// A call's final activity from its result's text (`ok`: not `is_error`); `not_run`: the
/// permission was denied (live), else the result is fuxx's denial (`deny_message`). Claude's
/// leading `Exit code N` line is read as the exit and left out of the output.
pub(super) fn call_finished(call: Call, ok: bool, text: &str, not_run: bool) -> Activity {
    let not_run = not_run || !ok && denied(text);
    let exit = exit_code(text);
    let output = match exit {
        Some(_) => text.split_once('\n').map_or("", |(_, rest)| rest),
        None => text,
    };
    let Call {
        mut start,
        exit_hidden,
        grep,
    } = call;
    if let Some(input) = grep.filter(|_| ok) {
        let found = grep_touches(&input, text);
        if !found.is_empty() {
            start.touches = found;
            let pattern = input["pattern"].as_str().unwrap_or("");
            start.derived = derived_words(ToolKind::Search, &start.touches, None, pattern);
        }
    }
    finished(
        start,
        Finish {
            ok,
            exit,
            output,
            error: error_line(text).filter(|_| !ok),
            not_run,
            exit_hidden,
        },
    )
}

/// How fuxx's denial starts, so a call's result says it was denied (in the history too, where
/// fuxx's own `Action::Deny` isn't replayed).
const DENIED: &str = "The user denied this in fuxx";

/// What fuxx tells Claude when you deny a call: `DENIED`, then your reason.
pub(super) fn deny_message(reason: Option<&str>) -> String {
    match reason.map(str::trim).filter(|r| !r.is_empty()) {
        Some(reason) => format!("{DENIED}: {reason}"),
        None => format!("{DENIED}."),
    }
}

/// Whether a call's result is fuxx's denial.
fn denied(text: &str) -> bool {
    text.trim_start().starts_with(DENIED)
}

/// The number of lines in an edit's text (none for an empty one).
fn lines_in(text: Option<&str>) -> u32 {
    text.map_or(0, |t| t.lines().count() as u32)
}

/// What a call does, from its input alone.
pub(super) fn activity_at_start(name: &str, input: &Value) -> Activity {
    let text = |k: &str| input[k].as_str().unwrap_or("");
    match name {
        "Read" => {
            let how = How::Read {
                lines: read_range(input),
            };
            called(ToolKind::Read, touch_on(text("file_path"), how), "")
        }
        "Edit" | "MultiEdit" | "Write" | "NotebookEdit" => edit_activity(name, input),
        "Grep" => {
            let touches = Some(text("path"))
                .filter(|p| looks_like_path(p))
                .map(|p| Touch {
                    path: p.to_string(),
                    how: How::Searched { matches: None },
                })
                .into_iter()
                .collect();
            called(ToolKind::Search, touches, text("pattern"))
        }
        "Glob" => Activity {
            kind: ToolKind::Search,
            derived: format!("Listed {}", text("pattern")),
            ..Default::default()
        },
        "WebFetch" => called(ToolKind::Fetch, Vec::new(), text("url")),
        "WebSearch" => Activity {
            kind: ToolKind::Fetch,
            derived: format!("Searched the web for {}", text("query")),
            ..Default::default()
        },
        "Bash" => bash_activity(input),
        // Task / Agent / SendMessage are lane and "passed on" rows; anything else is named.
        _ => called(
            ToolKind::Other,
            Vec::new(),
            input["description"].as_str().unwrap_or(name),
        ),
    }
}

/// An activity of `kind` touching `touches`, its words derived (`object`: what it acted on).
fn called(kind: ToolKind, touches: Vec<Touch>, object: &str) -> Activity {
    Activity {
        derived: derived_words(kind, &touches, None, object),
        kind,
        touches,
        ..Default::default()
    }
}

/// One file touched `how`.
fn touch_on(path: &str, how: How) -> Vec<Touch> {
    vec![Touch {
        path: path.to_string(),
        how,
    }]
}

/// A change of `plus` lines in and `minus` out (none: not known).
fn changed_lines(plus: Option<u32>, minus: Option<u32>) -> How {
    How::Changed {
        plus,
        minus,
        at: None,
    }
}

/// A Read's lines, first to last: from its `offset` and `limit` (no limit: the whole file).
fn read_range(input: &Value) -> Option<(u32, u32)> {
    match (input["offset"].as_u64(), input["limit"].as_u64()) {
        (Some(o), Some(l)) if l > 0 => Some((o as u32, (o + l - 1) as u32)),
        (None, Some(l)) if l > 0 => Some((1, l as u32)),
        _ => None,
    }
}

/// An edit (Edit, MultiEdit, Write, NotebookEdit): its file and the lines in and out.
fn edit_activity(name: &str, input: &Value) -> Activity {
    let path = input["file_path"].as_str().unwrap_or("");
    let lines = |k: &str| lines_in(input[k].as_str());
    let touches = match name {
        "Edit" => touch_on(
            path,
            changed_lines(Some(lines("new_string")), Some(lines("old_string"))),
        ),
        "MultiEdit" => {
            let edits = input["edits"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_default();
            let sum = |k: &str| edits.iter().map(|e| lines_in(e[k].as_str())).sum();
            touch_on(
                path,
                changed_lines(Some(sum("new_string")), Some(sum("old_string"))),
            )
        }
        "Write" => touch_on(path, changed_lines(Some(lines("content")), None)),
        _ => touch_on(
            input["notebook_path"].as_str().unwrap_or(""),
            changed_lines(None, None),
        ),
    };
    called(ToolKind::Edit, touches, "")
}

/// A Bash call: what its command reads, changes or checks (`read_command`), and its description
/// as the agent's own words.
fn bash_activity(input: &Value) -> Activity {
    let r = read_command(input["command"].as_str().unwrap_or(""));
    Activity {
        kind: r.kind,
        said: input["description"]
            .as_str()
            .filter(|d| !d.trim().is_empty())
            .map(String::from),
        derived: r.derived,
        touches: r.touches,
        check: r.check.map(|(what, scope)| Check {
            what,
            scope,
            outcome: Outcome::Unknown,
        }),
        ..Default::default()
    }
}

/// A failing Bash result's code: its first line is `Exit code N`.
pub(super) fn exit_code(text: &str) -> Option<i32> {
    text.lines()
        .next()?
        .trim()
        .strip_prefix("Exit code ")?
        .trim()
        .parse()
        .ok()
}

/// A result's first error line: its first non-empty line, with Claude's `<tool_use_error>`
/// tags and the `Exit code N` line left out.
pub(super) fn error_line(text: &str) -> Option<String> {
    text.lines()
        .map(|l| {
            l.replace("<tool_use_error>", "")
                .replace("</tool_use_error>", "")
        })
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .find(|l| exit_code(l).is_none())
}

/// The files a Grep's result names, by its output mode: `content` (`path:line:text`, counted
/// per file), `count` (`path:N`) or `files_with_matches` (a path per line, the default).
pub(super) fn grep_touches(input: &Value, output: &str) -> Vec<Touch> {
    let mode = input["output_mode"]
        .as_str()
        .unwrap_or("files_with_matches");
    let mut found: Vec<(String, Option<u32>)> = Vec::new();
    let mut bump = |path: &str, by: Option<u32>| match found.iter_mut().find(|(p, _)| p == path) {
        Some((_, n)) => *n = n.zip(by).map(|(a, b)| a + b),
        None => found.push((path.to_string(), by)),
    };
    for line in output.lines().map(str::trim).filter(|l| !l.is_empty()) {
        match mode {
            "content" | "count" => {
                let Some((path, rest)) = line.split_once(':') else {
                    continue;
                };
                if !looks_like_path(path) {
                    continue;
                }
                let n = if mode == "count" {
                    rest.trim().parse().ok()
                } else {
                    Some(1)
                };
                bump(path, n);
            }
            _ if looks_like_path(line) => bump(line, None),
            _ => {}
        }
    }
    if found.is_empty() && mode == "content" {
        let path = input["path"].as_str().unwrap_or("");
        let hits = output.lines().filter(|l| !l.trim().is_empty()).count() as u32;
        if looks_like_path(path) && hits > 0 {
            found.push((path.to_string(), Some(hits)));
        }
    }
    found
        .into_iter()
        .map(|(path, matches)| Touch {
            path,
            how: How::Searched { matches },
        })
        .collect()
}

#[cfg(test)]
#[path = "activity_tests.rs"]
mod tests;
