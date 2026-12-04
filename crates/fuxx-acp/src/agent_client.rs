//! The one shape every agent client has (M11ax): lines in, actions in; events and lines out. `AcpClient` has it, and
//! so does `fuxx_codex::CodexClient` (Codex's app-server), so the app's translator takes either. Owns: `AgentClient`.
//! Must not: hold state.

use crate::event::{AcpAction, Output};
use crate::session::AcpClient;

/// A sans-IO agent client: the app writes `hello`'s lines first, then every line the agent prints goes to `on_line`
/// and every action to `act`; each gives events for the app and lines for the agent's stdin.
pub trait AgentClient: Send {
    /// The first lines to write (the handshake).
    fn hello(&mut self) -> Vec<String>;
    /// One line the agent printed.
    fn on_line(&mut self, line: &str) -> Output;
    /// Something you do.
    fn act(&mut self, action: AcpAction) -> Output;
}

impl AgentClient for AcpClient {
    fn hello(&mut self) -> Vec<String> {
        AcpClient::hello(self)
    }

    fn on_line(&mut self, line: &str) -> Output {
        AcpClient::on_line(self, line)
    }

    fn act(&mut self, action: AcpAction) -> Output {
        AcpClient::act(self, action)
    }
}
