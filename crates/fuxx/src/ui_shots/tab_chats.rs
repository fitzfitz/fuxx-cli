//! M11bf's scenes of a call as each side's chat shows it: waiting under a busy chat, received with its sender's name,
//! asked as a step of the caller's.

use fuxx_agent::agent_conversation::Item;
use fuxx_agent::providers::{Event, by_name};
use gpui::px;
use serde_json::{Value, json};

use super::agent_activity::{click, part};
use super::agent_box::{feed, said};
use super::chrome::settle_frames;
use super::tab_calls::stage;
use super::{Kind, Scene, Themes};

pub(super) const FILE: &str = file!();

const SOURCES: &[&str] = &[
    "crates/fuxx/src/tab_calls/",
    "crates/fuxx/src/agent_tab/called.rs",
    "crates/fuxx/src/agent_tab/pending.rs",
    "crates/fuxx-calls/src/",
    "crates/fuxx-agent/src/providers/claude/tools.rs",
];

const fn scene(name: &'static str, run: fn()) -> Scene {
    Scene {
        name,
        run,
        themes: Themes::One,
        serial: false,
        kind: Kind::Visual,
        sources: SOURCES,
    }
}

pub(super) const SCENES: &[Scene] = &[
    scene("call-waiting", call_waiting),
    scene("call-waiting-long", call_waiting_long),
    scene("call-received", call_received),
    scene("call-asked", call_asked),
];

/// A message held under a busy chat: who it is from, what it asks, a way to turn it down.
fn call_waiting() {
    stage("call-waiting", &["claude", "codex"], true, |s| {
        let (caller, busy) = (s.view(0), s.view(1));
        feed(s.cx, &caller, |t, cx| {
            t.send("fix the retry logic".into(), cx)
        });
        feed(s.cx, &busy, |t, cx| {
            t.send("write docs for the exporter".into(), cx)
        });
        let handle = s.handle(1);
        let _asked = s.ask(0, &handle, "Which file does the exporter write to?");
        s.focus(1);
        assert_eq!(s.waiting(1), ["Which file does the exporter write to?"]);
        assert_eq!(said(s.cx, &busy), ["write docs for the exporter"]);
    });
}

/// Calls of any length and number stay a small part of the tab: each cut to its first lines, all of them scrolling.
fn call_waiting_long() {
    stage(
        "call-waiting-long",
        &["claude", "codex", "claude"],
        true,
        |s| {
            let busy = s.view(1);
            feed(s.cx, &busy, |t, cx| {
                t.send("write docs for the exporter".into(), cx)
            });
            let handle = s.handle(1);
            let long: Vec<_> = (1..=200).map(|n| format!("Log line {n}")).collect();
            let _long = s.ask(0, &handle, &long.join("\n"));
            let _more: Vec<_> = (1..=4)
                .map(|n| s.ask(2, &handle, &format!("Question {n}: which file is it?")))
                .collect();
            s.focus(1);
            let area = part(s.cx, &busy, "call-waiting-long", "pending");
            assert!(area.size.height <= px(240.), "{area:?}");
        },
    );
}

/// The same message in an idle tab's chat: its sender's name over it, the answer under it.
fn call_received() {
    stage("call-received", &["claude", "codex"], true, |s| {
        let caller = s.view(0);
        feed(s.cx, &caller, |t, cx| {
            t.send("fix the retry logic".into(), cx)
        });
        let asked = s.ask(0, "codex-1", "Where is the retry delay set?");
        s.answers(
            1,
            "In `src/net/retry.rs`: `BASE_DELAY`, 200 ms, doubled each try.",
        );
        assert!(s.hears(&asked).starts_with("In `src/net/retry.rs`"));
        s.focus(1);
    });
}

/// The caller's side: "Ask tab" and the tab as a step, what it answered, the reply that uses it. Read from what
/// Claude Code sends, so the scene breaks when the step's words do.
fn call_asked() {
    stage("call-asked", &["claude", "codex"], true, |s| {
        let caller = s.view(0);
        feed(s.cx, &caller, |t, cx| {
            t.send("fix the retry logic".into(), cx)
        });
        let mut claude = by_name("claude").expect("Claude").translator();
        let mut say = |line: Value| claude.decode(&line.to_string());
        let calls = [
            (
                "t1",
                "list_tabs",
                json!({}),
                "codex-1 (Codex, idle) ~/code/web",
            ),
            (
                "t2",
                "ask_tab",
                json!({ "tab": "codex-1", "message": "Where is the retry delay set?" }),
                "In src/net/retry.rs: BASE_DELAY, 200 ms.",
            ),
            (
                "t3",
                "read_tab",
                json!({ "tab": "@tab:codex-1" }),
                "You: hi\nAgent: Hello.",
            ),
        ];
        let mut events = Vec::new();
        for (id, tool, input, answer) in calls {
            events.extend(say(
                json!({ "type": "assistant", "parent_tool_use_id": null, "message": { "content": [
                    { "type": "tool_use", "id": id, "name": format!("mcp__fuxx_tabs__{tool}"), "input": input }] } }),
            ));
            events.extend(say(
                json!({ "type": "user", "parent_tool_use_id": null, "message": { "content": [
                    { "type": "tool_result", "tool_use_id": id, "content": answer }] } }),
            ));
        }
        events.push(Event::MessageDone {
            message: "m1".into(),
            text: "The delay is `BASE_DELAY` in `src/net/retry.rs`. I'll cap it there.".into(),
            parent: None,
        });
        s.events(0, events);
        s.focus(0);
        // The turn unfolded, for its steps to be seen.
        let fold = part(s.cx, &caller, "call-asked", "turn-folded");
        click(s.cx, s.window, fold);
        settle_frames(s.cx, s.window);
        let steps: Vec<_> = s.cx.read(|cx| {
            let items = caller.read(cx).shot_items();
            items
                .iter()
                .filter_map(|item| match item {
                    Item::Tool { name, summary, .. } => Some(format!("{name}|{summary}")),
                    _ => None,
                })
                .collect()
        });
        assert_eq!(
            steps,
            ["List tabs|List tabs", "Ask tab|codex-1", "Read tab|codex-1"]
        );
    });
}
