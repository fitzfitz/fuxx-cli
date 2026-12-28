//! The turn-end rule (M11bj Task 4): a call still running when its turn ends is a background shell, for every agent —
//! no ■ (only an agent's own shell has one), ended by the call's own later end; your Stop, the process ending and a
//! reopened chat end it.

use super::*;
use crate::providers::test_support::{agent_call, started, sub_tool};
use crate::providers::{LiveTask, ShellEnd, ToolDetail};

fn command(id: &str, cmd: &str) -> Event {
    Event::ToolStarted {
        id: id.into(),
        name: "run_command".into(),
        summary: cmd.into(),
        parent: None,
        detail: Some(ToolDetail::Command(cmd.into())),
        writes: Vec::new(),
        texts: Vec::new(),
    }
}

fn turn_done() -> Event {
    Event::TurnDone {
        ok: true,
        message: None,
    }
}

fn finished(id: &str, ok: bool) -> Event {
    Event::ToolFinished {
        id: id.into(),
        ok,
        summary: String::new(),
        output: None,
    }
}

fn running(c: &Conversation, id: &str) -> bool {
    c.items()
        .iter()
        .any(|i| matches!(i, Item::Tool { id: t, running: true, .. } if t == id))
}

/// A turn that started `sleep 30` and ended while it runs.
fn lingering() -> Conversation {
    let mut c = Conversation::new();
    c.you("go".into(), Vec::new());
    c.apply(command("c1", "sleep 30"));
    c.apply(turn_done());
    c
}

#[test]
fn a_call_running_at_turn_end_stays_running() {
    let c = lingering();
    assert!(running(&c, "c1"), "the row still runs");
    assert_eq!(c.shells().counts(), (0, 1));
    let shell = c
        .shells()
        .running_for_call("c1")
        .expect("a shell for the call");
    assert!(!shell.stop, "no ■ for a shell only the rule knows");
    assert_eq!(shell.command, "sleep 30");
    assert_eq!(shell.pid, None);
    assert_ne!(c.status(), Status::Working, "the turn is over");
}

#[test]
fn its_later_end_ends_the_shell() {
    for (ok, end) in [(true, ShellEnd::Done), (false, ShellEnd::Failed)] {
        let mut c = lingering();
        c.apply(finished("c1", ok));
        assert!(!running(&c, "c1"));
        let shell = c.shells().get("c1").expect("the shell");
        assert_eq!(shell.ended.map(|(e, _)| e), Some(end));
    }
}

#[test]
fn a_stop_ends_the_turns_running_calls() {
    let mut c = Conversation::new();
    c.you("go".into(), Vec::new());
    c.apply(command("c1", "sleep 30"));
    c.stop_asked();
    c.apply(turn_done());
    assert!(c.shells().is_empty());
    assert!(!running(&c, "c1"));
    // The next turn's lingering call is a shell again: the stop was that turn's.
    c.you("again".into(), Vec::new());
    c.apply(command("c2", "sleep 30"));
    c.apply(turn_done());
    assert!(c.shells().running_for_call("c2").is_some());
}

#[test]
fn a_lingering_call_is_stopped_when_the_process_ends() {
    let mut c = lingering();
    c.process_ended(Some(0), "");
    assert!(!running(&c, "c1"));
    let shell = c.shells().get("c1").expect("the shell");
    assert_eq!(shell.ended.map(|(e, _)| e), Some(ShellEnd::Stopped));
}

#[test]
fn a_replayed_running_call_reads_stopped() {
    let mut c = Conversation::new();
    c.past(vec![
        Past::You {
            text: "go".into(),
            id: None,
        },
        Past::Event(command("c1", "npm run dev")),
        Past::Event(turn_done()),
    ]);
    assert!(!running(&c, "c1"));
    let shell = c.shells().get("c1").expect("the shell");
    assert_eq!(shell.ended.map(|(e, _)| e), Some(ShellEnd::Stopped));
    let (done, all) = c.shells().counts();
    assert_eq!(done, all, "nothing reads as running");
}

#[test]
fn an_explicit_shell_replaces_the_rules_one_for_its_call() {
    let explicit = || Event::ShellStarted {
        id: "t-9".into(),
        call: "c1".into(),
        description: "Serve".into(),
        command: "npm run dev".into(),
        output: None,
        stop: true,
        pid: None,
        since: None,
    };
    // The agent's own word after the turn ended (agy's transcript).
    let mut c = lingering();
    c.apply(explicit());
    assert_eq!(c.shells().counts(), (0, 1));
    let shell = c.shells().running_for_call("c1").expect("one shell");
    assert_eq!((shell.id.as_str(), shell.stop), ("t-9", true));
    // Before it (Codex says so at its turn's end): the rule finds the call a shell already.
    let mut c = Conversation::new();
    c.you("go".into(), Vec::new());
    c.apply(command("c1", "npm run dev"));
    c.apply(explicit());
    c.apply(turn_done());
    assert_eq!(c.shells().counts(), (0, 1));
    assert_eq!(
        c.shells().running_for_call("c1").map(|s| s.id.as_str()),
        Some("t-9")
    );
}

#[test]
fn a_lanes_running_call_is_not_a_shell() {
    let mut c = Conversation::new();
    c.you("go".into(), Vec::new());
    c.apply(agent_call("lane1"));
    c.apply(started("lane1", "Explore"));
    c.apply(sub_tool("r1", "lane1"));
    c.apply(turn_done());
    assert!(
        c.shells().is_empty(),
        "a subagent's call and its steps are lanes, not shells"
    );
}

#[test]
fn shell_line_sets_the_last_line() {
    let mut c = lingering();
    c.apply(Event::ShellLine {
        id: "c1".into(),
        line: "listening on :3000".into(),
    });
    let shell = c.shells().get("c1").expect("the shell");
    assert_eq!(shell.last_line.as_deref(), Some("listening on :3000"));
}

/// Only a command is a background shell: a call that waits at its turn's end for something else (agy's
/// `ask_question` over its native path, waiting on your answer; the screenshot run found it as a shell) settles as
/// before.
#[test]
fn a_call_that_is_no_command_is_not_a_shell() {
    let mut c = Conversation::new();
    c.you("go".into(), Vec::new());
    c.apply(Event::ToolStarted {
        id: "q1".into(),
        name: "other".into(),
        summary: "Run ask_question".into(),
        parent: None,
        detail: None,
        writes: Vec::new(),
        texts: Vec::new(),
    });
    c.apply(turn_done());
    assert!(
        c.shells().is_empty(),
        "no shell for a call that is no command"
    );
    assert!(!running(&c, "q1"), "it settles as before");
}

/// Review fix: a shell the history started and never ended (Gemini's "moved to background (PID: N)" in a replayed
/// load) reads stopped too: its process is not this session's to watch.
#[test]
fn a_replayed_shell_reads_stopped() {
    let mut c = Conversation::new();
    c.past(vec![
        Past::You {
            text: "go".into(),
            id: None,
        },
        Past::Event(command("c1", "npm run dev")),
        Past::Event(finished("c1", true)),
        Past::Event(Event::ShellStarted {
            id: "pid-72301".into(),
            call: "c1".into(),
            description: "npm run dev".into(),
            command: "npm run dev".into(),
            output: None,
            stop: false,
            pid: Some(72301),
            since: None,
        }),
        Past::Event(turn_done()),
    ]);
    let shell = c.shells().get("pid-72301").expect("the shell");
    assert_eq!(shell.ended.map(|(e, _)| e), Some(ShellEnd::Stopped));
    assert!(
        c.shells().watched_pids().is_empty(),
        "nothing left to watch"
    );
}

/// Review fix: a Stop no turn end followed (the process ended, or was paused) doesn't reach the next turn.
#[test]
fn a_stop_without_its_turn_end_is_forgotten() {
    let mut c = Conversation::new();
    c.you("go".into(), Vec::new());
    c.apply(command("c1", "sleep 30"));
    c.stop_asked();
    c.process_ended(None, "");
    c.you("again".into(), Vec::new());
    c.apply(command("c2", "sleep 30"));
    c.apply(turn_done());
    assert!(c.shells().running_for_call("c2").is_some());
}

/// Claude's list no longer names a shell whose own end never came (M11bl): it reads stopped, and its call's row
/// stops saying it runs. The event names no shell's end, so the tab has no banner to say.
#[test]
fn the_list_ends_a_shell_without_a_banner() {
    let mut c = Conversation::new();
    c.you("go".into(), Vec::new());
    c.apply(command("c1", "npm run dev"));
    c.apply(finished("c1", true));
    c.apply(Event::ShellsLive(vec![LiveTask {
        id: "b1".into(),
        description: "Serve".into(),
        stop: true,
    }]));
    c.apply(Event::ShellStarted {
        id: "b1".into(),
        call: "c1".into(),
        description: "Serve".into(),
        command: "npm run dev".into(),
        output: None,
        stop: true,
        pid: None,
        since: None,
    });
    let row = c.tool_index("c1").expect("its row");
    let running = c.version(row);
    c.apply(Event::ShellsLive(Vec::new()));
    let shell = c.shells().get("b1").expect("the shell");
    assert_eq!(shell.ended.map(|(e, _)| e), Some(ShellEnd::Stopped));
    assert!(c.shells().running_for_call("c1").is_none());
    assert!(c.version(row) > running, "its row is drawn again");
}

/// A command moved to the background counts its time from its own start.
#[test]
fn a_moved_command_keeps_its_time() {
    let began = std::time::Instant::now() - std::time::Duration::from_secs(120);
    let mut c = Conversation::new();
    c.apply(Event::ShellStarted {
        id: "b1".into(),
        call: "c1".into(),
        description: "Build".into(),
        command: "make".into(),
        output: None,
        stop: true,
        pid: None,
        since: Some(began),
    });
    assert_eq!(c.shells().get("b1").map(|s| s.started), Some(began));
}
