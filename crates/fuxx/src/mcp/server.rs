//! The message loop of fuxx's tool servers (`fuxx mcp`, `fuxx tab-tools`): Model Context Protocol on stdio,
//! newline-delimited JSON-RPC 2.0, one message per line in, one reply line out. Only MCP messages go to stdout; logs
//! go to stderr. Owns: the handshake, which calls still run, dropping a cancelled call's reply. Must not: know a tool
//! or fuxx's socket (`Tools` does).

use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// The MCP versions this server speaks, newest first.
const PROTOCOL_VERSIONS: &[&str] = &["2025-11-25", "2025-06-18"];

/// How long, at the end of input, calls still running get to finish and answer.
const EXIT_GRACE: Duration = Duration::from_secs(2);

/// JSON-RPC error codes.
const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
pub(super) const INVALID_PARAMS: i64 = -32602;

/// A call, for the tool that runs it.
pub(crate) struct Call<'a> {
    /// Called now and then by a long one: a client that asked for progress then knows it still runs.
    pub tick: &'a dyn Fn(),
    /// Told the connection it waits on, which ends once the agent gives the call up: fuxx then knows, and does no step it still
    /// held.
    pub waits_on: &'a dyn Fn(&UnixStream),
}

#[cfg(test)]
impl Call<'_> {
    /// One nobody follows.
    pub const ALONE: Call<'static> = Call {
        tick: &|| (),
        waits_on: &|_| (),
    };
}

/// What a server offers.
pub(crate) trait Tools {
    /// What it tells the agent about itself.
    fn instructions(&self) -> String;
    /// Its tools, as `tools/list` gives them.
    fn list(&self) -> Value;
    /// Run tool `name`: its result (`tool_result`), or a protocol error (code, message).
    fn call(&self, name: &str, args: &Value, call: &Call<'_>) -> Result<Value, (i64, String)>;
}

/// A tool's text, as the agent gets it.
pub(crate) fn tool_result(text: String, is_error: bool) -> Value {
    json!({ "content": [{ "type": "text", "text": text }], "isError": is_error })
}

/// The protocol error for a tool that isn't there.
pub(crate) fn unknown_tool(name: &str) -> (i64, String) {
    (INVALID_PARAMS, format!("unknown tool: {name}"))
}

fn initialize(params: &Value, instructions: String) -> Value {
    let asked = params["protocolVersion"].as_str();
    let version = asked
        .filter(|v| PROTOCOL_VERSIONS.contains(v))
        .unwrap_or(PROTOCOL_VERSIONS[0]);
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": {} },
        "serverInfo": { "name": "fuxx", "version": env!("CARGO_PKG_VERSION") },
        "instructions": instructions,
    })
}

fn error_reply(id: Value, code: i64, message: String) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

/// The reply to one message, or `None` for a notification (no `id`), which gets none.
pub(super) fn handle(msg: &Value, tools: &dyn Tools, call: &Call<'_>) -> Option<Value> {
    // One object per message; a batch (an array) isn't part of MCP.
    if !msg.is_object() {
        return Some(error_reply(
            Value::Null,
            INVALID_REQUEST,
            "invalid request".into(),
        ));
    }
    let id = msg.get("id")?.clone();
    let Some(method) = msg.get("method").and_then(Value::as_str) else {
        // A client's reply to a request: this server never sends any, so there's nothing to do.
        if msg.get("result").is_some() || msg.get("error").is_some() {
            return None;
        }
        return Some(error_reply(id, INVALID_REQUEST, "invalid request".into()));
    };
    let params = msg.get("params").unwrap_or(&Value::Null);
    let result = match method {
        "initialize" => Ok(initialize(params, tools.instructions())),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools.list() })),
        "tools/call" => match params["name"].as_str() {
            Some(name) => tools.call(name, &params["arguments"], call),
            None => Err((INVALID_PARAMS, "tools/call needs a tool name".into())),
        },
        other => Err((METHOD_NOT_FOUND, format!("method not found: {other}"))),
    };
    Some(match result {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err((code, message)) => error_reply(id, code, message),
    })
}

/// One input line as JSON, or the parse-error reply (with a null id) to send instead.
pub(super) fn parse_line(line: &str) -> Result<Value, Value> {
    serde_json::from_str(line)
        .map_err(|e| error_reply(Value::Null, PARSE_ERROR, format!("parse error: {e}")))
}

/// Write one line. The lock keeps lines from concurrent tool calls whole.
fn send(line: &Value) {
    let mut out = std::io::stdout().lock();
    // A closed stdout means the client is gone; the read loop ends on its own then.
    let _ = writeln!(out, "{line}").and_then(|_| out.flush());
}

/// A lock that a panicked call thread can't poison for the rest.
fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

type SharedTools = Arc<dyn Tools + Send + Sync>;
/// Writes one line.
pub(crate) type Out = Arc<dyn Fn(&Value) + Send + Sync>;

/// The message loop without the stdio: input lines in, lines out through `out`.
pub(crate) struct Server {
    tools: SharedTools,
    out: Out,
    /// The ids (as JSON text) of tool calls still running whose replies are wanted, each with the connection it waits on; a
    /// cancelled call is taken out, so its reply is dropped.
    in_flight: Arc<Mutex<HashMap<String, Option<UnixStream>>>>,
    calls: Vec<JoinHandle<()>>,
}

impl Server {
    pub(crate) fn new(tools: SharedTools, out: Out) -> Self {
        Self {
            tools,
            out,
            in_flight: Arc::default(),
            calls: Vec::new(),
        }
    }

    /// Handle one input line. Each tool call runs on its own thread, so a long one doesn't
    /// hold up pings or other calls.
    pub(crate) fn line(&mut self, bytes: &[u8]) {
        let msg = match std::str::from_utf8(bytes).map_err(|e| e.to_string()) {
            Ok(line) if line.trim().is_empty() => return,
            Ok(line) => parse_line(line),
            Err(e) => Err(error_reply(
                Value::Null,
                PARSE_ERROR,
                format!("parse error: {e}"),
            )),
        };
        let msg = match msg {
            Ok(msg) => msg,
            Err(reply) => return (self.out)(&reply),
        };
        if msg["method"] == "notifications/cancelled" {
            // Its reply is dropped, and what it waits on let go; another may still finish.
            let id = msg["params"]["requestId"].to_string();
            if let Some(Some(socket)) = lock(&self.in_flight).remove(&id) {
                let _ = socket.shutdown(Shutdown::Both);
            }
            return;
        }
        if msg["method"] != "tools/call" {
            let nobody = Call {
                tick: &|| (),
                waits_on: &|_| (),
            };
            if let Some(reply) = handle(&msg, &*self.tools, &nobody) {
                (self.out)(&reply);
            }
            return;
        }
        let id = msg["id"].to_string();
        lock(&self.in_flight).insert(id.clone(), None);
        let (tools, out, in_flight) =
            (self.tools.clone(), self.out.clone(), self.in_flight.clone());
        self.calls.retain(|c| !c.is_finished());
        self.calls.push(std::thread::spawn(move || {
            let token = msg["params"]["_meta"].get("progressToken").cloned();
            let ticks = std::cell::Cell::new(0u64);
            let tick = || {
                let wanted = || lock(&in_flight).contains_key(&id);
                if let Some(token) = token.as_ref().filter(|_| wanted()) {
                    ticks.set(ticks.get() + 1);
                    out(&progress(token, ticks.get()));
                }
            };
            let waits_on = |socket: &UnixStream| match lock(&in_flight).get_mut(&id) {
                Some(kept) => *kept = socket.try_clone().ok(),
                // Given up already.
                None => drop(socket.shutdown(Shutdown::Both)),
            };
            let call = Call {
                tick: &tick,
                waits_on: &waits_on,
            };
            let reply = handle(&msg, &*tools, &call);
            if lock(&in_flight).remove(&id).is_some()
                && let Some(reply) = reply
            {
                out(&reply);
            }
        }));
    }

    /// At the end of input: calls still running get until `grace` to finish and answer. The
    /// rest are abandoned; their sockets close when the process exits, which ends them in fuxx.
    pub(crate) fn finish(mut self, grace: Duration) {
        let deadline = Instant::now() + grace;
        loop {
            self.calls.retain(|c| !c.is_finished());
            if self.calls.is_empty() || Instant::now() >= deadline {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

/// "Still running", to a client that asked to hear so under `token`.
fn progress(token: &Value, count: u64) -> Value {
    json!({
        "jsonrpc": "2.0",
        "method": "notifications/progress",
        "params": { "progressToken": token, "progress": count },
    })
}

/// Serve `tools` on stdio until standard input closes; returns the exit code. `name` is the command, for the log.
pub(crate) fn serve(name: &str, tools: SharedTools) -> i32 {
    let mut server = Server::new(tools, Arc::new(send));
    let mut stdin = std::io::stdin().lock();
    let mut buf = Vec::new();
    let code = loop {
        buf.clear();
        match stdin.read_until(b'\n', &mut buf) {
            Ok(0) => break 0,
            Ok(_) => server.line(&buf),
            Err(e) => {
                eprintln!("[fuxx] {name}: couldn't read standard input: {e}");
                break 1;
            }
        }
    };
    server.finish(EXIT_GRACE);
    code
}
