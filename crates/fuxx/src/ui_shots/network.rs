//! The resources popover's Network view (M11bd, redrawn in M11bo), over `status_spaces`' made-up Mac.

use super::resources::{popover_left, popover_top, reopen};
use super::status_spaces::popover_scene;
use super::status_traffic::{CLOSED, MOVES, read_into};
use super::*;
use crate::status_bar::network_rows::net_tree;
use crate::status_bar::network_state::View;
use crate::status_bar::popover::{Fold, Sort};

/// This file, as `file!()` gives it (repo-relative under cargo): `registry::AREAS` pairs it with
/// `SCENES`, so `--changed` runs these scenes when this file changes.
pub(super) const FILE: &str = file!();

const SOURCES: &[&str] = &[
    "crates/fuxx/src/ui_shots/status_spaces.rs",
    "crates/fuxx/src/ui_shots/status_traffic.rs",
    "crates/fuxx/src/status_bar/",
    "crates/fuxx-ui/src/components/overlay_panel.rs",
    "crates/fuxx-ui/src/components/fold_group.rs",
    "crates/fuxx-term/src/network/",
    "crates/fuxx-workspace/src/status/",
];

const fn visual(name: &'static str, run: fn()) -> Scene {
    Scene {
        name,
        run,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: SOURCES,
    }
}

/// This area's scenes (`registry.rs` runs them in its `ORDER`).
pub(super) const SCENES: &[Scene] = &[
    visual("resources-network", as_it_opens),
    visual("resources-network-tab", a_tab_opened),
    visual("resources-network-folded", titles_folded),
    visual("resources-network-received", by_received),
    visual("resources-network-still", nothing_moving),
    visual("resources-network-empty", nothing_yet),
];

/// The popover in its Network view.
fn open_network(ws: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    ws.resources.network.view = View::Network;
    ws.toggle_resources(window, cx);
}

fn click(cx: &mut VisualTestAppContext, window: AnyWindowHandle, at: gpui::Point<Pixels>) {
    cx.simulate_mouse_move(window, at, None, gpui::Modifiers::none());
    cx.simulate_click(window, at, gpui::Modifiers::none());
    cx.run_until_parked();
}

fn pointer_away(cx: &mut VisualTestAppContext, window: AnyWindowHandle) {
    let away = point(px(700.0), px(200.0));
    cx.simulate_mouse_move(window, away, None, gpui::Modifiers::none());
    cx.run_until_parked();
}

/// Panics unless the header's words switch the views with the panel staying where it is, and a click on a gauge sorts by it.
fn as_it_opens() {
    popover_scene(
        "resources-network",
        1.0,
        open_network,
        |ws, shown| read_into(ws, shown, MOVES, false),
        |cx, window, ws| {
            let n = "resources-network";
            let view =
                |cx: &mut VisualTestAppContext| cx.read(|cx| ws.read(cx).resources.network.view);
            let top = popover_top(cx, window, ws);
            let x0 = popover_left(cx, window, ws);
            for (word, want) in [(0, View::Resources), (1, View::Network)] {
                let words = cx.read(|cx| ws.read(cx).resources.network.switch_at.get());
                click(cx, window, words[word].expect("the words").center());
                assert_eq!(view(cx), want, "{n}: the header's words");
                assert_eq!(popover_top(cx, window, ws), top, "{n}: nothing moves");
            }
            let sort =
                |cx: &mut VisualTestAppContext| cx.read(|cx| ws.read(cx).resources.network.sort);
            click(cx, window, point(px(x0 + 330.0), px(top + 80.0)));
            assert_eq!(sort(cx), Sort::Second, "{n}: the Received gauge");
            click(cx, window, point(px(x0 + 110.0), px(top + 80.0)));
            assert_eq!(sort(cx), Sort::First, "{n}: the Sent gauge");
            pointer_away(cx, window);
        },
    );
}

/// A tab opened to its hosts, the titles over it folded. Panics unless Go to tab goes there.
fn a_tab_opened() {
    popover_scene(
        "resources-network-tab",
        1.0,
        open_network,
        |ws, shown| {
            read_into(ws, shown, MOVES, false);
            let folds = &mut ws.resources.folds;
            folds.toggle(Fold::Workspace(shown.spaces[2]));
            folds.toggle(Fold::Workspace(shown.spaces[3]));
            folds.toggle(Fold::Tab(shown.tabs[0][1]));
        },
        |cx, window, ws| {
            let n = "resources-network-tab";
            // Under the header, the gauges, the heads and three titles, in the first row; left of the figures.
            let top = popover_top(cx, window, ws);
            let x0 = popover_left(cx, window, ws);
            let y = top + 38.0 + 106.0 + 3.0 + 18.0 + 3.0 * 38.0 + 22.0;
            let x = x0 + 440.0 - 7.0 - 10.0 - 124.0 - 10.0 - 12.0;
            click(cx, window, point(px(x), px(y)));
            let (went, open) = cx.read(|cx| {
                let ws = ws.read(cx);
                let first = net_tree(&ws.resources.network, &ws.model).groups;
                let to = first.spaces[2].tabs[0].id;
                (ws.model.focused_tab() == Some(to), ws.resources.open())
            });
            assert!(went, "{n}: it went to the tab");
            assert!(!open, "{n}: the popover closed");
            reopen(cx, window, ws);
            pointer_away(cx, window);
        },
    );
}

/// Every title folded, so the list's end shows: the quiet workspaces, what closed tabs moved, and fuxx opened.
fn titles_folded() {
    popover_scene(
        "resources-network-folded",
        1.0,
        open_network,
        |ws, shown| {
            let mut moves = MOVES.to_vec();
            moves.push(CLOSED);
            read_into(ws, shown, &moves, false);
            for space in &shown.spaces[..4] {
                ws.resources.folds.toggle(Fold::Workspace(*space));
            }
            ws.resources.folds.toggle(Fold::Fuxx);
        },
        |_, _, _| (),
    );
}

fn by_received() {
    popover_scene(
        "resources-network-received",
        1.0,
        open_network,
        |ws, shown| {
            read_into(ws, shown, MOVES, false);
            ws.resources.network.sort_by(Sort::Second);
        },
        |_, _, _| (),
    );
}

fn nothing_moving() {
    popover_scene(
        "resources-network-still",
        1.0,
        open_network,
        |ws, shown| read_into(ws, shown, MOVES, true),
        |_, _, _| (),
    );
}

fn nothing_yet() {
    popover_scene(
        "resources-network-empty",
        1.0,
        open_network,
        |_, _| (),
        |_, _, _| (),
    );
}
