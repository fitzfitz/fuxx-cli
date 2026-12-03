//! The wire: JSON-RPC 2.0 framing (`rpc`), ACP's requests and answers (`types`) and its session updates
//! (`updates`), as typed structs.
//! Owns: every `serde_json::Value` in the crate; past this folder messages are typed. Must not: hold session state.

pub(crate) mod drafts;
pub(crate) mod rpc;
pub(crate) mod types;
pub(crate) mod updates;
