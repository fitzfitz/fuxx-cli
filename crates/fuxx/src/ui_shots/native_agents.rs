//! M11ax's scenes: Codex, opencode and Gemini as Native agent tabs — each agent's Task 0 recording through its
//! provider into a scene tab of that provider (its own badge) — and the Welcome card offering the five agents, with
//! Gemini's install line when it isn't found.

use gpui::{AnyWindowHandle, VisualTestAppContext};

use super::acp::{DIMS, acp_events, plays, visual};
use super::agent::scene_with;
use super::welcome::{open_welcome_on, welcome_build, welcome_found, welcome_state};
use super::{Kind, Scene, Slot, Themes, render_with, save_shot, shot_theme, shot_themes, slotted};
use crate::agent_tab::AgentTab;
use fuxx_agent::agent_conversation::Item;
use fuxx_agent::providers::by_name;

pub(super) const FILE: &str = file!();

pub(super) const SCENES: &[Scene] = &[
    visual("codex-turn", codex_turn),
    visual("opencode-turn", opencode_turn),
    visual("gemini-turn", gemini_turn),
    Scene {
        name: "welcome-agents",
        run: welcome_agents,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: &[
            "crates/fuxx/src/welcome.rs",
            "crates/fuxx/src/welcome_items.rs",
            "crates/fuxx-agent/src/presets.rs",
        ],
    },
];

fn has_tool(t: &AgentTab) -> bool {
    t.shot_items()
        .iter()
        .any(|i| matches!(i, Item::Tool { .. }))
}

/// A recorded turn of agent `agent` through its Native provider, in a tab of it: its tool calls drawn.
fn turn(agent: &'static str, name: &'static str, lines: String) {
    let id = format!("{agent}+native");
    let events = acp_events(&id, &lines);
    let provider = by_name(&id).expect("a Native provider");
    scene_with(
        provider,
        super::agent::start(),
        name,
        DIMS,
        move |n, cx, _: AnyWindowHandle, tab| plays(n, cx, tab, events.clone(), has_tool),
    );
}

/// The recording's answers with the ids this client gives its requests (Codex's probe numbered them its own way):
/// initialize 1, thread/start 3 → 4, turn/start 4 → 5.
fn codex_ids(fixture: &str) -> String {
    fixture
        .lines()
        .filter_map(|line| {
            let mut v: serde_json::Value = serde_json::from_str(line).ok()?;
            if v.get("method").is_none() {
                let to = match v.get("id")?.as_i64()? {
                    1 => 1,
                    3 => 4,
                    4 => 5,
                    _ => return None,
                };
                v["id"] = to.into();
            }
            Some(v.to_string())
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Codex through its app-server: a command it ran and a file it changed, as fuxx's rows.
fn codex_turn() {
    let fixture = include_str!("../../../fuxx-codex/tests/fixtures/codex-tools.jsonl");
    turn("codex", "codex-turn", codex_ids(fixture));
}

/// opencode over its built-in mode: its tool calls.
fn opencode_turn() {
    let fixture = include_str!("../../../fuxx-acp/tests/fixtures/acp-opencode-tools.jsonl");
    turn("opencode", "opencode-turn", fixture.to_string());
}

/// Gemini CLI over its built-in mode: its tool calls (its file reads went through fuxx).
fn gemini_turn() {
    let fixture = include_str!("../../../fuxx-acp/tests/fixtures/acp-gemini-tools.jsonl");
    turn("gemini", "gemini-turn", fixture.to_string());
}

/// The first run with Claude, agy, opencode and Codex found and Gemini not: five agent rows, Gemini's with its npm
/// install line and Copy.
fn welcome_agents() {
    use crate::agent_detect::Found;
    use crate::welcome_items::Origin;
    use gpui::{px, size};
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    let dims = size(px(960.0), px(600.0));
    for &(slug, name) in shot_themes() {
        let theme = shot_theme(name);
        let slot: Slot = Rc::new(RefCell::new(None));
        let over = Rc::new(Cell::new(0));
        let build = welcome_build(
            theme,
            fuxx_agent::presets::builtins(),
            false,
            slot.clone(),
            over.clone(),
        );
        let n = format!("welcome-agents-{slug}");
        let act = move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
            let ws = slotted(&slot);
            open_welcome_on(cx, window, &ws, Origin::FirstRun { over: over.get() });
            let mut found = vec![Found::Yes; 4];
            found.push(Found::No);
            welcome_found(cx, window, &ws, found);
            let texts = welcome_state(cx, &ws).1;
            for want in ["claude", "agy", "opencode", "codex", "gemini"] {
                assert!(texts.iter().any(|t| t == want), "{n}: {want}: {texts:?}");
            }
            let gemini = fuxx_agent::presets::install_command("gemini").expect("gemini's command");
            assert!(texts.iter().any(|t| t == gemini), "{n}: {texts:?}");
            slot.borrow_mut().take();
        };
        let shot = render_with(&theme, dims, build, act);
        save_shot("welcome-agents", slug, &shot);
    }
}
