//! Background shells over ACP (M11bj Task 5): Claude's adapter asked for its raw messages (they pass on as they are,
//! for the Claude provider's own shell reader), Gemini's "moved to background (PID: N)" read as a shell, opencode's
//! none, and agy's wake-up after a daemon ends closed by its own `usage_update`.

mod common;

use common::*;
use fuxx_acp::{AcpClient, AcpEvent, AcpProfile, OpenOptions, SessionId};
use serde_json::{Value, json};
use std::path::PathBuf;

const CLAUDE_RAW: &str = include_str!("fixtures/acp-claude-background-raw.jsonl");
const GEMINI: &str = include_str!("fixtures/acp-gemini-background.jsonl");
const OPENCODE: &str = include_str!("fixtures/acp-opencode-background.jsonl");
const AGY_DAEMON: &str = include_str!("fixtures/acp-agy-background-daemon.jsonl");

fn main_of(fixture: &str) -> String {
    fixture
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .find_map(|v| v["params"]["sessionId"].as_str().map(String::from))
        .expect("a session id")
}

/// The recording's notifications (not its answers) through a client with `profile`.
fn events(profile: &'static dyn AcpProfile, fixture: &str) -> Vec<AcpEvent> {
    let mut c = ready_as(profile, &main_of(fixture));
    let notes: Vec<&str> = fixture
        .lines()
        .filter(|l| l.contains("\"method\""))
        .collect();
    feed(&mut c, &notes.join("\n")).0
}

fn claude_client(resume: Option<&str>) -> AcpClient {
    AcpClient::new(
        &fuxx_acp::profiles::claude::PROFILE,
        OpenOptions {
            cwd: "/tmp/fx".into(),
            resume: resume.map(|s| SessionId(s.into())),
            branch: None,
            client_version: "0.14.4".into(),
            prompt_suggestions: true,
            instructions: Some("Be brief.".into()),
            tools: None,
        },
    )
}

/// The `_meta` the client opened its session with (`session/new` or `session/load`).
fn open_meta(resume: Option<&str>) -> Value {
    let mut c = claude_client(resume);
    c.hello();
    let init = r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1,"agentCapabilities":{"loadSession":true}}}"#;
    let (_, out) = feed(&mut c, init);
    let open = out
        .iter()
        .map(|l| parse(l))
        .find(|v| v["method"] == "session/new" || v["method"] == "session/load")
        .expect("the session opens");
    open["params"]["_meta"].clone()
}

#[test]
fn claude_asks_for_its_raw_messages() {
    for resume in [None, Some("s-old")] {
        let meta = open_meta(resume);
        let filter = &meta["claudeCode"]["emitRawSDKMessages"];
        for subtype in [
            "task_started",
            "task_updated",
            "task_notification",
            "background_tasks_changed",
        ] {
            assert!(
                filter
                    .as_array()
                    .is_some_and(|f| f.contains(&json!({"type": "system", "subtype": subtype}))),
                "{subtype} in {meta}"
            );
        }
        // fuxx's instructions are still there beside it.
        assert_eq!(meta["systemPrompt"]["append"], "Be brief.", "{meta}");
    }
}

#[test]
fn claude_raw_messages_pass_on() {
    let signals: Vec<Value> = events(&fuxx_acp::profiles::claude::PROFILE, CLAUDE_RAW)
        .into_iter()
        .filter_map(|e| match e {
            AcpEvent::AgentSignal { message } => serde_json::from_str(&message).ok(),
            _ => None,
        })
        .collect();
    let sent = CLAUDE_RAW
        .lines()
        .filter(|l| l.contains("_claude/sdkMessage"))
        .count();
    assert_eq!(signals.len(), sent);
    assert!(signals.iter().any(|m| m["subtype"] == "task_started"));
    assert!(signals.iter().any(|m| m["subtype"] == "task_notification"));
}

#[test]
fn gemini_background_call_is_a_shell() {
    let events = events(&fuxx_acp::profiles::gemini::PROFILE, GEMINI);
    let shell = events.iter().find_map(|e| match e {
        AcpEvent::ShellStarted {
            id,
            call,
            output,
            stop,
            pid,
            ..
        } => Some((id.clone(), call.0.clone(), output.clone(), *stop, *pid)),
        _ => None,
    });
    assert_eq!(
        shell,
        Some((
            "pid-72301".into(),
            "run_shell_command__call_6613302324987015232".into(),
            Some(PathBuf::from(
                "tmp/background-processes/background-72301.log"
            )),
            false,
            Some(72301),
        ))
    );
}

#[test]
fn opencode_has_no_shells() {
    let events = events(&fuxx_acp::profiles::opencode::PROFILE, OPENCODE);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, AcpEvent::ShellStarted { .. }))
    );
}

#[test]
fn agy_wake_turn_never_stays_open() {
    let ends = |events: &[AcpEvent]| {
        events
            .iter()
            .filter(|e| matches!(e, AcpEvent::TurnDone { .. }))
            .count()
    };
    // The prompt's answer ends the turn; the daemon's end and the wake reply come after it, closed by agy's own
    // `usage_update`.
    let mut c = ready_as(&fuxx_acp::profiles::agy::PROFILE, &main_of(AGY_DAEMON));
    c.act(send("start the daemon"));
    // Its first line answers `session/new` (already read); the prompt's answer is id 3, as the client asks it.
    let lines: Vec<&str> = AGY_DAEMON.lines().skip(1).collect();
    let (events, _) = feed(&mut c, &lines.join("\n"));
    let finished = events
        .iter()
        .position(|e| matches!(e, AcpEvent::ToolFinished { ok: true, .. }));
    assert!(
        finished.is_some(),
        "the daemon's late `completed`: {events:?}"
    );
    assert!(
        matches!(events.last(), Some(AcpEvent::TurnDone { .. })),
        "{events:?}"
    );
    assert!(ends(&events) >= 1);
    // Hand-written: a usage tick in the middle of the wake reply still leaves the last word a turn's end.
    let mut c = ready_as(&fuxx_acp::profiles::agy::PROFILE, "s-new");
    let update = |u: Value| {
        json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s-new", "update": u}})
            .to_string()
    };
    let chunk = |t: &str| {
        update(
            json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": t}}),
        )
    };
    let usage = || update(json!({"sessionUpdate": "usage_update", "used": 1, "size": 10}));
    let wake = [chunk("The daemon"), usage(), chunk(" finished."), usage()];
    let (events, _) = feed(&mut c, &wake.join("\n"));
    assert!(
        matches!(events.last(), Some(AcpEvent::TurnDone { .. })),
        "{events:?}"
    );
}

fn upd(u: Value) -> String {
    json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s-new", "update": u}}).to_string()
}

/// Review fix (hand-written: the recording's daemon exited 0): agy's call `completed` with a non-zero
/// `rawOutput.exit_code` failed.
#[test]
fn agy_reads_a_failed_exit_code() {
    let mut c = ready_as(&fuxx_acp::profiles::agy::PROFILE, "s-new");
    let lines = [
        upd(
            json!({"sessionUpdate": "tool_call", "toolCallId": "c1", "kind": "execute", "title": "false",
            "status": "in_progress"}),
        ),
        upd(
            json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "completed",
            "rawOutput": {"exit_code": 1}}),
        ),
    ];
    let (events, _) = feed(&mut c, &lines.join("\n"));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, AcpEvent::ToolFinished { ok: false, .. })),
        "{events:?}"
    );
}

/// Review fix: a call's `completed` said twice starts its shell once (an ended one isn't started again).
#[test]
fn a_shell_is_started_once_per_call() {
    let mut c = ready_as(&fuxx_acp::profiles::gemini::PROFILE, "s-new");
    let done = upd(
        json!({"sessionUpdate": "tool_call_update", "toolCallId": "g1", "status": "completed",
        "content": [{"type": "content", "content": {"type": "text",
            "text": "Command moved to background (PID: 4242). Output hidden."}}]}),
    );
    let start = upd(
        json!({"sessionUpdate": "tool_call", "toolCallId": "g1", "kind": "execute",
        "title": "npm run dev", "status": "in_progress"}),
    );
    let (events, _) = feed(&mut c, &[start, done.clone(), done].join("\n"));
    let started = events
        .iter()
        .filter(|e| matches!(e, AcpEvent::ShellStarted { .. }))
        .count();
    assert_eq!(started, 1, "{events:?}");
}
