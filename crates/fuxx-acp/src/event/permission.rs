//! A permission the agent asks for, and its options. Owns: `PermissionAsk`, `PermOption`, `PermKind`.
//! Must not: parse JSON or answer (the session answers).

use super::tools::ToolCall;
use crate::ids::RpcId;

/// The agent asks before a tool call; `ask` names the request to answer.
#[derive(Clone, Debug, PartialEq)]
pub struct PermissionAsk {
    pub ask: RpcId,
    pub call: ToolCall,
    pub options: Vec<PermOption>,
}

/// One answer the agent offers, in its own words.
#[derive(Clone, Debug, PartialEq)]
pub struct PermOption {
    pub id: String,
    pub name: String,
    pub kind: PermKind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PermKind {
    AllowOnce,
    AllowAlways,
    RejectOnce,
    RejectAlways,
    Other(String),
}

impl PermKind {
    pub(crate) fn parse(kind: &str) -> Self {
        match kind {
            "allow_once" => PermKind::AllowOnce,
            "allow_always" => PermKind::AllowAlways,
            "reject_once" => PermKind::RejectOnce,
            "reject_always" => PermKind::RejectAlways,
            other => PermKind::Other(other.to_string()),
        }
    }
}
