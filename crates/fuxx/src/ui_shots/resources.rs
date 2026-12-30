//! The resources popover (M11bb, redrawn in M11bo), over `status_spaces`' made-up Mac.

use super::status_spaces::{Shown, popover_scene};
use super::*;
use crate::status_bar::popover::{Fold, Sort};

/// This file, as `file!()` gives it (repo-relative under cargo): `registry::AREAS` pairs it with
/// `SCENES`, so `--changed` runs these scenes when this file changes.
pub(super) const FILE: &str = file!();

const SOURCES: &[&str] = &[
    "crates/fuxx/src/ui_shots/status_spaces.rs",
    "crates/fuxx/src/status_bar/",
    "crates/fuxx-ui/src/components/overlay_panel.rs",
    "crates/fuxx-ui/src/components/fold_group.rs",
    "crates/fuxx-term/src/resources/tree.rs",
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
    visual("resources", as_it_opens),
    visual("resources-tab", a_tab_opened),
    visual("resources-folded", titles_folded),
    visual("resources-memory", by_memory),
    visual("resources-still", nothing_busy),
    visual("resources-pointed", pointed_at),
    Scene {
        name: "resources-redraw",
        run: resources_redraw,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: &[
            "crates/fuxx/src/status_bar/resources_watch.rs",
            "crates/fuxx/src/chrome_cache.rs",
        ],
    },
];

/// A read that changes the bar's words (or the open popover's rows) draws the status bar
/// again, and nothing else of the chrome: not the sidebar, the tab bars or the title.
fn resources_redraw() {
    use super::chrome_parts::chrome_window;
    use crate::chrome_cache::{self, Counted};

    let n = "resources-redraw";
    let (mut cx, window, ws) = chrome_window(|_, _, _| {});
    settle_frames(&mut cx, window);
    chrome_cache::reset();
    cx.update(|cx| ws.update(cx, |ws, cx| ws.redraw_resources(cx)));
    settle_frames(&mut cx, window);
    let bar = chrome_cache::get(Counted::StatusBar);
    let others = [Counted::Sidebar, Counted::TabBar, Counted::Title].map(chrome_cache::get);
    println!("ui-shots: {n}: status bar {bar}; sidebar, tab bars, title {others:?}");
    assert!(bar >= 1, "{n}: the status bar drawn again");
    assert_eq!(others, [0, 0, 0], "{n}: the rest of the chrome drawn again");
}

/// Panics unless the gauge closes and opens it, Esc closes it, and a click on a gauge sorts by it.
fn as_it_opens() {
    popover_scene(
        "resources",
        1.0,
        Workspace::toggle_resources,
        |_, _| (),
        |cx, window, ws| {
            let n = "resources";
            let open = |cx: &mut VisualTestAppContext| cx.read(|cx| ws.read(cx).resources.open());
            let click = |cx: &mut VisualTestAppContext, at| {
                cx.simulate_click(window, at, gpui::Modifiers::none());
                cx.run_until_parked();
            };
            let gauge = cx.read(|cx| ws.read(cx).resources.gauge_at.get());
            let gauge = gauge.expect("the gauge was drawn").center();
            assert!(open(cx), "{n}: open");
            click(cx, gauge);
            assert!(!open(cx), "{n}: a click on the gauge closes it");
            click(cx, gauge);
            assert!(open(cx), "{n}: a second click opens it");
            cx.simulate_keystrokes(window, "escape");
            cx.run_until_parked();
            assert!(!open(cx), "{n}: Esc closes it");
            click(cx, gauge);
            let sort = |cx: &mut VisualTestAppContext| cx.read(|cx| ws.read(cx).resources.sort);
            let top = popover_top(cx, window, ws);
            let x0 = popover_left(cx, window, ws);
            click(cx, point(px(x0 + 330.0), px(top + 80.0)));
            assert_eq!(sort(cx), Sort::Second, "{n}: the Memory gauge");
            click(cx, point(px(x0 + 110.0), px(top + 80.0)));
            assert_eq!(sort(cx), Sort::First, "{n}: the CPU gauge");
            cx.simulate_mouse_move(
                window,
                point(px(700.0), px(200.0)),
                None,
                gpui::Modifiers::none(),
            );
            cx.run_until_parked();
        },
    );
}

/// Where the popover's panel starts, from its header's words.
pub(super) fn popover_top(
    cx: &mut VisualTestAppContext,
    window: AnyWindowHandle,
    ws: &gpui::Entity<Workspace>,
) -> f32 {
    let _ = frame_fresh(cx, window);
    let words = cx.read(|cx| ws.read(cx).resources.network.switch_at.get());
    let words = words[0].expect("the header was drawn");
    f32::from(words.center().y) - crate::status_bar::POPOVER_HEADER / 2.0
}

/// Where the popover's panel starts from the left: at its gauge, or 8 pt inside the window.
pub(super) fn popover_left(
    cx: &mut VisualTestAppContext,
    window: AnyWindowHandle,
    ws: &gpui::Entity<Workspace>,
) -> f32 {
    let _ = frame_fresh(cx, window);
    let wide = cx
        .update_window(window, |_, window, _| window.viewport_size().width.as_f32())
        .expect("the window");
    let gauge = cx.read(|cx| ws.read(cx).resources.gauge_at.get());
    f32::from(gauge.expect("the gauge was drawn").left()).min(wide - 8.0 - 440.0)
}

/// The popover opened again, as its gauge does.
pub(super) fn reopen(
    cx: &mut VisualTestAppContext,
    window: AnyWindowHandle,
    ws: &gpui::Entity<Workspace>,
) {
    cx.update_window(window, |_, window, cx| {
        ws.update(cx, |ws, cx| ws.toggle_resources(window, cx));
    })
    .expect("the window");
}

fn a_tab_opened() {
    popover_scene(
        "resources-tab",
        1.0,
        Workspace::toggle_resources,
        |ws, shown| ws.resources.folds.toggle(Fold::Tab(shown.tabs[1][1])),
        |_, _, _| (),
    );
}

/// Two titles folded, a workspace's quiet tabs and the quiet workspaces opened.
fn titles_folded() {
    popover_scene(
        "resources-folded",
        1.0,
        Workspace::toggle_resources,
        |ws, shown| {
            for key in [
                Fold::Workspace(shown.spaces[0]),
                Fold::Workspace(shown.spaces[2]),
                Fold::QuietTabs(shown.spaces[1]),
                Fold::QuietWorkspaces,
            ] {
                ws.resources.folds.toggle(key);
            }
        },
        |_, _, _| (),
    );
}

fn by_memory() {
    popover_scene(
        "resources-memory",
        1.0,
        Workspace::toggle_resources,
        |ws, _| ws.resources.sort_by(Sort::Second),
        |_, _, _| (),
    );
}

/// Nothing busy, and three titles folded, so the list's end shows: the quiet workspaces' line and fuxx itself.
fn nothing_busy() {
    let folded = |ws: &mut Workspace, shown: &Shown| {
        for space in &shown.spaces[..3] {
            ws.resources.folds.toggle(Fold::Workspace(*space));
        }
    };
    popover_scene(
        "resources-still",
        0.045,
        Workspace::toggle_resources,
        folded,
        |_, _, _| (),
    );
}

/// The pointer on the first tab's row: Go to tab in its cells' place, the other workspaces dim in the gauges. Panics unless a
/// click on the row opens it, and one on the button goes to the tab.
fn pointed_at() {
    popover_scene(
        "resources-pointed",
        1.0,
        Workspace::toggle_resources,
        |_, _| (),
        |cx, window, ws| {
            let n = "resources-pointed";
            let none = gpui::Modifiers::none();
            // Under the header, the gauges, the list's edge and the first title.
            let row = |cx: &mut VisualTestAppContext| {
                popover_top(cx, window, ws) + 38.0 + 106.0 + 3.0 + 38.0 + 22.0
            };
            let (first, tab) = cx.read(|cx| {
                let ws = ws.read(cx);
                let tree = ws.resources_tree().expect("the rows");
                (tree.groups.spaces[0].id, tree.groups.spaces[0].tabs[0].id)
            });
            let x0 = popover_left(cx, window, ws);
            let at = point(px(x0 + 150.0), px(row(cx)));
            cx.simulate_mouse_move(window, at, None, none);
            cx.run_until_parked();
            let pointed = cx.read(|cx| ws.read(cx).resources.shades.pointed());
            let want = crate::status_bar::popover::Whose::Space(first);
            assert_eq!(pointed, Some(want), "{n}");
            let is_open = |cx: &mut VisualTestAppContext| {
                cx.read(|cx| ws.read(cx).resources.folds.is_open(Fold::Tab(tab)))
            };
            cx.simulate_click(window, at, none);
            cx.run_until_parked();
            assert!(is_open(cx), "{n}: a click on the row opens it");
            let y = row(cx);
            cx.simulate_click(window, point(px(x0 + 150.0), px(y)), none);
            cx.run_until_parked();
            assert!(!is_open(cx), "{n}: and folds it");
            // The button stands left of the figures (40 and 62 wide, 10 from the row's end).
            let go = point(
                px(x0 + 440.0 - 7.0 - 10.0 - 102.0 - 10.0 - 12.0),
                px(row(cx)),
            );
            cx.simulate_mouse_move(window, go, None, none);
            cx.simulate_click(window, go, none);
            cx.run_until_parked();
            let (focused, open) = cx.read(|cx| {
                let ws = ws.read(cx);
                (ws.model.focused_tab(), ws.resources.open())
            });
            assert_eq!(
                (focused, open),
                (Some(tab), false),
                "{n}: it went to the tab"
            );
            reopen(cx, window, ws);
            let y = row(cx);
            cx.simulate_mouse_move(window, point(px(x0 + 150.0), px(y)), None, none);
            cx.run_until_parked();
        },
    );
}
