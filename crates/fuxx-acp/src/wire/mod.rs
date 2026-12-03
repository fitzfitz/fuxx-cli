//! The wire: JSON-RPC 2.0 framing (`rpc`) and ACP's messages as typed structs (`types`).
//! Owns: every `serde_json::Value` in the crate; past this folder messages are typed. Must not: hold session state.

pub(crate) mod rpc;
pub(crate) mod types;
