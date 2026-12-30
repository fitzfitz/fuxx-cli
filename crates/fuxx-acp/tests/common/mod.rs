//! Helpers shared by the crate's test files: a stand-in agent profile, a client, and ways to feed it lines.
#![allow(dead_code, unreachable_pub)] // each test file uses part of this

use fuxx_acp::{AcpAction, AcpClient, AcpEvent, AcpProfile, OpenOptions, SessionId};
use serde_json::Value;

pub struct TestAgent;

impl AcpProfile for TestAgent {
    fn command(&self) -> Vec<String> {
        vec!["test-agent".to_string()]
    }
    fn program(&self) -> &'static str {
        "test-agent"
    }
}

pub static AGENT: TestAgent = TestAgent;

pub fn client(resume: Option<&str>) -> AcpClient {
    AcpClient::new(
        &AGENT,
        OpenOptions {
            cwd: "/tmp/fx".into(),
            resume: resume.map(|s| SessionId(s.into())),
            branch: None,
            client_version: "0.13.16".into(),
            prompt_suggestions: true,
            instructions: None,
            tools: None,
        },
    )
}

pub fn parse(line: &str) -> Value {
    serde_json::from_str(line).expect("a JSON line")
}

/// Feeds `lines` (JSON objects, one per line) and gathers what comes out.
pub fn feed(c: &mut AcpClient, lines: &str) -> (Vec<AcpEvent>, Vec<String>) {
    let (mut events, mut out) = (Vec::new(), Vec::new());
    for line in lines.lines().filter(|l| !l.trim().is_empty()) {
        let o = c.on_line(line);
        events.extend(o.events);
        out.extend(o.lines);
    }
    (events, out)
}

pub fn send(text: &str) -> AcpAction {
    AcpAction::Send {
        text: text.into(),
        images: Vec::new(),
        files: Vec::new(),
        tag: None,
    }
}

pub const INIT_OK: &str = r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1,"agentCapabilities":{"loadSession":true}}}"#;
pub const NEW_OK: &str = r#"{"jsonrpc":"2.0","id":2,"result":{"sessionId":"s-new"}}"#;

/// A client with its session open (`s-new`), nothing pending.
pub fn ready() -> AcpClient {
    let mut c = client(None);
    c.hello();
    feed(&mut c, &format!("{INIT_OK}\n{NEW_OK}"));
    c
}

/// A fresh client that says hello, takes `actions` (messages, settings) at once, then reads `fixture` whole.
pub fn drive(
    resume: Option<&str>,
    actions: Vec<AcpAction>,
    fixture: &str,
) -> (Vec<AcpEvent>, Vec<String>) {
    let mut c = client(resume);
    c.hello();
    let mut out = Vec::new();
    for action in actions {
        out.extend(c.act(action).lines);
    }
    let (events, lines) = feed(&mut c, fixture);
    out.extend(lines);
    (events, out)
}

/// The events worth a snapshot: everything but the bulky catalogs and the usage ticks.
pub fn story(events: Vec<AcpEvent>) -> Vec<AcpEvent> {
    events
        .into_iter()
        .filter(|e| !matches!(e, AcpEvent::Catalog(_) | AcpEvent::Usage { .. }))
        .collect()
}

/// A client for `profile` (a real agent's), its session open as `main`.
pub fn ready_as(profile: &'static dyn AcpProfile, main: &str) -> AcpClient {
    let mut c = AcpClient::new(
        profile,
        OpenOptions {
            cwd: "/tmp/fx".into(),
            resume: None,
            branch: None,
            client_version: "0.13.16".into(),
            prompt_suggestions: true,
            instructions: None,
            tools: None,
        },
    );
    c.hello();
    let new = format!(r#"{{"jsonrpc":"2.0","id":2,"result":{{"sessionId":"{main}"}}}}"#);
    feed(&mut c, &format!("{INIT_OK}\n{new}"));
    c
}
