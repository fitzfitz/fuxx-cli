//! The wire: JSON-RPC 2.0 framing (`rpc`), ACP's requests and answers (`types`), its session updates
//! (`updates`) and the account's limits (`quota`), as typed structs.
//! Owns: every `serde_json::Value` in the crate; past this folder messages are typed. Must not: hold session state.

pub(crate) mod auth;
pub(crate) mod drafts;
pub(crate) mod quota;
pub(crate) mod rpc;
pub(crate) mod types;
pub(crate) mod updates;

use crate::error::AcpError;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// A message's params or result, opaque past this folder (note 50, rule 7): the session reads it into a type.
#[derive(Debug, PartialEq)]
pub(crate) struct Payload(pub(in crate::wire) Value);

impl Payload {
    /// It as a `T`; a shape it can't take is `InvalidParams`.
    pub(crate) fn read<T: DeserializeOwned>(self) -> Result<T, AcpError> {
        serde_json::from_value(self.0).map_err(|e| AcpError::InvalidParams(e.to_string()))
    }
}
