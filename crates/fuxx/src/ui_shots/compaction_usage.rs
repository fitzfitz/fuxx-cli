//! The compaction chore's scenes (2026-12-05): a Native Claude tab while its agent compacts and after; Codex's and
//! opencode's View Usage; a Gemini tab's box with no usage icon. Lines go through the tab's own translator, as its
//! process would bring them.

use gpui::{AnyWindowHandle, Entity, VisualTestAppContext};

use super::acp::DIMS;
use super::agent::{feed, scene_with, start};
use super::agent_activity::part;
use super::agent_box::{open_usage, usage_rows_of};
use super::{Kind, Scene, Themes};
use crate::agent_box::UsageRow;
use crate::agent_tab::AgentTab;
use fuxx_agent::agent_compaction::{COMPACTED, COMPACTING};
use fuxx_agent::agent_conversation::Item;
use fuxx_agent::agent_process::ProcessEvent;
use fuxx_agent::providers::by_name;
use serde_json::json;

pub(super) const FILE: &str = file!();

const fn visual(name: &'static str, run: fn()) -> Scene {
    Scene {
        name,
        run,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: &[
            "crates/fuxx-agent/src/agent_compaction.rs",
            "crates/fuxx-agent/src/providers/opencode.rs",
            "crates/fuxx-codex/src/session/mod.rs",
        ],
    }
}

pub(super) const SCENES: &[Scene] = &[
    visual("native-compacting", native_compacting),
    visual("native-compacted", native_compacted),
    visual("codex-usage", codex_usage),
    visual("opencode-usage", opencode_usage),
    visual("gemini-no-usage", gemini_no_usage),
];

/// The tab's handshake, then `lines` as its process would bring them.
fn hear(cx: &mut VisualTestAppContext, tab: &Entity<AgentTab>, lines: &[String]) {
    feed(cx, tab, |t, _| t.shot_hello());
    for line in lines {
        let line = line.clone();
        feed(cx, tab, |t, cx| {
            t.shot_process(ProcessEvent::Line(line), cx)
        });
    }
}

/// Claude over its Native connection, opened (initialize, then session/new).
fn claude_open() -> Vec<String> {
    vec![
        json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1,
               "agentCapabilities": {"loadSession": true}}})
        .to_string(),
        json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s-new"}}).to_string(),
    ]
}

fn compaction(status: &str) -> String {
    json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s-new",
           "update": {"sessionUpdate": "compaction_update", "compactionId": "c1", "status": status}}})
    .to_string()
}

fn notices(cx: &VisualTestAppContext, tab: &Entity<AgentTab>) -> Vec<String> {
    cx.read(|cx| {
        tab.read(cx)
            .shot_items()
            .iter()
            .filter_map(|i| match i {
                Item::Notice(t) => Some(t.clone()),
                _ => None,
            })
            .collect()
    })
}

fn claude_scene(name: &str, statuses: &'static [&'static str], want: &'static str) {
    let provider = by_name("claude+acp").expect("Claude's Native provider");
    scene_with(
        provider,
        start(),
        name,
        DIMS,
        move |n, cx, _: AnyWindowHandle, tab| {
            feed(cx, tab, |t, cx| {
                t.send("Keep going with the refactor".into(), cx)
            });
            let mut lines = claude_open();
            lines.extend(statuses.iter().map(|s| compaction(s)));
            hear(cx, tab, &lines);
            assert_eq!(notices(cx, tab), [want], "{n}");
        },
    );
}

/// "Compacting conversation…" while the agent compacts: one notice row, breathing.
fn native_compacting() {
    claude_scene("native-compacting", &["in_progress"], COMPACTING);
}

/// The same row once it's done: the done line, no "Compacting…" left.
fn native_compacted() {
    claude_scene("native-compacted", &["in_progress", "completed"], COMPACTED);
}

/// Codex's View Usage before any message: its windows, the windows it gave once its thread opened, and View Usage asking again.
fn codex_usage() {
    let provider = by_name("codex").expect("Codex");
    scene_with(
        provider,
        start(),
        "codex-usage",
        DIMS,
        |n, cx, window, tab| {
            let now = fuxx_base::clock::now_unix() as i64;
            let window_of = |used: u8, mins: u64, at: i64| json!({"usedPercent": used, "windowDurationMins": mins, "resetsAt": at});
            hear(
                cx,
                tab,
                &[
                    json!({"id": 1, "result": {}}).to_string(),
                    json!({"id": 4, "result": {"thread": {"id": "t1"}}}).to_string(),
                    json!({"id": 5, "result": {"rateLimits": {
                        "primary": window_of(12, 1440, now + 5 * 3600),
                        "secondary": window_of(40, 10080, now + 3 * 86_400)}}})
                    .to_string(),
                ],
            );
            // What the tab itself writes (a scene keeps only that, not what its translator answers on its own).
            let asked = |cx: &VisualTestAppContext| {
                cx.read(|cx| tab.read(cx).shot_written())
                    .iter()
                    .filter(|l| l.contains("\"account/rateLimits/read\""))
                    .count()
            };
            assert_eq!(asked(cx), 0, "{n}: nothing asked before View Usage");
            open_usage(n, cx, window, tab);
            assert_eq!(asked(cx), 1, "{n}: View Usage asks again");
            let limits = usage_rows_of(cx, tab)
                .into_iter()
                .filter(|r| matches!(r, UsageRow::Limit { .. }))
                .count();
            assert_eq!(limits, 2, "{n}: {:?}", usage_rows_of(cx, tab));
        },
    );
}

/// opencode's View Usage: its last 7 days, as `opencode stats` printed them.
fn opencode_usage() {
    let provider = by_name("opencode").expect("opencode");
    scene_with(
        provider,
        start(),
        "opencode-usage",
        DIMS,
        |n, cx, window, tab| {
            let read = fuxx_agent::providers::opencode::read_usage(include_str!(
                "../../../fuxx-agent/src/providers/fixtures/opencode-stats.txt"
            ));
            feed(cx, tab, |t, cx| {
                t.shot_usage(
                    crate::agent_catalog::Lookup::Ready(read.unwrap()),
                    Vec::new(),
                    cx,
                )
            });
            open_usage(n, cx, window, tab);
            assert_eq!(
                usage_rows_of(cx, tab),
                [
                    UsageRow::Heading("Last 7 days".into()),
                    UsageRow::Text("Cost: $0.00".into()),
                    UsageRow::Text("Tokens: 178.8K in \u{b7} 1.5K out".into()),
                    UsageRow::Text("Sessions: 9".into()),
                ],
                "{n}"
            );
        },
    );
}

/// Gemini has nothing to show: its box has no usage icon.
fn gemini_no_usage() {
    let provider = by_name("gemini").expect("Gemini");
    scene_with(
        provider,
        start(),
        "gemini-no-usage",
        DIMS,
        |n, cx, _: AnyWindowHandle, tab| {
            part(cx, tab, n, "send");
            assert!(
                cx.read(|cx| tab.read(cx).shot_part("usage-button"))
                    .is_none(),
                "{n}: no usage icon"
            );
        },
    );
}
