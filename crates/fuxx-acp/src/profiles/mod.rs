//! Agent profiles: what one agent needs beyond plain ACP — how to start it, and its extras: what it says only in its
//! own `_meta`. Owns: the `AcpProfile` trait (each extra a hook with a do-nothing default, so the session never names
//! an agent) and one profile per agent. Raw JSON is read here and in `wire/` only. Must not: hold session state.

pub mod agy;
mod calls;
pub mod claude;
pub mod gemini;
pub mod generic;
pub mod opencode;

pub(crate) use calls::input_of;
pub use calls::{BackgroundShell, SubagentCall};

use crate::event::{PlanEntry, RateWindow, ToolCall};
use crate::ids::SessionId;
use serde_json::Value;
use std::path::Path;

/// A way to log in an agent has, run in a terminal (M11aw, note 97).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SignIn {
    /// What fuxx's menus call it ("Claude subscription").
    pub label: &'static str,
    /// The command, program first.
    pub command: &'static [&'static str],
}

/// How an agent's logins are handled from fuxx (M11aw): its own commands, run by fuxx pointed at an account's folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccountWays {
    /// Its ways to log in, the first the usual one.
    pub sign_ins: &'static [SignIn],
    /// The command that prints its login status; None: it has none.
    pub status: Option<&'static [&'static str]>,
    /// The command that logs it out, run in an account's folder before the folder is deleted; None: deleting the
    /// folder is enough (its login is only there).
    pub sign_out: Option<&'static [&'static str]>,
    /// What an added account doesn't share with your own login, in a line the Agents page shows; None: nothing to say.
    pub note: Option<&'static str>,
}

impl AccountWays {
    /// No way known (an added agent).
    pub const NONE: AccountWays = AccountWays {
        sign_ins: &[],
        status: None,
        sign_out: None,
        note: None,
    };
}

/// Which subagent lane a tool call runs in, as an agent's extra says.
#[derive(Clone, Debug, PartialEq)]
pub enum LaneRef {
    /// The main agent's tool call that gave the subagent its task (the id of the message to the child).
    Call(String),
    /// The child session itself.
    Session(SessionId),
}

/// One ACP agent's own details.
pub trait AcpProfile: Sync {
    /// The command line that starts it in ACP mode, program first. (A preset's extra words are the stream CLI's
    /// flags; they don't apply here.)
    fn command(&self) -> Vec<String>;
    /// The program, as looked up on `PATH`.
    fn program(&self) -> &'static str;
    /// The lane tool call `call` (with its `_meta`) runs in. Default: none (the main agent's).
    fn tool_lane(&self, _call: &str, _meta: Option<&Value>) -> Option<LaneRef> {
        None
    }
    /// What to say when the agent needs a login (ACP's "auth required"): how to log in. Default: none (its words).
    fn login_hint(&self) -> Option<&'static str> {
        None
    }
    /// The environment that points the agent at an account's `folder` instead of its own login (fuxx's accounts, note
    /// 97): the agent then keeps that account's login there. Default: none — the agent has only its own login (agy:
    /// one Keychain item for every folder).
    fn account_env(&self, _folder: &Path) -> Vec<(String, String)> {
        Vec::new()
    }
    /// The agent's own folder for a session started with `env` (an account's, else yours under `home`), where its
    /// sessions are kept (fuxx's M11az). Default: none — not recorded.
    fn session_home(&self, _env: &[(String, String)], _home: &Path) -> Option<std::path::PathBuf> {
        None
    }
    /// Its own commands to log in, read its status and log out (M11aw). Default: none known.
    fn account_ways(&self) -> AccountWays {
        AccountWays::NONE
    }
    /// The account's usage windows a `usage_update`'s `_meta` carries. Default: none.
    fn rate_limits(&self, _meta: Option<&Value>) -> Vec<RateWindow> {
        Vec::new()
    }
    /// The limit that meter `meter` of quota pool `pool` (`label` its name on screen) is, named as the agent's usage reading
    /// names it (`quota/status_update`). Default: none (not shown).
    fn limit_name(&self, _pool: &str, _label: &str, _meter: &str) -> Option<String> {
        None
    }
    /// The environment the agent's own process always needs (M11bj: Claude's Task tools). Default: none.
    fn process_env(&self) -> Vec<(String, String)> {
        Vec::new()
    }
    /// The task list tool call `call` carries (M11bj: opencode's `todowrite`, agy's `update_steps`), read once the
    /// call completes. Default: none.
    fn todo_list(&self, _call: &ToolCall) -> Option<Vec<PlanEntry>> {
        None
    }
    /// The `_meta` the agent's session always opens with, beside fuxx's instructions (M11bj: Claude's raw messages).
    /// Default: none.
    fn session_meta(&self) -> Option<Value> {
        None
    }
    /// Whether the agent's own notification `method` is passed on whole as `AcpEvent::AgentSignal` (M11bj). Default:
    /// none is.
    fn passes_on(&self, _method: &str) -> bool {
        false
    }
    /// Whether each of the agent's sessions has processes of its own, which stay until it is closed; its
    /// `commands_run` then says what closing would end. Default: no — one process serves them all.
    fn process_per_session(&self) -> bool {
        false
    }
    /// Whether a command runs in the session's background, when `message` (one passed on by `passes_on`) says so.
    /// Default: none does.
    fn commands_run(&self, _message: &Value) -> Option<bool> {
        None
    }
    /// Whether a call the agent reports `completed` failed, as its `rawOutput` says (M11bj: agy's exit code). Default:
    /// no.
    fn call_failed(&self, _raw_output: &Value) -> bool {
        false
    }
    /// The background shell a completed call started, as its result `output` says (M11bj). Default: none.
    fn background_shell(&self, _call: &ToolCall, _output: &str) -> Option<BackgroundShell> {
        None
    }
    /// The subagent tool call `call` starts, when the agent starts one as a call of its own (M11bj). Default: none.
    fn subagent_call(&self, _call: &ToolCall) -> Option<SubagentCall> {
        None
    }
    /// Whether `cursor`, announced while your message's turn runs, is the one before that message (a fork at it drops the
    /// message) rather than the one after the turn. Default: no.
    fn cuts_prompt(&self, _cursor: &str) -> bool {
        false
    }
    /// Whether the plan `plan_id` (a `plan_update` / `plan_removed`) is the session's task list rather than another
    /// plan of the agent's (M11bj). Default: every plan is.
    fn checklist_plan(&self, _plan_id: &str) -> bool {
        true
    }
    /// The `_meta` that gives the agent fuxx's extra instructions `text` when a session opens or loads. Default: none
    /// (the agent takes none).
    fn instructions_meta(&self, _text: &str) -> Option<Value> {
        None
    }
}
