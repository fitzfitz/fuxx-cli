//! What goes in and out of the client: the events it reports, the actions it takes, and one call's output.
//! Owns: `AcpEvent`, `AcpAction`, `Output`; their parts live in `tools`, `catalog`, `permission`.
//! Must not: hold state or parse JSON.

mod catalog;
mod drafts;
mod permission;
mod tools;

pub use catalog::{
    Catalog, Choice, CommandInfo, ConfigOption, Cost, LimitStatus, ModeInfo, RateWindow,
};
pub use drafts::{FormAnswer, FormOption, FormQuestion, QuestionAsk};
pub use permission::{PermKind, PermOption, PermissionAsk};
pub use tools::{PlanEntry, PlanState, ToolCall, ToolContent, ToolKind};

use crate::ids::{RpcId, SessionId, ToolCallId};
use std::path::PathBuf;

/// Something the agent did, in fuxx's terms.
#[derive(Clone, Debug, PartialEq)]
pub enum AcpEvent {
    /// The logins the agent can run in a terminal (ACP's terminal auth), as it offered them at `initialize`; only
    /// when it offered one.
    LoginMethods(Vec<LoginMethod>),
    /// The conversation so far is gone: a fresh session is being opened in its place (M11ay `/new`); a `Started`
    /// with its id follows.
    Cleared,
    /// The catalog's commands that are skills, by name (Codex's `skills/list`; M11ay).
    Skills(Vec<String>),
    /// The session is open (new, or loaded for a resume).
    Started {
        session: SessionId,
        model: Option<String>,
    },
    /// A line to show in the conversation that isn't the agent's own words.
    Notice(String),
    /// More of the agent's reply `message`.
    TextDelta {
        message: String,
        text: String,
        /// The subagent lane (its own session) that says it; None: the main agent.
        lane: Option<SessionId>,
    },
    /// More of the agent's thinking (`message`: its own id, apart from replies).
    Thought { message: String, text: String },
    /// Reply `message` is complete: its whole `text`.
    MessageDone {
        message: String,
        text: String,
        lane: Option<SessionId>,
    },
    /// The turn ended.
    TurnDone { stop: StopReason },
    /// The turn failed: the agent's words.
    TurnFailed(String),
    /// Something went wrong outside a turn (starting, opening the session).
    Error(String),
    /// A tool call began (the reply before it is done).
    ToolStarted(ToolCall),
    /// A running tool call changed (its title, content, files).
    ToolUpdated(ToolCall),
    /// A tool call ended: `ok` unless it failed; its text output, if any.
    ToolFinished {
        id: ToolCallId,
        ok: bool,
        output: Option<String>,
    },
    /// The agent's plan, whole.
    Plan(Vec<PlanEntry>),
    /// The session's mode now.
    Mode(String),
    /// The session's menus changed (sent whole).
    Catalog(Catalog),
    /// Tokens in the context window (`used` of `size`) and the cost so far.
    Usage {
        used: u64,
        size: u64,
        cost: Option<Cost>,
    },
    /// The agent's guess at your next message.
    Suggestion(String),
    /// A message of yours from before, replayed by a resume; `id` the agent's, when it names messages.
    PastUser { text: String, id: Option<String> },
    /// Where your message `message` (a `Send`'s `tag`, or a replayed message's id) can be cut: a branch of `session` at
    /// `cursor` holds what came before it. None: it is the first, and nothing did.
    Cut {
        message: String,
        session: SessionId,
        cursor: Option<String>,
    },
    /// The branch asked for (`OpenOptions::branch`) can't open: the agent's words. Nothing was opened in its place, and
    /// what was held for it is dropped.
    BranchRefused(String),
    /// The agent asks before a tool call; answer with `Allow`, `AlwaysAllow` or `Deny`.
    Permission(PermissionAsk),
    /// The agent asks you a question (a form); answer with `Answer` or `Skip`.
    Question(QuestionAsk),
    /// A subagent began: `lane` its own session.
    SubagentStarted {
        lane: SessionId,
        title: String,
        kind: String,
        /// It can be stopped on its own.
        cancel: bool,
    },
    /// What the main agent asked subagent `lane` to do.
    SubagentTask { lane: SessionId, text: String },
    /// What subagent `lane` reported back.
    SubagentReply { lane: SessionId, text: String },
    /// Subagent `lane` stopped working.
    SubagentEnded { lane: SessionId, stop: StopReason },
    /// Subagent `lane` works again after it had stopped.
    SubagentResumed { lane: SessionId },
    /// A background shell started (M11bj), from tool call `call`: `id` the agent's own (what `StopShell` names); its
    /// output file, when known (a relative path is under the agent's own folder: `AcpProfile::session_home`); `stop`:
    /// the agent can stop it; `pid`: its process, when only that is known.
    ShellStarted {
        id: String,
        call: ToolCallId,
        description: String,
        command: String,
        output: Option<PathBuf>,
        stop: bool,
        pid: Option<u32>,
    },
    /// Background shell `id` ended.
    ShellEnded { id: String, end: ShellEnd },
    /// Background shell `id`'s output's latest line, as the agent pushed it.
    ShellLine { id: String, line: String },
    /// A notification of the agent's own its profile passes on whole (`AcpProfile::passes_on`; M11bj: Claude's raw
    /// messages), its `message` as JSON text, for the app's reader of that agent.
    AgentSignal { message: String },
    /// One of the account's usage windows, as the agent reports it while it works (an agent's extra).
    RateLimit(RateWindow),
    /// The agent compacts its conversation (`id` names one compaction): it began, or how it ended.
    Compaction { id: String, state: CompactionState },
    /// A setting you asked for (`SetMode`, `SetConfig`) took (`refused` None), or the agent refused it, in its words.
    Applied {
        setting: Applied,
        value: String,
        refused: Option<String>,
    },
}

/// Where a compaction is (`AcpEvent::Compaction`).
#[derive(Clone, Debug, PartialEq)]
pub enum CompactionState {
    Running,
    Done,
    /// The agent's reason (empty when it gave none).
    Failed(String),
    Stopped,
}

/// Which setting an `AcpEvent::Applied` is about.
#[derive(Clone, Debug, PartialEq)]
pub enum Applied {
    Mode,
    /// A config option, by its id.
    Config(String),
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
    /// A message. Held until the session is open and no turn runs; then sent as one `session/prompt`. `files` go as
    /// file references after the text (`@` files, M11ay); a client that takes none ignores them.
    Send {
        text: String,
        images: Vec<ImageBlock>,
        files: Vec<PathBuf>,
        /// The app's own name for it (`AcpEvent::Cut` says it); None: it needs no cut.
        tag: Option<String>,
    },
    /// Stop the running turn (`session/cancel`), and cancel any permission still asked; nothing when none runs.
    Interrupt,
    /// Read the account's usage windows now (Codex's `account/rateLimits/read`); nothing for an agent that has none.
    ReadLimits,
    /// Answer permission `ask` with its allow-once option.
    Allow { ask: RpcId },
    /// Answer permission `ask` with its allow-always option.
    AlwaysAllow { ask: RpcId },
    /// Answer permission `ask` with its reject option.
    Deny { ask: RpcId },
    /// Switch the session's mode (held until the session is open).
    SetMode(String),
    /// Set config option `option` to `value` (held until the session is open).
    SetConfig { option: String, value: String },
    /// Answer question `ask`.
    Answer {
        ask: RpcId,
        answers: Vec<FormAnswer>,
    },
    /// Don't answer question `ask` (the agent goes on without).
    Skip { ask: RpcId },
    /// Stop subagent `lane` alone (`session/cancel` of its own session).
    StopSubagent { lane: SessionId },
    /// Stop background shell `id` (a `ShellStarted`'s with `stop`; M11bj: Codex's); an agent that can't writes
    /// nothing.
    StopShell { id: String },
    /// A fresh conversation in the same folder (M11ay `/new`): held behind the messages before it, then
    /// `session/new`; the mode and options in force are asked for again on it.
    NewSession,
    /// Compact the conversation now (Codex's `thread/compact/start`, held like a message); an ACP agent has no
    /// such request (it is sent `/compact` as text instead) and writes nothing.
    Compact,
}

/// Work held until the session is open and no turn runs, in the order it was asked for (M11ay).
#[derive(Clone, Debug, PartialEq)]
pub enum Queued {
    Prompt {
        text: String,
        images: Vec<ImageBlock>,
        files: Vec<PathBuf>,
        tag: Option<String>,
    },
    NewSession,
    Compact,
}

/// What one call gave: events for the app, lines for the agent's stdin.
#[derive(Debug, Default)]
pub struct Output {
    pub events: Vec<AcpEvent>,
    pub lines: Vec<String>,
}

/// A way to log in the agent runs in a terminal (M11aw), as it offered it at `initialize`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoginMethod {
    pub id: String,
    /// The agent's name for it ("Claude Subscription").
    pub name: String,
    pub description: Option<String>,
    /// The command to run, program first.
    pub command: Vec<String>,
}

/// How a background shell ended (M11bj).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellEnd {
    Done,
    Failed,
    /// Stopped (by `StopShell`, or the agent's own stop).
    Stopped,
}
