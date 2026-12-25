//! The ports popover (M11bc), over `bar_workspace`.

use super::status_bar::{FUXX, bar_workspace, narrow_bar_workspace};
use super::*;
use crate::terminal_layout::TerminalLayout;

/// This file, as `file!()` gives it (repo-relative under cargo): `registry::AREAS` pairs it with
/// `SCENES`, so `--changed` runs these scenes when this file changes.
pub(super) const FILE: &str = file!();

/// The sources both scenes draw from.
const SOURCES: &[&str] = &[
    "crates/fuxx/src/status_bar/mod.rs",
    "crates/fuxx/src/status_bar/ports_popover.rs",
    "crates/fuxx/src/status_bar/ports_rows.rs",
    "crates/fuxx/src/status_bar/ports_state.rs",
    "crates/fuxx/src/status_bar/resources_popover.rs",
    "crates/fuxx-ui/src/components/overlay_panel.rs",
];

/// This area's scenes (`registry.rs` runs them in its `ORDER`).
pub(super) const SCENES: &[Scene] = &[
    Scene {
        name: "ports",
        run: ports_scenes,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: SOURCES,
    },
    Scene {
        name: "ports-empty",
        run: ports_empty,
        themes: Themes::One,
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

/// The five rows the popover shows: claude's dev server (Stop), agent's server stopped a moment
/// ago (`Stopping…`), claude's MCP server (an agent's helper: no Stop), agent's server stopped
/// 6 s ago and still listening (`Force Stop`), and fuxx's own (no link, no Stop).
fn rows(
    claude: fuxx_workspace::model::TabId,
    agent: fuxx_workspace::model::TabId,
) -> Vec<crate::status_bar::ports_rows::PortRow> {
    use crate::status_bar::ports_rows::{PortRow, StopOffer};
    use fuxx_term::resources::Owner;
    let row = |port, pid, label: &str, owner, stop| PortRow {
        port,
        pid,
        started: u64::from(pid),
        label: label.into(),
        owner,
        stop,
    };
    let (claude, agent) = (Owner::Tab(claude), Owner::Tab(agent));
    vec![
        row(3000, 901, "node next", claude, StopOffer::Yes),
        row(5173, 902, "node vite", agent, StopOffer::Yes),
        row(
            7777,
            903,
            "python3 mcp_server",
            claude,
            StopOffer::Helper("claude".into()),
        ),
        row(8080, 904, "node server", agent, StopOffer::Yes),
        row(9229, 905, "fuxx", Owner::Fuxx, StopOffer::Root),
    ]
}

/// `bar_workspace` with `rows`' five ports, `:5173` stopped just now and `:8080` 6 s ago.
fn ports_workspace(window: &mut Window, cx: &mut Context<Workspace>) -> Workspace {
    use fuxx_ui::theme::tokens::size::SIDEBAR_DEFAULT_WIDTH;
    use std::time::{Duration, Instant};
    let mut ws = bar_workspace(0, SIDEBAR_DEFAULT_WIDTH, (FUXX, "main"), &[], window, cx);
    let tab_of = |ws: &Workspace, i: usize| {
        let id = ws.sessions.items()[i].id;
        ws.model.terminal_tab(id).expect("a terminal's tab")
    };
    let (claude, agent) = (tab_of(&ws, 0), tab_of(&ws, 1));
    let now = Instant::now();
    let earlier = now.checked_sub(Duration::from_secs(6)).unwrap_or(now);
    ws.ports
        .set_for_shots(rows(claude, agent), vec![(5173, now), (8080, earlier)]);
    ws
}

/// The popover open over five ports, in both themes. Panics unless the chip opens and closes it
/// (a click, a second click), Esc closes it, a press elsewhere closes it, opening it closes the
/// resources popover, and the panel is drawn above the bar, its right end at the chip's.
fn ports_scenes() {
    use gpui::Modifiers;
    use std::cell::RefCell;
    use std::rc::Rc;

    let dims = size(px(1000.0), px(640.0));
    let (w, h) = (f32::from(dims.width), f32::from(dims.height));
    for &(slug, name) in shot_themes() {
        let theme = shot_theme(name);
        let ui = theme.ui();
        let n = format!("ports-{slug}");
        let slot: Slot = Rc::new(RefCell::new(None));
        let keep = slot.clone();
        let build = move |window: &mut Window, cx: &mut App| -> AnyView {
            install_shot(theme, sidebar_appearance(cx), cx);
            let ws = cx.new(|cx| ports_workspace(window, cx));
            *keep.borrow_mut() = Some(ws.clone());
            ws.into()
        };
        let act = {
            let n = n.clone();
            move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
                let ws = slotted(&slot);
                let open = |cx: &mut VisualTestAppContext| cx.read(|cx| ws.read(cx).ports.open());
                let _ = frame_fresh(cx, window);
                let chip = cx
                    .read(|cx| ws.read(cx).ports.chip_at.get())
                    .expect("the chip was drawn");
                let click = |cx: &mut VisualTestAppContext, at| {
                    cx.simulate_click(window, at, Modifiers::none());
                    cx.run_until_parked();
                };
                // The resources popover open first: the chip's click closes it.
                cx.update(|cx| ws.update(cx, |ws, _| ws.resources.set_open(true)));
                click(cx, chip.center());
                assert!(open(cx), "{n}: a click on the chip opens it");
                let resources = cx.read(|cx| ws.read(cx).resources.open());
                assert!(!resources, "{n}: one popover at a time");
                click(cx, chip.center());
                assert!(!open(cx), "{n}: a second click closes it");
                click(cx, chip.center());
                cx.simulate_keystrokes(window, "escape");
                cx.run_until_parked();
                assert!(!open(cx), "{n}: Esc closes it");
                click(cx, chip.center());
                click(cx, point(px(w / 2.0), px(h / 3.0)));
                assert!(!open(cx), "{n}: a press elsewhere closes it");
                click(cx, chip.center());
                assert!(open(cx), "{n}: open again for the shot");
                slot.borrow_mut().take();
            }
        };
        let shot = render_with(&theme, dims, build, act);
        save_shot("ports", slug, &shot);
        assert!(
            panel_drawn(&shot, dims, ui),
            "{n}: the popover's panel above the chip"
        );
    }
}

/// Whether the popover's panel is drawn above the bar, its right end at the chip's (the bar's
/// right end, less `PAD`): its fill just inside that end.
fn panel_drawn(shot: &Shot, dims: Size<Pixels>, ui: fuxx_ui::theme::UiColors) -> bool {
    use crate::status_bar::{CHIP, PAD};
    use fuxx_ui::theme::tokens::size::STATUS_BAR;
    let (w, h) = (f32::from(dims.width), f32::from(dims.height));
    let x = w - PAD - 8.0;
    let top = h - STATUS_BAR - CHIP / 2.0;
    (40..200).any(|dy| near_by(pixel_at(shot, dims, x, top - dy as f32), ui.panel, 4))
}

/// The popover open when its last port goes (Stop on it, the next read): it stays open and
/// drawn, "No ports are listening.", over its chip, now `0 ports`. Panics unless the chip and
/// the panel are drawn.
fn ports_empty() {
    use std::cell::RefCell;
    use std::rc::Rc;

    let dims = size(px(1000.0), px(640.0));
    let n = "ports-empty";
    let (slug, name) = shot_themes()[0];
    let theme = shot_theme(name);
    let ui = theme.ui();
    let slot: Slot = Rc::new(RefCell::new(None));
    let keep = slot.clone();
    let build = move |window: &mut Window, cx: &mut App| -> AnyView {
        install_shot(theme, sidebar_appearance(cx), cx);
        let ws = cx.new(|cx| {
            let mut ws = ports_workspace(window, cx);
            ws.ports.set_open(true);
            ws
        });
        *keep.borrow_mut() = Some(ws.clone());
        ws.into()
    };
    let act = move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
        let ws = slotted(&slot);
        let _ = frame_fresh(cx, window);
        cx.update(|cx| {
            ws.update(cx, |ws, cx| {
                ws.ports.take(Vec::new());
                ws.ports.chip_at.set(None);
                cx.notify();
            })
        });
        let _ = frame_fresh(cx, window);
        let open = cx.read(|cx| ws.read(cx).ports.open());
        let chip = cx.read(|cx| ws.read(cx).ports.chip_at.get());
        assert!(open, "{n}: still open");
        assert!(
            chip.is_some(),
            "{n}: its chip still drawn (what it hangs from)"
        );
        slot.borrow_mut().take();
    };
    let shot = render_with(&theme, dims, build, act);
    save_shot("ports-empty", slug, &shot);
    assert!(
        panel_drawn(&shot, dims, ui),
        "{n}: the popover's panel drawn"
    );
}

/// The window short of room for `6 ports` (`narrow_bar_workspace` and an update, `COUNT_W` wide):
/// the chip shows its icon and `6` alone. Panics unless the chip is narrower than with `6 ports`.
fn ports_count() {
    use crate::status_bar::{CHIP_PAD, PORT_GAP, PORT_ICON, text_width};
    use gpui::FontWeight;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    /// Short of room for the chip's words, not for its count.
    const COUNT_W: f32 = 330.0;
    let dims = size(px(COUNT_W), px(480.0));
    let n = "ports-count";
    let (slug, name) = shot_themes()[0];
    let theme = shot_theme(name);
    let slot: Slot = Rc::new(RefCell::new(None));
    let keep = slot.clone();
    let build = move |window: &mut Window, cx: &mut App| -> AnyView {
        install_shot(theme, sidebar_appearance(cx), cx);
        cx.set_global(crate::updater::Updates {
            state: crate::updater::UpdateState::Available(shot_release()),
        });
        let ws = cx.new(|cx| narrow_bar_workspace(window, cx));
        *keep.borrow_mut() = Some(ws.clone());
        ws.into()
    };
    let got = Rc::new(Cell::new((0.0, 0.0)));
    let act = {
        let got = got.clone();
        move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
            let ws = slotted(&slot);
            let _ = frame_fresh(cx, window);
            let chip = cx
                .read(|cx| ws.read(cx).ports.chip_at.get())
                .expect("the chip was drawn");
            cx.update_window(window, |_, window, _| {
                let words = text_width("6 ports", FontWeight::NORMAL, true, window);
                got.set((f32::from(chip.size.width), words));
            })
            .expect("measure");
            slot.borrow_mut().take();
        }
    };
    let shot = render_with(&theme, dims, build, act);
    save_shot("ports-count", slug, &shot);
    let (chip, words) = got.get();
    println!("ui-shots: {n}: chip {chip} wide, `6 ports` {words}");
    let full = 2.0 * CHIP_PAD + PORT_ICON + PORT_GAP + words;
    assert!(
        chip < full - 10.0,
        "{n}: the count alone: {chip} wide, {full} with its words"
    );
}

/// Open on claude's `:3000`: a browser tab at `http://localhost:3000` in claude's workspace,
/// shown and focused, and the popover closed.
fn ports_open() {
    use fuxx_term::resources::Owner;

    let n = "ports-open";
    let (mut cx, window, ws) = super::chrome_parts::chrome_window(|ws, window, cx| {
        *ws = ports_workspace(window, cx);
        ws.ports.set_open(true);
    });
    cx.update_window(window, |_, window, cx| {
        ws.update(cx, |ws, cx| {
            let id = ws.sessions.items()[0].id;
            let claude = ws.model.terminal_tab(id).expect("claude's tab");
            ws.open_port_for(3000, Owner::Tab(claude), window, cx);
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
                    crate::browser_tab_item::browser_of(ws.model.tab(t)?.data.as_ref())?
                        .url
                        .clone(),
                )
            })
            .collect();
        let focused = (ws.model.focused_tab())
            .and_then(|t| ws.model.tab(t))
            .map(|t| crate::browser_tab_item::is_browser(t.data.as_ref()));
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
