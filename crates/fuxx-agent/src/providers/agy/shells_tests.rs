//! agy's daemons on its stream (M11bj Task 5, agy 1.5.30): stdout's `result` comes at once while the `run_command`
//! step stays `ACTIVE`; only the main transcript says it runs as a background task (its id and log), that it
//! finished (with its exit code), and the model's reply when it woke.

use super::super::translate::AgyTranslator;
use crate::agent_conversation::Conversation;
use crate::providers::agy::MAIN_FOLLOW;
use crate::providers::{Event, ShellEnd, Translator};
use fuxx_term::status::Status;
use std::path::PathBuf;

const STDOUT: &str = include_str!("../fixtures/agy-background-daemon.jsonl");
const TRANSCRIPT: &str = include_str!("../fixtures/agy-background-daemon-transcript.jsonl");
const CONV: &str = "c58aa041-7fd9-47db-8c53-ada2f051804e";

/// The turn as fuxx reads it: stdout first, then the transcript's lines as the follower reads them later.
fn run(transcript_lines: usize) -> (Vec<Event>, Conversation) {
    let mut t = AgyTranslator {
        gemini_dir: Some(PathBuf::from("/tmp/fx/gemini")),
        ..AgyTranslator::default()
    };
    t.encode(&crate::providers::Action::Send {
        text: "start the daemon".into(),
        images: Vec::new(),
        files: Vec::new(),
        id: None,
    });
    let mut events: Vec<Event> = STDOUT.lines().flat_map(|l| t.decode(l)).collect();
    for line in TRANSCRIPT.lines().take(transcript_lines) {
        events.extend(t.decode_followed(MAIN_FOLLOW, line));
    }
    let mut c = Conversation::new();
    c.you("start the daemon".into(), Vec::new());
    for e in events.clone() {
        c.apply(e);
    }
    (events, c)
}

#[test]
fn agy_daemon_shell_from_the_transcript() {
    let task = format!("{CONV}/task-2");
    let call = format!("{CONV}:2");
    // While it runs: its own shell (the transcript's id and log) for the step the rule kept running.
    let (_, c) = run(4);
    let shell = c.shells().running_for_call(&call).expect("a running shell");
    assert_eq!(shell.id, task);
    assert!(!shell.stop, "agy gives fuxx no way to stop it");
    assert_eq!(
        shell.output.as_deref(),
        Some(
            PathBuf::from(format!(
                "~/.gemini/antigravity-cli/brain/{CONV}/.system_generated/tasks/task-2.log"
            ))
            .as_path()
        )
    );
    assert_ne!(c.status(), Status::Working, "stdout's turn is over");
    // Its end, and the reply agy woke for: the step done, the turn closed again.
    let (events, c) = run(6);
    let shell = c.shells().get(&task).expect("the shell");
    assert_eq!(shell.ended.map(|(e, _)| e), Some(ShellEnd::Done));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::ToolFinished { id, ok: true, .. } if *id == call)),
        "{events:?}"
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::MessageDone { text, .. } if text.starts_with("The background daemon finished"))),
        "{events:?}"
    );
    assert_ne!(c.status(), Status::Working, "the wake reply's turn ended");
}

/// The transcript's lines from the daemon's end on (its system message, then a reply).
fn end_and_reply(reply_step: i64) -> Vec<String> {
    let mut lines: Vec<String> = TRANSCRIPT.lines().take(5).map(String::from).collect();
    let mut reply: serde_json::Value =
        serde_json::from_str(TRANSCRIPT.lines().nth(5).unwrap()).unwrap();
    reply["step_index"] = reply_step.into();
    lines.push(reply.to_string());
    lines
}

fn turn_ends(events: &[Event]) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, Event::TurnDone { .. }))
        .count()
}

/// Review fix: an "Ask Main about it" turn is a turn too: a daemon that ends during it wakes nothing (its reply is
/// that turn's, from stdout).
#[test]
fn an_about_turn_is_no_wake() {
    let mut t = AgyTranslator {
        gemini_dir: Some(PathBuf::from("/tmp/fx/gemini")),
        ..AgyTranslator::default()
    };
    t.encode(&crate::providers::Action::Send {
        text: "start the daemon".into(),
        images: Vec::new(),
        files: Vec::new(),
        id: None,
    });
    let mut events: Vec<Event> = STDOUT.lines().flat_map(|l| t.decode(l)).collect();
    t.encode(&crate::providers::Action::About {
        lane: "l1".into(),
        label: "Explore".into(),
        text: "what did it find?".into(),
        id: None,
        live: false,
    });
    for line in end_and_reply(9) {
        events.extend(t.decode_followed(MAIN_FOLLOW, &line));
    }
    // Only stdout's own result ended a turn.
    assert_eq!(turn_ends(&events), 1, "{events:?}");
}

/// Review fix (hand-written step index): a reply stdout already gave (the poller read the transcript late) is no
/// wake-up.
#[test]
fn a_reply_stdout_already_gave_is_no_wake() {
    let mut t = AgyTranslator {
        gemini_dir: Some(PathBuf::from("/tmp/fx/gemini")),
        ..AgyTranslator::default()
    };
    t.encode(&crate::providers::Action::Send {
        text: "start the daemon".into(),
        images: Vec::new(),
        files: Vec::new(),
        id: None,
    });
    let mut events: Vec<Event> = STDOUT.lines().flat_map(|l| t.decode(l)).collect();
    // stdout delivered steps up to 3; a "reply" at step 3 is the turn's own.
    for line in end_and_reply(3) {
        events.extend(t.decode_followed(MAIN_FOLLOW, &line));
    }
    assert_eq!(turn_ends(&events), 1, "{events:?}");
}
