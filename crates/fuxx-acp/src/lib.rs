//! fuxx-acp — fuxx's ACP (Agent Client Protocol) client (M11av).
//!
//! A GPUI-free, sans-IO state machine: the agent's stdout lines go in ([`AcpClient::on_line`]), your actions go in
//! ([`AcpClient::act`]); typed [`AcpEvent`]s and the lines to write to the agent's stdin come out ([`Output`]).
//! The app owns the process and every other I/O. This file is the crate's only public door.
//! Must not: spawn processes, touch the disk, know GPUI, or name an agent outside `profiles/`.

mod agent_client;
mod error;
mod event;
mod ids;
pub mod profiles;
mod session;
mod tool_server;
mod wire;

pub use agent_client::AgentClient;
pub use error::AcpError;
pub use event::{
    AcpAction, AcpEvent, Applied, Catalog, Choice, CommandInfo, CompactionState, ConfigOption,
    Cost, FormAnswer, FormOption, FormQuestion, ImageBlock, LimitStatus, LoginMethod, ModeInfo,
    Output, PermKind, PermOption, PermissionAsk, PlanEntry, PlanState, QuestionAsk, Queued,
    RateWindow, ShellEnd, StopReason, ToolCall, ToolContent, ToolKind,
};
pub use ids::{RpcId, SessionId, ToolCallId};
pub use profiles::{AccountWays, AcpProfile, BackgroundShell, LaneRef, SignIn, SubagentCall};
pub use session::{AcpClient, BranchAt, OpenOptions, RESUME_NOTICE};
pub use tool_server::ToolServer;
