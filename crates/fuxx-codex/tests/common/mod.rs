//! Helpers shared by the crate's test files: a client, ways to feed it lines, and a fixture's answers renumbered to
//! the client's own request ids (the probe numbered its steps; the client numbers what it sends).
#![allow(dead_code, unreachable_pub)] // each test file uses part of this

use fuxx_acp::{AcpAction, AcpEvent, AgentClient, OpenOptions, SessionId};
use fuxx_codex::CodexClient;
use serde_json::Value;

pub fn client(resume: Option<&str>) -> CodexClient {
    CodexClient::new(OpenOptions {
        cwd: "/tmp/fx".into(),
        resume: resume.map(|s| SessionId(s.into())),
        branch: None,
        client_version: "0.13.17".into(),
        prompt_suggestions: true,
        instructions: None,
        tools: None,
    })
}

pub fn parse(line: &str) -> Value {
    serde_json::from_str(line).expect("a JSON line")
}

/// Feeds `lines` (one JSON object per line) and gathers what comes out.
pub fn feed(c: &mut CodexClient, lines: &str) -> (Vec<AcpEvent>, Vec<String>) {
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

/// `fixture` with each answer's id moved by `map` (probe id → client id); answers not in `map` are left out, so
/// an answer to a step the client doesn't take is never read as another's.
pub fn renumber(fixture: &str, map: &[(i64, i64)]) -> String {
    fixture
        .lines()
        .filter_map(|line| {
            let mut v: Value = serde_json::from_str(line).ok()?;
            let is_answer = v.get("method").is_none();
            if is_answer {
                let id = v.get("id")?.as_i64()?;
                let (_, to) = map.iter().find(|(from, _)| *from == id)?;
                v["id"] = Value::from(*to);
            }
            Some(v.to_string())
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The events worth a snapshot: everything but the menus, usage ticks and rate limits.
pub fn story(events: Vec<AcpEvent>) -> Vec<AcpEvent> {
    events
        .into_iter()
        .filter(|e| {
            !matches!(
                e,
                AcpEvent::Catalog(_) | AcpEvent::Usage { .. } | AcpEvent::RateLimit(_)
            )
        })
        .collect()
}

/// A client that says hello, sends `text` at once, then reads `fixture` (already renumbered) whole.
pub fn turn(text: &str, fixture: &str) -> (CodexClient, Vec<AcpEvent>, Vec<String>) {
    let mut c = client(None);
    let mut out = c.hello();
    out.extend(c.act(send(text)).lines);
    let (events, lines) = feed(&mut c, fixture);
    out.extend(lines);
    (c, events, out)
}

/// The lines among `out` that are requests or notifications with `method`.
pub fn sent(out: &[String], method: &str) -> Vec<Value> {
    out.iter()
        .map(|l| parse(l))
        .filter(|v| v["method"] == method)
        .collect()
}

/// Feeds `fixture` up to the first ask (a permission or a question): the events so far, and the lines left.
pub fn until_asked<'a>(c: &mut CodexClient, fixture: &'a str) -> (Vec<AcpEvent>, Vec<&'a str>) {
    let mut events = Vec::new();
    let mut lines = fixture.lines();
    for line in lines.by_ref() {
        let o = c.on_line(line);
        let asked = o
            .events
            .iter()
            .any(|e| matches!(e, AcpEvent::Permission(_) | AcpEvent::Question(_)));
        events.extend(o.events);
        if asked {
            break;
        }
    }
    (events, lines.collect())
}
