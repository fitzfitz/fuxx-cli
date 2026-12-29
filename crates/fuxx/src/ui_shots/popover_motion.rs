//! The status bar's popovers under the keyboard, and what moves in them (M11bo), over `status_spaces`' made-up Mac.

use super::chrome::settle_frames;
use super::chrome_parts::chrome_window;
use super::resources::reopen;
use super::status_spaces::{popover_scene, spaces_workspace};
use super::status_traffic::{MOVES, read_into};
use super::*;
use crate::status_bar::network_state::View;
use crate::status_bar::popover::{Fold, Sort, Spot};

/// This file, as `file!()` gives it (repo-relative under cargo): `registry::AREAS` pairs it with
/// `SCENES`, so `--changed` runs these scenes when this file changes.
pub(super) const FILE: &str = file!();

const SOURCES: &[&str] = &[
    "crates/fuxx/src/ui_shots/status_spaces.rs",
    "crates/fuxx/src/ui_shots/status_traffic.rs",
    "crates/fuxx/src/status_bar/",
    "crates/fuxx-ui/src/components/overlay_panel.rs",
    "crates/fuxx-ui/src/components/fold_group.rs",
];

/// This area's scenes (`registry.rs` runs them in its `ORDER`).
pub(super) const SCENES: &[Scene] = &[
    Scene {
        name: "resources-keys",
        run: by_keyboard,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: SOURCES,
    },
    Scene {
        name: "resources-rest",
        run: at_rest,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: SOURCES,
    },
];

/// The cursor on the first tab: its row as if pointed at. Panics unless the arrows walk the gauges and the rows, ↩ does what
/// a click does, the list's end comes into view, nothing typed reaches the tab behind, and Esc gives the keyboard back.
fn by_keyboard() {
    popover_scene(
        "resources-keys",
        1.0,
        Workspace::toggle_resources,
        |_, _| (),
        |cx, window, ws| {
            let n = "resources-keys";
            let press = |cx: &mut VisualTestAppContext, keys: &str| {
                cx.simulate_keystrokes(window, keys);
                cx.run_until_parked();
            };
            let cursor =
                |cx: &mut VisualTestAppContext| cx.read(|cx| ws.read(cx).resources.keys.cursor());
            let (space, tab) = cx.read(|cx| {
                let tree = ws.read(cx).resources_tree().expect("the rows");
                (tree.groups.spaces[0].id, tree.groups.spaces[0].tabs[0].id)
            });
            // Opened as the window was made, it lost the keyboard to the tab made after it.
            reopen(cx, window, ws);
            reopen(cx, window, ws);
            assert_eq!(cursor(cx), None, "{n}: no cursor until a key");
            let tab_has_it = |cx: &mut VisualTestAppContext| {
                cx.update_window(window, |_, window, cx| {
                    let item = ws.read(cx).focused_item_view().expect("a tab");
                    item.focus_handle(cx).is_focused(window)
                })
                .expect("the window")
            };
            assert!(!tab_has_it(cx), "{n}: the popover has the keyboard");
            press(cx, "down right enter");
            assert_eq!(cursor(cx), Some(Spot::Sort(Sort::Second)), "{n}");
            let sort = cx.read(|cx| ws.read(cx).resources.sort);
            assert_eq!(sort, Sort::Second, "{n}: enter on a gauge");
            press(cx, "left enter");
            for _ in 0..30 {
                press(cx, "down");
            }
            assert_eq!(cursor(cx), Some(Spot::Fold(Fold::Fuxx)), "{n}: the end");
            let _ = frame_fresh(cx, window);
            let scrolled = cx.read(|cx| ws.read(cx).resources.keys.scrolled());
            assert!(scrolled, "{n}: the end came into view");
            for _ in 0..30 {
                press(cx, "up");
            }
            press(cx, "down down");
            let title = Spot::Fold(Fold::Workspace(space));
            assert_eq!(cursor(cx), Some(title), "{n}: the first title");
            press(cx, "down enter");
            let open = |cx: &mut VisualTestAppContext| {
                cx.read(|cx| ws.read(cx).resources.folds.is_open(Fold::Tab(tab)))
            };
            assert!(open(cx), "{n}: enter opens a tab");
            press(cx, "left");
            assert!(!open(cx), "{n}: left folds it");
            press(cx, "escape");
            let shown = |cx: &mut VisualTestAppContext| cx.read(|cx| ws.read(cx).resources.open());
            assert!(!shown(cx), "{n}: Esc closes it");
            assert!(tab_has_it(cx), "{n}: and the tab has the keyboard again");
            press(cx, "down");
            assert_eq!(cursor(cx), Some(Spot::Fold(Fold::Tab(tab))), "{n}: closed");
            let toggle = |cx: &mut VisualTestAppContext| {
                reopen(cx, window, ws);
                let _ = frame_fresh(cx, window);
            };
            toggle(cx);
            assert_eq!(cursor(cx), None, "{n}: it opens without one");
            press(cx, "down down down down cmd-enter");
            let focused = cx.read(|cx| ws.read(cx).model.focused_tab());
            assert_eq!(focused, Some(tab), "{n}: cmd-enter goes to the tab");
            assert!(!shown(cx), "{n}: and closes it");
            // Over a rename box: it ends, and doesn't send the keyboard to the tab behind.
            cx.update_window(window, |_, window, cx| {
                ws.update(cx, |ws, cx| ws.start_rename(space, window, cx));
            })
            .expect("the window");
            let _ = frame_fresh(cx, window);
            toggle(cx);
            cx.run_until_parked();
            // (Off screen the window is never active, so the box hears of no lost focus here.)
            let boxed = cx.read(|cx| ws.read(cx).overlay.is_open());
            assert!(!boxed, "{n}: the box is closed first");
            assert!(shown(cx) && !tab_has_it(cx), "{n}: opened over a box");
            let covered = cx.read(|cx| ws.read(cx).overlays(cx).open);
            assert!(covered, "{n}: a web page would hide for it");
            press(cx, "down down down down");
        },
    );
}

/// Frames are asked for only while something moves: the cells' rise as the popover opens, the bars' glide to a new read.
/// None once they are done, none for a closed popover, none at all with `animations` off.
fn at_rest() {
    let n = "resources-rest";
    let shown = std::rc::Rc::new(std::cell::RefCell::new(None));
    let keep = shown.clone();
    let (mut cx, window, ws) = chrome_window(move |ws, window, cx| {
        let made = spaces_workspace(1.0, window, cx);
        *ws = made.0;
        *keep.borrow_mut() = Some(made.1);
    });
    let shown = shown.borrow_mut().take().expect("the made-up Mac");
    let cx = &mut cx;
    let toggle = |cx: &mut VisualTestAppContext| {
        reopen(cx, window, &ws);
        cx.run_until_parked();
    };
    let read = |cx: &mut VisualTestAppContext| {
        cx.update(|cx| {
            ws.update(cx, |ws, cx| {
                read_into(ws, &shown, MOVES, false);
                ws.redraw_resources(cx);
            })
        });
        cx.run_until_parked();
    };
    let view = |cx: &mut VisualTestAppContext, view: View| {
        cx.update(|cx| {
            ws.update(cx, |ws, cx| {
                ws.show_view(view);
                cx.notify();
            })
        });
        cx.run_until_parked();
    };
    // Whether the window as it is now asks for another frame.
    let moves = |cx: &mut VisualTestAppContext| {
        draw(cx, window);
        next_frame(cx, window)
    };
    with_motion(cx);
    settle_frames(cx, window);
    assert!(!moves(cx), "{n}: closed");
    toggle(cx);
    assert!(moves(cx), "{n}: the cells rise");
    settle_frames(cx, window);
    assert!(!moves(cx), "{n}: open, and at rest");
    cx.update(|cx| ws.update(cx, |ws, cx| ws.redraw_resources(cx)));
    assert!(!moves(cx), "{n}: a read moves no cell");
    view(cx, View::Network);
    assert!(!moves(cx), "{n}: nor does the other view");
    read(cx);
    assert!(moves(cx), "{n}: the bars glide");
    settle_frames(cx, window);
    assert!(!moves(cx), "{n}: and stand");
    toggle(cx);
    read(cx);
    assert!(!moves(cx), "{n}: closed again, a read moves nothing");
    // What `animations` off comes to (`reduce_motion::watch`, which no scene runs).
    cx.update(|cx| cx.set_reduce_motion(true));
    settle_frames(cx, window);
    view(cx, View::Resources);
    toggle(cx);
    assert!(!moves(cx), "{n}: animations off, as it opens");
    view(cx, View::Network);
    read(cx);
    assert!(!moves(cx), "{n}: animations off, a read");
    // A tab that ends under it (its program did, a script closed it) takes neither the popover nor the keyboard away.
    view(cx, View::Resources);
    let on = Spot::Fold(Fold::Tab(shown.tabs[0][1]));
    for _ in 0..30 {
        if cx.read(|cx| ws.read(cx).resources.keys.cursor()) != Some(on) {
            cx.simulate_keystrokes(window, "down");
        }
    }
    cx.update_window(window, |_, window, cx| {
        ws.update(cx, |ws, cx| ws.close_item_tab(shown.tabs[0][1], window, cx));
    })
    .expect("the window");
    cx.run_until_parked();
    draw(cx, window);
    let (open, cursor) = cx.read(|cx| {
        let resources = &ws.read(cx).resources;
        (resources.open(), resources.keys.cursor())
    });
    assert!(open, "{n}: a tab closed, the popover stays");
    assert!(
        cursor.is_some_and(|c| c != on),
        "{n}: on the next row: {cursor:?}"
    );
    cx.simulate_keystrokes(window, "down");
    let moved = cx.read(|cx| ws.read(cx).resources.keys.cursor());
    assert_ne!(moved, cursor, "{n}: and still has the keyboard");
    println!("ui-shots: {n}: at rest");
}
