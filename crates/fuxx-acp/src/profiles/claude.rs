//! Claude Code over ACP, through the `claude-agent-acp` adapter (npm `@agentclientprotocol/claude-agent-acp`,
//! 0.114.0 recorded in Task 0). Owns: Claude's ACP specifics — its program, a subagent's tool calls filed by
//! `_meta.claudeCode.parentToolUseId`, its rate limits from `_meta["_claude/rateLimit"]` (the same shape as its
//! stream's `rate_limit_info`, named and graded as `src/providers/claude.rs` does, which this crate can't call).

use super::{AccountWays, AcpProfile, LaneRef, SignIn};
use crate::event::{LimitStatus, RateWindow};
use serde_json::Value;
use std::path::Path;

pub struct Claude;

/// The Claude profile.
pub static PROFILE: Claude = Claude;

/// The switch without which Claude Code run headless (both ways fuxx starts it) has no task list at all: 2.1.346
/// offers neither TodoWrite nor `TaskCreate` / `TaskUpdate` / `TaskList` (M11bj Task 1's recordings).
pub const TODO_TOOLS: (&str, &str) = ("CLAUDE_CODE_ENABLE_TODO_TOOLS", "1");

/// The id of the session's own checklist (the adapter's `CHECKLIST_PLAN_ID`): a subagent's TodoWrite plan is
/// `plan:<call>` and an approved plan-mode plan `plan-mode`, neither the tab's list.
const CHECKLIST: &str = "plan";

/// The raw messages asked for: a background task's start, change and end, and the list of those running.
const RAW_MESSAGES: [&str; 4] = [
    "task_started",
    "task_updated",
    "task_notification",
    "background_tasks_changed",
];

impl AcpProfile for Claude {
    fn command(&self) -> Vec<String> {
        vec![self.program().to_string()]
    }

    fn program(&self) -> &'static str {
        "claude-agent-acp"
    }

    fn process_env(&self) -> Vec<(String, String)> {
        vec![(TODO_TOOLS.0.into(), TODO_TOOLS.1.into())]
    }

    fn checklist_plan(&self, plan_id: &str) -> bool {
        plan_id == CHECKLIST
    }

    /// The adapter forwards Claude Code's own messages about its background tasks (`emitRawSDKMessages`, filtered as
    /// its `shouldEmitRawMessage` reads it; M11bj): the Claude provider's shell reader reads them as on its stream.
    fn session_meta(&self) -> Option<Value> {
        let only = |subtype: &str| serde_json::json!({"type": "system", "subtype": subtype});
        let filter: Vec<Value> = RAW_MESSAGES.iter().map(|s| only(s)).collect();
        Some(serde_json::json!({"claudeCode": {"emitRawSDKMessages": filter}}))
    }

    fn passes_on(&self, method: &str) -> bool {
        method == "_claude/sdkMessage"
    }

    /// The adapter runs a `claude` for each session, and that one your MCP servers (about 480 MB, seen 2026-12-28).
    fn process_per_session(&self) -> bool {
        true
    }

    /// Its list of what runs, sent whole on every change.
    fn commands_run(&self, message: &Value) -> Option<bool> {
        (message["subtype"] == "background_tasks_changed")
            .then(|| message["tasks"].as_array())
            .flatten()
            .map(|tasks| tasks.iter().any(is_command))
    }

    /// `before:<message>`; the other kind is `after:<entry>`, the end of what is stored.
    fn cuts_prompt(&self, cursor: &str) -> bool {
        cursor.starts_with("before:")
    }

    fn login_hint(&self) -> Option<&'static str> {
        Some("Claude isn't logged in: run `claude` in a terminal and type /login")
    }

    /// Appended to Claude Code's own system prompt (the adapter's `_meta.systemPrompt`; on a load it applies from the
    /// next compaction, as the adapter says).
    fn instructions_meta(&self, text: &str) -> Option<Value> {
        Some(serde_json::json!({"systemPrompt": {"append": text}}))
    }

    /// Claude keeps its login per config folder: a Keychain item named from a hash of the folder (note 97).
    fn account_env(&self, folder: &Path) -> Vec<(String, String)> {
        vec![("CLAUDE_CONFIG_DIR".into(), folder.display().to_string())]
    }

    /// Claude Code's own `auth` commands (2.1.335): its status prints JSON, exit 1 when logged out (note 97).
    fn account_ways(&self) -> AccountWays {
        AccountWays {
            sign_ins: &[
                SignIn {
                    label: "Claude subscription",
                    command: &["claude", "auth", "login", "--claudeai"],
                },
                SignIn {
                    label: "Anthropic Console (API billing)",
                    command: &["claude", "auth", "login", "--console"],
                },
            ],
            status: Some(&["claude", "auth", "status"]),
            // Its login is a Keychain item keyed to the folder: deleting the folder would leave it behind.
            sign_out: Some(&["claude", "auth", "logout"]),
            note: Some(
                "An added account starts empty: your settings, MCP servers, skills and CLAUDE.md stay with your own login.",
            ),
        }
    }

    fn tool_lane(&self, _call: &str, meta: Option<&Value>) -> Option<LaneRef> {
        let parent = meta?.get("claudeCode")?.get("parentToolUseId")?.as_str()?;
        Some(LaneRef::Call(parent.to_string()))
    }

    /// The plan's session and week, and each model's own week (`seven_day_fable`, "Fable weekly"); extra usage is money,
    /// not a window.
    fn limit_name(&self, pool: &str, label: &str, meter: &str) -> Option<String> {
        match (pool, meter) {
            ("plan", "five_hour") => Some(SESSION.into()),
            ("plan", "seven_day") => Some(WEEK.into()),
            (own, "seven_day") if own.starts_with("seven_day_") => {
                let model = label.strip_suffix(" weekly")?;
                Some(model_week(model))
            }
            _ => None,
        }
    }

    fn rate_limits(&self, meta: Option<&Value>) -> Vec<RateWindow> {
        let Some(info) = meta.and_then(|m| m.get("_claude/rateLimit")) else {
            return Vec::new();
        };
        let Some(windows) = info.get("unifiedWindows").and_then(Value::as_object) else {
            let kind = info
                .get("rateLimitType")
                .and_then(Value::as_str)
                .unwrap_or_default();
            return window(kind, info).into_iter().collect();
        };
        windows
            .iter()
            .filter_map(|(kind, w)| window(kind, w))
            .collect()
    }
}

/// The two windows every plan has, by the names its usage reading gives them.
const SESSION: &str = "Current session";
const WEEK: &str = "Current week (all models)";

fn model_week(model: &str) -> String {
    format!("Current week ({model})")
}

/// The limit of kind `kind` as Claude's usage reading names it (one it has no name for keeps its kind).
pub fn limit_name(kind: &str) -> String {
    match kind {
        "five_hour" => SESSION.into(),
        "seven_day" => WEEK.into(),
        "seven_day_opus" => model_week("Opus"),
        "seven_day_sonnet" => model_week("Sonnet"),
        other => other.into(),
    }
}

/// Whether background task `v` (a start, or an entry of the list) is a command's, and one of yours: an `ambient` one is
/// Claude's own.
pub fn is_command(v: &Value) -> bool {
    v["task_type"] == "local_bash" && v["ambient"] != true
}

/// One window (`five_hour`, `seven_day`, …): its status, reset and use.
fn window(kind: &str, w: &Value) -> Option<RateWindow> {
    let state = match w.get("status")?.as_str()? {
        "allowed" => LimitStatus::Fine,
        "allowed_warning" => LimitStatus::Close,
        "rejected" => LimitStatus::Reached,
        _ => return None,
    };
    Some(RateWindow {
        limit: limit_name(kind),
        state,
        resets_at: w.get("resetsAt").and_then(Value::as_i64),
        used_pct: w
            .get("utilization")
            .and_then(Value::as_f64)
            .map(|u| (u * 100.0).round().clamp(0.0, 100.0) as u8),
    })
}
