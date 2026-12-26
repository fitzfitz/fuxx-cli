//! `fuxx tab-tools` (hidden): the tool server fuxx attaches to each agent tab, which its agent starts itself. Three
//! tools (`fuxx_calls::tools`), each one request to the running fuxx under the tab's own secret. Owns: how the server
//! is started and what it learns from its environment. Must not: decide who may call whom (fuxx does), or say the
//! secret anywhere but on the socket.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use fuxx_acp::ToolServer;
use fuxx_calls::tools;
use serde_json::{Value, json};

use crate::api_client::{self, ClientError};
use crate::mcp::server::{self, Tools, tool_result, unknown_tool};

/// The hidden command.
pub const COMMAND: &str = "tab-tools";
const SOCKET: &str = "FUXX_TABS_SOCKET";
const SECRET: &str = "FUXX_TABS_SECRET";
/// How long fuxx may hold an ask, in seconds.
const WAIT: &str = "FUXX_TABS_WAIT";

/// How often a long ask says it still runs.
const TICK: Duration = Duration::from_secs(20);
/// How much longer than fuxx the agent is told to wait: fuxx's own answer then always comes first.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "attached by the tab calls, the next task")
)]
const SPARE: Duration = Duration::from_secs(30);

/// The server for one tab's agent: `program` is this fuxx, `wait` how long an ask may be held.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "attached by the tab calls, the next task")
)]
pub fn tool_server(program: &Path, socket: &Path, secret: &str, wait: Duration) -> ToolServer {
    ToolServer {
        name: tools::SERVER.into(),
        command: program.display().to_string(),
        args: vec![COMMAND.into()],
        env: vec![
            (SOCKET.into(), socket.display().to_string()),
            (SECRET.into(), secret.into()),
            (WAIT.into(), wait.as_secs().to_string()),
        ],
        call_limit: wait + SPARE,
    }
}

/// How this process reaches its tab's fuxx.
struct Link {
    socket: PathBuf,
    secret: String,
    wait: u64,
}

impl Link {
    fn read(var: impl Fn(&str) -> Option<String>) -> Option<Self> {
        Some(Self {
            socket: var(SOCKET)?.into(),
            secret: var(SECRET)?,
            wait: var(WAIT)?.parse().ok()?,
        })
    }
}

struct TabTools {
    link: Option<Link>,
    every: Duration,
}

impl Tools for TabTools {
    fn instructions(&self) -> &str {
        tools::INSTRUCTIONS
    }

    fn list(&self) -> Value {
        tools::list()
    }

    fn call(&self, name: &str, args: &Value, tick: &dyn Fn()) -> Result<Value, (i64, String)> {
        if !tools::NAMES.contains(&name) {
            return Err(unknown_tool(name));
        }
        let said = tools::request(name, args).and_then(|mut request| {
            let link = self
                .link
                .as_ref()
                .ok_or("this tool only works in an agent tab that fuxx started")?;
            request.params["secret"] = json!(link.secret);
            if request.method == "tab.ask" {
                request.params["wait"] = json!(link.wait);
            }
            api_client::call_ticking(&link.socket, &request, self.every, tick)
                .map(|result| tools::reply(name, &result))
                .map_err(|e| match e {
                    ClientError::Unreachable(message) | ClientError::Api { message, .. } => message,
                })
        });
        Ok(match said {
            Ok(text) => tool_result(text, false),
            Err(why) => tool_result(why, true),
        })
    }
}

/// Serve the tools on stdio until standard input closes; returns the exit code.
pub fn run() -> i32 {
    let link = Link::read(|name| std::env::var(name).ok());
    if link.is_none() {
        eprintln!("[fuxx] {COMMAND}: not started by a fuxx agent tab; every tool will fail");
    }
    server::serve(COMMAND, Arc::new(TabTools { link, every: TICK }))
}

#[cfg(test)]
#[path = "tab_tools_tests.rs"]
mod tests;
