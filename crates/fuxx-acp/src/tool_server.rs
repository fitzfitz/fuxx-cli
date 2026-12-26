//! A tool server (MCP, over stdio) an agent is given for one session: the agent starts it itself. Owns: `ToolServer`.
//! Must not: write any one agent's form of it (`wire` and each other client do).

use std::time::Duration;

/// How to start the server, and how long the agent may wait for one of its calls.
#[derive(Clone, PartialEq, Eq)]
pub struct ToolServer {
    pub name: String,
    pub command: String,
    pub args: Vec<String>,
    /// Holds the tab's secret: never logged, never part of a command line.
    pub env: Vec<(String, String)>,
    pub call_limit: Duration,
}

/// Its environment by name only.
impl std::fmt::Debug for ToolServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names: Vec<&str> = self.env.iter().map(|(name, _)| name.as_str()).collect();
        f.debug_struct("ToolServer")
            .field("name", &self.name)
            .field("command", &self.command)
            .field("args", &self.args)
            .field("env", &names)
            .field("call_limit", &self.call_limit)
            .finish()
    }
}
