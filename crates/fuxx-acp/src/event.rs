//! What goes in and out of the client: the events it reports, the actions it takes, and one call's output.
//! Owns: `AcpEvent`, `AcpAction`, `Output` and their small types. Must not: hold state or parse JSON.

use crate::ids::SessionId;

/// Something the agent did, in fuxx's terms.
#[derive(Clone, Debug, PartialEq)]
pub enum AcpEvent {
    /// The session is open (new, or loaded for a resume).
    Started {
        session: SessionId,
        model: Option<String>,
    },
    /// A line to show in the conversation that isn't the agent's own words.
    Notice(String),
    /// More of the agent's reply `message`.
    TextDelta { message: String, text: String },
    /// More of the agent's thinking (`message`: its own id, apart from replies).
    Thought { message: String, text: String },
    /// Reply `message` is complete: its whole `text`.
    MessageDone { message: String, text: String },
    /// The turn ended.
    TurnDone { stop: StopReason },
    /// The turn failed: the agent's words.
    TurnFailed(String),
    /// Something went wrong outside a turn (starting, opening the session).
    Error(String),
}

/// Why a turn ended, as ACP names it.
#[derive(Clone, Debug, PartialEq)]
pub enum StopReason {
    EndTurn,
    Cancelled,
    MaxTokens,
    Refusal,
    Other(String),
}

impl StopReason {
    pub(crate) fn parse(reason: &str) -> Self {
        match reason {
            "end_turn" => StopReason::EndTurn,
            "cancelled" => StopReason::Cancelled,
            "max_tokens" | "max_turn_requests" => StopReason::MaxTokens,
            "refusal" => StopReason::Refusal,
            other => StopReason::Other(other.to_string()),
        }
    }
}

/// An image to send with a message: base64 `data`, and the file it came from (sent as text to an agent that takes
/// no images).
#[derive(Clone, Debug, PartialEq)]
pub struct ImageBlock {
    pub mime_type: String,
    pub data: String,
    pub path: String,
}

/// Something you do.
#[derive(Clone, Debug, PartialEq)]
pub enum AcpAction {
    /// A message. Held until the session is open and no turn runs; then sent as one `session/prompt`.
    Send {
        text: String,
        images: Vec<ImageBlock>,
    },
    /// Stop the running turn (`session/cancel`); nothing when none runs.
    Interrupt,
}

/// What one call gave: events for the app, lines for the agent's stdin.
#[derive(Debug, Default)]
pub struct Output {
    pub events: Vec<AcpEvent>,
    pub lines: Vec<String>,
}
