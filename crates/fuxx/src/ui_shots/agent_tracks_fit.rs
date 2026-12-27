//! A long run of commands in a step's tracks (your report, 2026-12-11): the Commands track keeps to its card at any
//! width tracks are drawn at ("+N earlier" holds the rest), and a column's tooltip reads the call's own words.

use std::time::Duration;

use gpui::Modifiers;
use serde_json::json;

use super::agent_activity::{Turn, give, part, shoot, tracks};
use super::{Kind, Scene, Themes, frame_fresh, keep_shot};
use fuxx_ui::theme::tokens::chat;

pub(super) const FILE: &str = file!();

const SOURCES: &[&str] = &[
    "crates/fuxx/src/agent_tab/tracks.rs",
    "crates/fuxx/src/agent_steps.rs",
    "crates/fuxx/src/agent_step_words.rs",
    "crates/fuxx-agent/src/agent_activity.rs",
    "crates/fuxx/src/agent_tab/rows.rs",
    "crates/fuxx/src/sidebar_toggle.rs",
    "crates/fuxx-agent/src/providers/claude/activity.rs",
];

pub(super) const SCENES: &[Scene] = &[Scene {
    name: "agent-tracks-commands-fit",
    run: agent_tracks_commands_fit,
    themes: Themes::Both,
    serial: false,
    kind: Kind::State,
    sources: SOURCES,
}];

/// Main's turn as in your picture: two steps folded under "Working for …", then 44 commands, the last still running.
fn turn() -> Turn {
    let mut turn = Turn::new()
        .say("First the folder.")
        .call(
            "Bash",
            json!({"command": "ls", "description": "List files"}),
            Some(("a", false)),
        )
        .call(
            "Bash",
            json!({"command": "pwd", "description": "Show the folder"}),
            Some(("/", false)),
        )
        .say("Looking through the transcripts.");
    for i in 0..44 {
        let command =
            format!("G=~/.gemini/antigravity; f=$G/conversations/{i}.pb; ls -la \"$f\" | head -5");
        turn = turn.call(
            "Bash",
            json!({"command": command, "description": format!("List transcript {i}")}),
            (i < 43).then_some(("ok", false)),
        );
    }
    turn
}

/// The step's 44 columns in a window just wide enough for tracks (fewer shown, all inside the card) and a wide one
/// (the latest 24, as before); hovering the latest names it by its description.
fn agent_tracks_commands_fit() {
    for (width, earlier) in [(640.0, None), (1100.0, Some(20))] {
        shoot(
            &format!("agent-tracks-commands-fit-{width}"),
            (width, 640.0),
            move |n, cx, window, tab, _| {
                super::agent::feed(cx, tab, |t, cx| t.send("List the transcripts".into(), cx));
                give(cx, tab, turn().events());
                let _ = frame_fresh(cx, window);
                let _ = frame_fresh(cx, window);
                assert_eq!(tracks(cx, tab).len(), 1, "{n}: one step's tracks");
                let group = part(cx, tab, n, "tracks-group");
                let last = part(cx, tab, n, "tracks-last-col");
                assert!(
                    last.right() <= group.right() - gpui::px(chat::TOOL_PAD_X),
                    "{n}: the latest column keeps inside the card: {last:?} in {group:?}"
                );
                let shown = cx
                    .read(|cx| tab.read(cx).shot_shown_columns())
                    .expect("columns shown");
                match earlier {
                    Some(earlier) => assert_eq!(shown, earlier..44, "{n}: the latest 24"),
                    None => assert!(
                        shown.len() < 24 && shown.end == 44,
                        "{n}: fewer fit: {shown:?}"
                    ),
                }
                keep_shot(&format!("{n}-step"), &frame_fresh(cx, window));
                if let Ok(mut tip) = fuxx_ui::components::tip::SHOWN_TIP.lock() {
                    *tip = None;
                }
                cx.simulate_mouse_move(window, last.center(), None, Modifiers::none());
                cx.advance_clock(Duration::from_secs(1));
                let _ = frame_fresh(cx, window);
                let tip = fuxx_ui::components::tip::SHOWN_TIP
                    .lock()
                    .ok()
                    .and_then(|t| t.clone());
                assert_eq!(
                    tip.as_deref(),
                    Some("#44 · List transcript 43"),
                    "{n}: its own words"
                );
            },
        );
    }
}
