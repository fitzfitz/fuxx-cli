//! The ports popover (M11bc, redrawn in M11bo), over `status_spaces`' made-up Mac.

use super::status_bar::{NARROW, narrow_bar_workspace};
use super::status_spaces::{Shown, popover_scene, spaces_workspace};
use super::*;
use crate::status_bar::popover::Fold;
use crate::status_bar::ports_rows::{PortRow, StopOffer};
use fuxx_term::resources::Owner;
use std::time::{Duration, Instant};

/// This file, as `file!()` gives it (repo-relative under cargo): `registry::AREAS` pairs it with
/// `SCENES`, so `--changed` runs these scenes when this file changes.
pub(super) const FILE: &str = file!();

const SOURCES: &[&str] = &[
    "crates/fuxx/src/ui_shots/status_spaces.rs",
    "crates/fuxx/src/status_bar/",
    "crates/fuxx-ui/src/components/overlay_panel.rs",
    "crates/fuxx-ui/src/components/fold_group.rs",
];

/// This area's scenes (`registry.rs` runs them in its `ORDER`).
pub(super) const SCENES: &[Scene] = &[
    Scene {
        name: "ports",
        run: as_it_opens,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: SOURCES,
    },
    Scene {
        name: "ports-empty",
        run: none_listening,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: SOURCES,
    },
    Scene {
        name: "ports-folded",
        run: a_title_folded,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: SOURCES,
    },
    Scene {
        name: "ports-stopping",
        run: stopping,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: SOURCES,
    },
    Scene {
        name: "ports-count",
        run: ports_count,
        themes: Themes::One,
        serial: false,
        kind: Kind::Visual,
        sources: SOURCES,
    },
    Scene {
        name: "ports-open",
        run: ports_open,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: SOURCES,
    },
];

/// Five ports: two of `my-app`'s, two of `fuxx-cli`'s (the second an agent's own helper: no Stop), and one of fuxx's own.
fn rows(shown: &Shown) -> Vec<PortRow> {
    let row = |port, pid, label: &str, owner, stop| PortRow {
        port,
        pid,
        started: u64::from(pid),
        label: label.into(),
        owner,
        stop,
    };
    let of = |space: usize, tab: usize| Owner::Tab(shown.tabs[space][tab]);
    let helper = StopOffer::Helper("claude".into());
    vec![
        row(3000, 901, "next dev", of(0, 1), StopOffer::Yes),
        row(5173, 902, "vite", of(0, 0), StopOffer::Yes),
        row(8080, 903, "python http.server", of(1, 1), StopOffer::Yes),
        row(9222, 904, "chrome-devtools-mcp", of(1, 1), helper),
        row(61034, 905, "fuxx", Owner::Fuxx, StopOffer::Root),
    ]
}

fn listening(ws: &mut Workspace, shown: &Shown) {
    ws.ports.set_for_shots(rows(shown), Vec::new());
}

/// Panics unless the item opens and closes it (a click, a second click), Esc closes it, a press elsewhere closes it, and
/// opening it closes the resources popover.
fn as_it_opens() {
    popover_scene(
        "ports",
        1.0,
        Workspace::toggle_ports,
        listening,
        |cx, window, ws| {
            let n = "ports";
            let none = gpui::Modifiers::none();
            let open = |cx: &mut VisualTestAppContext| cx.read(|cx| ws.read(cx).ports.open());
            let item = cx.read(|cx| ws.read(cx).ports.chip_at.get());
            let item = item.expect("the item was drawn").center();
            let click = |cx: &mut VisualTestAppContext, at| {
                cx.simulate_click(window, at, none);
                cx.run_until_parked();
            };
            assert!(open(cx), "{n}: open");
            click(cx, item);
            assert!(!open(cx), "{n}: a click on the item closes it");
            // The resources popover open first: the item's click closes it.
            cx.update(|cx| ws.update(cx, |ws, _| ws.resources.set_open(true)));
            click(cx, item);
            assert!(open(cx), "{n}: a second click opens it");
            let resources = cx.read(|cx| ws.read(cx).resources.open());
            assert!(!resources, "{n}: one popover at a time");
            cx.simulate_keystrokes(window, "escape");
            cx.run_until_parked();
            assert!(!open(cx), "{n}: Esc closes it");
            click(cx, item);
            click(cx, point(px(700.0), px(200.0)));
            assert!(!open(cx), "{n}: a press elsewhere closes it");
            click(cx, item);
            assert!(open(cx), "{n}: open again for the shot");
            cx.simulate_mouse_move(window, point(px(700.0), px(200.0)), None, none);
            cx.run_until_parked();
        },
    );
}

/// The popover open when its last port goes (Stop on it, the next read). Panics unless it stays open over its item, now
/// `0 ports`.
fn none_listening() {
    popover_scene(
        "ports-empty",
        1.0,
        Workspace::toggle_ports,
        listening,
        |cx, window, ws| {
            let n = "ports-empty";
            cx.update(|cx| {
                ws.update(cx, |ws, cx| {
                    ws.ports.take(Vec::new());
                    ws.ports.chip_at.set(None);
                    cx.notify();
                })
            });
            let _ = frame_fresh(cx, window);
            let (open, at) = cx.read(|cx| {
                let ports = &ws.read(cx).ports;
                (ports.open(), ports.chip_at.get())
            });
            assert!(open, "{n}: still open");
            assert!(at.is_some(), "{n}: its item still drawn");
        },
    );
}

fn a_title_folded() {
    popover_scene(
        "ports-folded",
        1.0,
        Workspace::toggle_ports,
        |ws, shown| {
            listening(ws, shown);
            ws.ports.folds.toggle(Fold::Workspace(shown.spaces[1]));
        },
        |_, _, _| (),
    );
}

/// 3000 stopped just now, 5173 six seconds ago and still listening: `Stopping…`, `Force Stop`.
fn stopping() {
    popover_scene(
        "ports-stopping",
        1.0,
        Workspace::toggle_ports,
        |ws, shown| {
            let now = Instant::now();
            let earlier = now.checked_sub(Duration::from_secs(6)).unwrap_or(now);
            let stopped = vec![(3000, now), (5173, earlier)];
            ws.ports.set_for_shots(rows(shown), stopped);
        },
        |_, _, _| (),
    );
}

/// The window short of room for `3 ports` (`narrow_bar_workspace` and an update): the icon and `3` alone. Panics unless the
/// item is exactly that wide.
fn ports_count() {
    use crate::status_bar::{LEFT_GAP, LEFT_ICON, text_width};
    use gpui::FontWeight;
    use std::cell::RefCell;
    use std::rc::Rc;

    let dims = size(px(NARROW), px(480.0));
    let n = "ports-count";
    let (slug, name) = shot_themes()[0];
    let theme = shot_theme(name);
    let slot: Slot = Rc::new(RefCell::new(None));
    let keep = slot.clone();
    let build = move |window: &mut Window, cx: &mut App| -> AnyView {
        install_sidebar_shot(theme, cx);
        cx.set_global(crate::updater::Updates {
            state: crate::updater::UpdateState::Available(shot_release()),
        });
        let ws = cx.new(|cx| narrow_bar_workspace(window, cx));
        *keep.borrow_mut() = Some(ws.clone());
        ws.into()
    };
    let act = move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
        let ws = slotted(&slot);
        let _ = frame_fresh(cx, window);
        let item = cx.read(|cx| ws.read(cx).ports.chip_at.get());
        let wide = f32::from(item.expect("the item was drawn").size.width);
        let number = cx
            .update_window(window, |_, window, _| {
                text_width("3", FontWeight::NORMAL, true, window)
            })
            .expect("measure");
        let want = LEFT_ICON + LEFT_GAP + number;
        assert!((wide - want).abs() <= 1.0, "{n}: {wide} wide, not {want}");
        slot.borrow_mut().take();
    };
    let shot = render_with(&theme, dims, build, act);
    save_shot("ports-count", slug, &shot);
}

/// Open on `my-app`'s 3000: a browser tab at `http://localhost:3000` in its workspace,
/// shown and focused, and the popover closed.
fn ports_open() {
    let n = "ports-open";
    let (mut cx, window, ws) = super::chrome_parts::chrome_window(|ws, window, cx| {
        let (mut spaces, shown) = spaces_workspace(1.0, window, cx);
        listening(&mut spaces, &shown);
        *ws = spaces;
        ws.ports.set_open(true);
    });
    cx.update_window(window, |_, window, cx| {
        ws.update(cx, |ws, cx| {
            let from = ws.ports.rows().expect("rows")[0].owner;
            assert!(matches!(from, Owner::Tab(_)), "{n}: a tab's");
            ws.open_port_for(3000, from, window, cx);
        })
    })
    .expect("open the port");
    cx.run_until_parked();
    let (urls, focused, open) = cx.read(|cx| {
        let ws = ws.read(cx);
        let ws_id = ws.model.focused_workspace().expect("a workspace");
        let urls: Vec<Option<String>> = (ws.model.tabs_of(ws_id).into_iter())
            .filter_map(|t| {
                Some(
                    fuxx_browser_ui::tab::browser_of(ws.model.tab(t)?.data.as_ref())?
                        .url
                        .clone(),
                )
            })
            .collect();
        let focused = (ws.model.focused_tab())
            .and_then(|t| ws.model.tab(t))
            .map(|t| fuxx_browser_ui::tab::is_browser(t.data.as_ref()));
        (urls, focused, ws.ports.open())
    });
    assert_eq!(
        urls,
        [Some("http://localhost:3000".to_string())],
        "{n}: one browser tab, at the port"
    );
    assert_eq!(focused, Some(true), "{n}: shown and focused");
    assert!(!open, "{n}: the popover closed");
}
