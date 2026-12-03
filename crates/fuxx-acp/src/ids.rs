//! Typed ids (note 50, rule 7): a session, a tool call and a JSON-RPC message id are never mixed up as bare strings.
//! Owns: the id newtypes. Must not: parse or build messages.

use serde::{Deserialize, Serialize};
use std::fmt;

macro_rules! string_id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub String);

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

string_id!(
    /// An ACP session: one conversation.
    SessionId
);
string_id!(
    /// One tool call in a conversation.
    ToolCallId
);

/// A JSON-RPC message id, kept exactly as the peer sent it: any number (a float, past `i64`), a string, or null.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(untagged)]
pub enum RpcId {
    Num(serde_json::Number),
    Str(String),
    Null,
}

impl fmt::Display for RpcId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RpcId::Num(n) => write!(f, "{n}"),
            RpcId::Str(s) => f.write_str(s),
            RpcId::Null => f.write_str("null"),
        }
    }
}
