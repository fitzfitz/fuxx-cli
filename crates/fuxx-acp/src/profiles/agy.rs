//! Antigravity over ACP, through its own `agy acp` (1.5.20 recorded in Task 0). Owns: agy's ACP specifics — its
//! program, and a subagent's tool calls, whose ids are `<child>:<call>` (agy sends no subagent updates).

use super::{AccountWays, AcpProfile, LaneRef, SignIn, input_of};
use crate::event::{PlanEntry, PlanState, ToolCall};
use crate::ids::SessionId;
use serde_json::Value;

pub struct Agy;

/// The agy profile.
pub static PROFILE: Agy = Agy;

impl AcpProfile for Agy {
    /// A `run_command` that exits non-zero still comes `completed`, its code in `rawOutput.exit_code` (1.5.26 research).
    fn call_failed(&self, raw_output: &Value) -> bool {
        raw_output["exit_code"].as_i64().is_some_and(|c| c != 0)
    }

    fn todo_list(&self, call: &ToolCall) -> Option<Vec<PlanEntry>> {
        steps(&input_of(call)?)
    }

    fn command(&self) -> Vec<String> {
        vec![self.program().to_string(), "acp".to_string()]
    }

    fn program(&self) -> &'static str {
        "agy"
    }

    fn tool_lane(&self, call: &str, _meta: Option<&Value>) -> Option<LaneRef> {
        let (child, _) = call.split_once(':').filter(|(child, _)| is_uuid(child))?;
        Some(LaneRef::Session(SessionId(child.to_string())))
    }

    /// `agy acp --login` (what it offers at `initialize`); no status command. System only: its login is one Keychain
    /// item for every folder (note 97).
    fn account_ways(&self) -> AccountWays {
        AccountWays {
            sign_ins: &[SignIn {
                label: "Log in with Google",
                command: &["agy", "acp", "--login"],
            }],
            status: None,
            sign_out: None,
            note: None,
        }
    }

    fn login_hint(&self) -> Option<&'static str> {
        Some("Antigravity isn't logged in: run `agy acp --login` in a terminal")
    }
}

/// A conversation id's shape (8-4-4-4-12 hex digits): only such a prefix names a subagent.
fn is_uuid(text: &str) -> bool {
    let groups: Vec<&str> = text.split('-').collect();
    groups.len() == 5
        && groups
            .iter()
            .zip([8, 4, 4, 4, 12])
            .all(|(g, n)| g.len() == n && g.chars().all(|c| c.is_ascii_hexdigit()))
}

/// agy's task list: its `update_steps` tool's `steps[{title, status}]`, `done` / `in_progress` / `pending` (1.5.30, M11bj
/// Task 1; the same on its stream and over ACP).
pub fn steps(input: &Value) -> Option<Vec<PlanEntry>> {
    input["steps"]
        .as_array()?
        .iter()
        .map(|step| {
            Some(PlanEntry {
                text: step["title"].as_str()?.to_string(),
                state: match step["status"].as_str() {
                    Some("done") => PlanState::Done,
                    Some("in_progress") => PlanState::Active,
                    _ => PlanState::Pending,
                },
            })
        })
        .collect()
}
