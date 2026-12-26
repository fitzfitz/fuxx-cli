//! M11av's scenes: what an ACP tab shows. The Task 0 recordings go through the ACP translator (`claude+acp`,
//! `agy+acp`) and its events into a scene tab — the rows are the ones stream tabs use; the events are ACP's.

use gpui::{AnyWindowHandle, Entity, VisualTestAppContext};

use super::agent::{feed, scene_sized};
use super::{Kind, Scene, Themes};
use crate::agent_tab::AgentTab;
use fuxx_agent::agent_conversation::Item;
use fuxx_agent::providers::{Action, Event, Start, by_name};

pub(super) const FILE: &str = file!();

const SOURCES: &[&str] = &[
    "crates/fuxx-agent/src/providers/acp/adapter.rs",
    "crates/fuxx-agent/src/providers/acp/drafts.rs",
    "crates/fuxx-acp/src/session/questions.rs",
    "crates/fuxx-acp/src/session/subagents.rs",
];

pub(super) const fn visual(name: &'static str, run: fn()) -> Scene {
    Scene {
        name,
        run,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: SOURCES,
    }
}

pub(super) const SCENES: &[Scene] = &[
    visual("acp-question-card", acp_question_card),
    visual("acp-agy-question-card", acp_agy_question_card),
    visual("acp-subagent-lane", acp_subagent_lane),
];

pub(super) const DIMS: (f32, f32) = (900.0, 700.0);
pub(super) const ASK: &str =
    "Ask me one multiple-choice question about which greeting main.rs should print";

/// `lines` (a recording, or the part of one a scene needs) through provider `id`'s ACP translator, after one message.
pub(super) fn acp_events(id: &str, lines: &str) -> Vec<Event> {
    let start = Start {
        tools: None,
        env: Vec::new(),
        cwd: "/tmp/fx".into(),
        resume: None,
        new_id: None,
        mode: None,
        model: None,
        effort: None,
        extra_args: Vec::new(),
        branch: None,
    };
    let mut t = by_name(id)
        .expect("an ACP provider")
        .translator_for(&start, true);
    t.hello();
    t.encode(&Action::Send {
        text: ASK.into(),
        images: Vec::new(),
        id: None,
        files: Vec::new(),
    });
    lines.lines().flat_map(|l| t.decode(l)).collect()
}

/// You ask, the ACP events come, and the tab holds what `want` looks for.
pub(super) fn plays(
    n: &str,
    cx: &mut VisualTestAppContext,
    tab: &Entity<AgentTab>,
    events: Vec<Event>,
    want: fn(&AgentTab) -> bool,
) {
    feed(cx, tab, |t, cx| t.send(ASK.into(), cx));
    feed(cx, tab, |t, cx| t.shot_feed(events, cx));
    cx.update(|cx| assert!(want(tab.read(cx)), "{n}"));
}

fn has_question(t: &AgentTab) -> bool {
    t.shot_items()
        .iter()
        .any(|i| matches!(i, Item::Question { .. }))
}

/// Claude's `AskUserQuestion` over ACP (an `elicitation/create` form): today's question card, its four options.
fn acp_question_card() {
    let events = acp_events(
        "claude+acp",
        include_str!("../../../fuxx-acp/tests/fixtures/acp-claude-question.jsonl"),
    );
    scene_sized(
        "acp-question-card",
        DIMS,
        move |n, cx, _: AnyWindowHandle, tab| plays(n, cx, tab, events.clone(), has_question),
    );
}

/// agy's `ask_question` over ACP: the card agy's print mode never brought (it answered "User Skipped").
fn acp_agy_question_card() {
    let events = acp_events(
        "agy+acp",
        include_str!("../../../fuxx-acp/tests/fixtures/acp-agy-question.jsonl"),
    );
    scene_sized(
        "acp-agy-question-card",
        DIMS,
        move |n, cx, _: AnyWindowHandle, tab| plays(n, cx, tab, events.clone(), has_question),
    );
}

/// A Claude subagent over ACP (`subagent_update`, `session_message`): its lane with its task, its call in it.
fn acp_subagent_lane() {
    let lines: Vec<&str> = include_str!("../../../fuxx-acp/tests/fixtures/acp-claude-rich.jsonl")
        .lines()
        .filter(|l| {
            l.contains("\"id\":1,")
                || l.contains("\"id\":2,")
                || l.contains("subagent_update")
                || l.contains("session_message")
                || l.contains("parentToolUseId")
        })
        .collect();
    let events = acp_events("claude+acp", &lines.join("\n"));
    scene_sized(
        "acp-subagent-lane",
        DIMS,
        move |n, cx, _: AnyWindowHandle, tab| {
            plays(n, cx, tab, events.clone(), |t| {
                t.conversation.lane("aeae3593293aede09").is_some()
            })
        },
    );
}
