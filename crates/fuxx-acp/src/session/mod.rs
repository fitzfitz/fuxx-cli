//! The session: one ACP conversation's state machine — opening it (`lifecycle`), running turns and dispatching what
//! the agent says (`client`), and the reply being written (`turn`). Must not: do I/O; JSON stays in `wire/`.

mod client;
mod lifecycle;
mod turn;

pub use client::{AcpClient, OpenOptions};
