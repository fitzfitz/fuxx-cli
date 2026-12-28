//! Background shells on the native path (M11bj Task 5): Claude's raw messages read by the Claude provider's own shell
//! reader (no ■: the adapter has no stop without posing as another client), Gemini's shell with its log under the
//! agent's own folder, and ■ written to the agent as `AcpAction::StopShell`.

use super::{INIT_NEW, decode, start, translator};
use crate::providers::{Event, ShellEnd};
use std::path::PathBuf;

const CLAUDE_RAW: &str =
    include_str!("../../../../../fuxx-acp/tests/fixtures/acp-claude-background-raw.jsonl");
const GEMINI: &str =
    include_str!("../../../../../fuxx-acp/tests/fixtures/acp-gemini-background.jsonl");

/// The initialize answer (the recordings open the session themselves).
const INIT1: &str =
    "{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"protocolVersion\":1,\"agentCapabilities\":{}}}";

#[test]
fn claude_native_background_is_a_shell() {
    let mut t = translator("claude+acp", &start(None));
    decode(&mut t, INIT1);
    let (events, _) = decode(&mut t, CLAUDE_RAW);
    let started = events.iter().position(|e| {
        matches!(e, Event::ShellStarted { id, call, stop: false, output: Some(out), command, .. }
            if id == "b5p2tsny2" && call == "toolu_01A1fnBCCUzccvodJZ46Yazm"
                && out.to_string_lossy().ends_with(".output") && command.contains("sleep 15"))
    });
    let ended = events.iter().position(
        |e| matches!(e, Event::ShellEnded { id, end: ShellEnd::Done, .. } if id == "b5p2tsny2"),
    );
    assert!(started.is_some() && ended > started, "{events:?}");
}

#[test]
fn gemini_s_log_is_under_its_own_folder() {
    let mut s = start(None);
    s.env = vec![("GEMINI_CLI_HOME".into(), "/tmp/fx/account".into())];
    let mut t = translator("gemini+acp", &s);
    decode(&mut t, INIT_NEW);
    let (events, _) = decode(&mut t, GEMINI);
    let shell = events.iter().find_map(|e| match e {
        Event::ShellStarted {
            id,
            output,
            stop,
            pid,
            ..
        } => Some((id.clone(), output.clone(), *stop, *pid)),
        _ => None,
    });
    assert_eq!(
        shell,
        Some((
            "pid-72301".into(),
            Some(PathBuf::from(
                "/tmp/fx/account/.gemini/tmp/background-processes/background-72301.log"
            )),
            false,
            Some(72301),
        ))
    );
}

/// Claude's native path reads a command moved to the background as its stream does (M11bl): the same reader.
#[test]
fn claude_native_moved_command_is_a_shell() {
    const MOVED: &str =
        include_str!("../../../../../fuxx-acp/tests/fixtures/acp-claude-background-moved.jsonl");
    let mut t = translator("claude+acp", &start(None));
    decode(&mut t, INIT1);
    let (events, _) = decode(&mut t, MOVED);
    let told: Vec<bool> = events
        .iter()
        .filter_map(|e| match e {
            Event::ShellStarted {
                id,
                command,
                output,
                since: Some(_),
                stop: false,
                ..
            } if id == "b2lqa81km" && command.contains("sleep 1") => Some(output.is_some()),
            _ => None,
        })
        .collect();
    assert_eq!(told, [false, true], "{events:?}");
    let lists: Vec<usize> = events
        .iter()
        .filter_map(|e| match e {
            Event::ShellsLive(tasks) => Some(tasks.len()),
            _ => None,
        })
        .collect();
    assert_eq!(lists, [1, 0]);
}
