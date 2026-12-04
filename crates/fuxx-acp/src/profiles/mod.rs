//! Agent profiles: what one agent needs beyond plain ACP — how to start it, and its extras: what it says only in its
//! own `_meta`. Owns: the `AcpProfile` trait (each extra a hook with a do-nothing default, so the session never names
//! an agent) and one profile per agent. Raw JSON is read here and in `wire/` only. Must not: hold session state.

pub mod agy;
pub mod claude;
pub mod gemini;
pub mod generic;
pub mod opencode;

use crate::event::RateWindow;
use crate::ids::SessionId;
use serde_json::Value;
use std::path::Path;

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
    /// The account's usage windows a `usage_update`'s `_meta` carries. Default: none.
    fn rate_limits(&self, _meta: Option<&Value>) -> Vec<RateWindow> {
        Vec::new()
    }
}
