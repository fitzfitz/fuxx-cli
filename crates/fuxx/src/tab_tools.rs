//! `fuxx tab-tools` (hidden): the tool server fuxx attaches to each agent tab, which its agent starts itself. Its
//! tools (`fuxx_calls::tools`), each one request to the running fuxx under the tab's own secret. Owns: how the server
//! is started and what it learns from its environment. Must not: decide who may call whom (fuxx does), or say the
//! secret anywhere but on the socket.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use fuxx_acp::ToolServer;
use fuxx_calls::tools;
use fuxx_wire::scripting::BROWSER_METHODS;
use serde_json::{Value, json};

use crate::api_client::{self, ClientError};
use crate::mcp::pages;
use crate::mcp::server::{self, Call, Tools, tool_result, unknown_tool};

/// The hidden command.
pub const COMMAND: &str = "tab-tools";
const SOCKET: &str = "FUXX_TABS_SOCKET";
const SECRET: &str = "FUXX_TABS_SECRET";
/// How long fuxx may hold a call, in seconds.
const WAIT: &str = "FUXX_TABS_WAIT";
/// Set when the tab has the browser tools.
const BROWSER: &str = "FUXX_TABS_BROWSER";

/// How often a long ask says it still runs.
const TICK: Duration = Duration::from_secs(20);
/// How much longer than fuxx the agent is told to wait: fuxx's own answer then always comes first.
const SPARE: Duration = Duration::from_secs(30);

/// The server for one tab's agent: `program` is this fuxx, `wait` how long a call may be held, `browser` whether it has
/// the browser tools.
pub fn tool_server(
    program: &Path,
    socket: &Path,
    secret: &str,
    wait: Duration,
    browser: bool,
) -> ToolServer {
    let mut env = vec![
        (SOCKET.into(), socket.display().to_string()),
        (SECRET.into(), secret.into()),
        (WAIT.into(), wait.as_secs().to_string()),
    ];
    if browser {
        env.push((BROWSER.into(), "1".into()));
    }
    ToolServer {
        name: tools::SERVER.into(),
        command: program.display().to_string(),
        args: vec![COMMAND.into()],
        env,
        call_limit: wait + SPARE,
    }
}

/// How this process reaches its tab's fuxx.
struct Link {
    socket: PathBuf,
    secret: String,
    wait: u64,
    browser: bool,
}

impl Link {
    fn read(var: impl Fn(&str) -> Option<String>) -> Option<Self> {
        Some(Self {
            socket: var(SOCKET)?.into(),
            secret: var(SECRET)?,
            wait: var(WAIT)?.parse().ok()?,
            browser: var(BROWSER).is_some(),
        })
    }
}

struct TabTools {
    link: Option<Link>,
    every: Duration,
}

impl TabTools {
    fn browser(&self) -> bool {
        self.link.as_ref().is_some_and(|link| link.browser)
    }
}

impl Tools for TabTools {
    fn instructions(&self) -> String {
        tools::instructions(self.browser())
    }

    fn list(&self) -> Value {
        tools::list(self.browser())
    }

    fn call(&self, name: &str, args: &Value, call: &Call<'_>) -> Result<Value, (i64, String)> {
        if !tools::has(name, self.browser()) {
            return Err(unknown_tool(name));
        }
        let said = tools::request(name, args).and_then(|mut request| {
            let link = self
                .link
                .as_ref()
                .ok_or("this tool only works in an agent tab that fuxx started")?;
            request.params["secret"] = json!(link.secret);
            let page = BROWSER_METHODS.contains(&request.method.as_str());
            if page || request.method == "tab.ask" {
                request.params["wait"] = json!(link.wait);
            }
            // A question for another tab goes on without its asker, as before.
            let opened: &dyn Fn(&_) = if page { call.waits_on } else { &|_| () };
            api_client::call_ticking(&link.socket, &request, self.every, call.tick, opened)
                .map(|result| match page {
                    true => pages::result(&request.method, &result),
                    false => tool_result(tools::reply(name, &result), false),
                })
                .map_err(|e| match e {
                    ClientError::Unreachable(message) | ClientError::Api { message, .. } => message,
                })
        });
        Ok(said.unwrap_or_else(|why| tool_result(why, true)))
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
