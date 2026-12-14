//! The session: one ACP conversation's state machine — opening it (`lifecycle`), running turns and dispatching what
//! the agent says (`client`), applying its updates (`updates`), its permission requests (`permissions`), and the
//! reply being written (`turn`). Must not: do I/O; JSON stays in `wire/`.

mod call_extras;
mod client;
mod lifecycle;
mod permissions;
mod questions;
mod subagents;
mod turn;
mod updates;

pub use client::{AcpClient, OpenOptions};
pub use lifecycle::RESUME_NOTICE;
