//! The crate's errors (note 50, rule 8): what went wrong on the wire, with the JSON-RPC code each one is answered by.
//! Owns: `AcpError`. Must not: word errors for the screen (the app does that at its edge).

/// An error on the ACP connection.
#[derive(thiserror::Error, Clone, Debug, PartialEq)]
pub enum AcpError {
    /// The agent asked for a method fuxx doesn't serve.
    #[error("method not found: {0}")]
    UnknownMethod(String),
    /// A message's params didn't have the shape the method needs.
    #[error("invalid params: {0}")]
    InvalidParams(String),
    /// The agent speaks another version of ACP.
    #[error("The agent speaks protocol version {0}; fuxx speaks version 1")]
    Version(u64),
    /// The agent answered a request of fuxx's with an error.
    #[error("{message}")]
    Rpc { code: i64, message: String },
}

impl AcpError {
    /// The JSON-RPC error code this error is answered with.
    pub fn code(&self) -> i64 {
        match self {
            AcpError::UnknownMethod(_) => -32601,
            AcpError::InvalidParams(_) => -32602,
            AcpError::Version(_) => -32600,
            AcpError::Rpc { code, .. } => *code,
        }
    }
}
