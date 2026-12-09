//! agy's tool calls as activities (the agent activity chore): its steps carry only paths and
//! command lines (no edit text, so no +/−), its exit code sits in a header at the start of a
//! command's output, and a subagent's transcript gives each call its `toolSummary`. agy-only:
//! the generic readers are `agent_activity*`.

use serde_json::Value;

use crate::agent_activity::{
    Activity, Check, Finish, How, Outcome, ToolKind, Touch, derived_words, finished,
};
use crate::agent_activity_command::read_command;

/// A call between its start and its result: the activity as planned, and whether a check's
/// output goes into a pipe.
pub(super) struct Call {
    start: Activity,
    exit_hidden: bool,
    command: bool,
}

impl Call {
    /// A `run_command`: a result's exit header is its own.
    pub(super) fn command(&self) -> bool {
        self.command
    }
}

/// A call's activity at its start (`said`: a lane's `toolSummary`), and what its finish needs.
pub(super) fn call_started(name: &str, params: &Value, said: Option<String>) -> (Activity, Call) {
    let start = activity_at_start(name, params, said);
    let line = params["CommandLine"].as_str();
    let exit_hidden = line.is_some_and(|c| !read_command(c).exit_trusted);
    (
        start.clone(),
        Call {
            start,
            exit_hidden,
            command: line.is_some(),
        },
    )
}

/// A call's final activity: `exit` from the command's header, `error` agy's own error text.
pub(super) fn call_finished(
    call: Call,
    ok: bool,
    exit: Option<i32>,
    output: &str,
    error: Option<String>,
) -> Activity {
    finished(
        call.start,
        Finish {
            ok,
            exit,
            output,
            error,
            not_run: false,
            exit_hidden: call.exit_hidden,
        },
    )
}

/// What a call does, from its parameters alone. agy's edits carry only `Path` (no text, so no
/// +/−); its reads no line range.
pub(super) fn activity_at_start(name: &str, params: &Value, said: Option<String>) -> Activity {
    let path = params["Path"].as_str().unwrap_or("").to_string();
    let make = |kind: ToolKind, how: Option<How>, object: &str| {
        let touches: Vec<Touch> = how
            .into_iter()
            .map(|how| Touch {
                path: path.clone(),
                how,
            })
            .collect();
        Activity {
            derived: derived_words(kind, &touches, None, object),
            kind,
            touches,
            ..Default::default()
        }
    };
    let mut activity = match name {
        "read_file" => make(ToolKind::Read, Some(How::Read { lines: None }), ""),
        "edit_file" | "write_file" => make(
            ToolKind::Edit,
            Some(How::Changed {
                plus: None,
                minus: None,
                at: None,
            }),
            "",
        ),
        "run_command" => {
            let r = read_command(params["CommandLine"].as_str().unwrap_or(""));
            Activity {
                kind: r.kind,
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
        _ => make(ToolKind::Other, None, name),
    };
    activity.said = said.filter(|s| !s.trim().is_empty());
    activity
}

#[cfg(test)]
#[path = "activity_tests.rs"]
mod tests;
