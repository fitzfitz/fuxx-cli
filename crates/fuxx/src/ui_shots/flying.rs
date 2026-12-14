//! M11bh's scenes (Flying fuxx): `/flying-fuxx` in the fuxx section of every agent tab's `/` list, and a remote tab's
//! ✈ in its tab and its workspace's sidebar row. (Settings → Remote is the `preferences` scene's Remote page.)

use super::agent_box::{box_scene, example_start, slash_catalog, slash_rows_of, type_in_box};
use super::chrome::{elsewhere_window, index_of, on_ws};
use super::shared_commands::{fuxx_section, is_fuxx_heading, names};
use super::{Kind, Scene, Seen, Steps, Themes, frame_fresh};
use crate::agent_catalog::Lookup;
use crate::workspace::Workspace;
use fuxx_agent::providers::claude::CLAUDE;
use std::time::Instant;

pub(super) const FILE: &str = file!();

pub(super) const SCENES: &[Scene] = &[
    Scene {
        name: "agent-slash-flying",
        run: agent_slash_flying,
        themes: Themes::One,
        serial: false,
        kind: Kind::Visual,
        sources: &[
            "crates/fuxx/src/shared_commands/mod.rs",
            "crates/fuxx/src/shared_commands/menu.rs",
            "crates/fuxx/src/agent_tab/shared/mod.rs",
        ],
    },
    Scene {
        name: "chrome-flying-marks",
        run: chrome_flying_marks,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: &[
            "crates/fuxx/src/workspace_flying.rs",
            "crates/fuxx/src/sidebar.rs",
            "crates/fuxx/src/tab_bar.rs",
        ],
    },
];

/// M11bh: `/fl` finds `/flying-fuxx` in the fuxx section.
pub(super) fn agent_slash_flying() {
    let commands = slash_catalog().commands;
    let lookup = Lookup::Ready(slash_catalog());
    box_scene(
        "agent-slash-flying",
        &CLAUDE,
        example_start(),
        lookup,
        move |n, cx, window, tab| {
            type_in_box(cx, window, "/fl");
            let rows = slash_rows_of(cx, tab);
            assert!(rows.first().is_some_and(is_fuxx_heading), "{n}: fuxx first");
            let shown = fuxx_section(&rows);
            assert_eq!(
                shown,
                ["/flying-fuxx"],
                "{n}: {:?}",
                names(cx, tab, &commands)
            );
            let _ = frame_fresh(cx, window);
        },
    );
}

/// M11bh: an agent tab reached from Telegram shows a ✈ after its title; its workspace's row one too.
pub(super) fn chrome_flying_marks() {
    let n = "chrome-flying-marks";
    let (mut cx, window, ws) = elsewhere_window();
    let ws = &ws;
    let mut steps = Steps::new(n, &mut cx, window, ws);
    let api = index_of(&cx, ws, "api");
    let api_id = cx.read(|cx| ws.read(cx).sessions.items()[api].id);
    steps.step(
        &mut cx,
        window,
        "an agent tab beside api",
        Seen::Changes,
        |cx| {
            on_ws(cx, window, ws, |ws, window, cx| {
                ws.agent_beside(api_id, "claude", window, cx)
            })
        },
    );
    let (tab, view) = cx
        .read(|cx| ws.read(cx).focused_agent_tab())
        .expect("the agent tab");
    steps.step(
        &mut cx,
        window,
        "it is reached from Telegram",
        Seen::Changes,
        |cx| {
            on_ws(cx, window, ws, |ws, _, cx| {
                let watch = cx.observe_release(&view, |_: &mut Workspace, _, _| {});
                ws.flying.insert(tab, watch);
                cx.notify();
            })
        },
    );
    cx.read(|cx| {
        let ws = ws.read(cx);
        let pane = ws
            .model
            .locate(tab)
            .and_then(|(_, pane)| ws.model.pane(pane))
            .expect("placed");
        let bar = ws.pane_bar_tabs(pane, Instant::now());
        assert!(
            bar.iter().any(|t| t.tab == tab && t.flying),
            "{n}: its tab flies"
        );
    });
    steps.done();
}
