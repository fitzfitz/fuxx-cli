//! The resources popover (M11bb), over `bar_workspace`.

use super::status_bar::{FUXX, bar_workspace};
use super::*;
use crate::terminal_layout::TerminalLayout;

/// This file, as `file!()` gives it (repo-relative under cargo): `registry::AREAS` pairs it with
/// `SCENES`, so `--changed` runs these scenes when this file changes.
pub(super) const FILE: &str = file!();

/// This area's scenes (`registry.rs` runs them in its `ORDER`).
pub(super) const SCENES: &[Scene] = &[
    Scene {
        name: "resources",
        run: resources_scenes,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: &[
            "crates/fuxx/src/status_bar/mod.rs",
            "crates/fuxx/src/status_bar/resources_popover.rs",
            "crates/fuxx/src/status_bar/resources_rows.rs",
            "crates/fuxx/src/status_bar/resources_state.rs",
            "crates/fuxx-ui/src/components/overlay_panel.rs",
            "crates/fuxx-term/src/resources/tree.rs",
        ],
    },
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

const MB: u64 = 1024 * 1024;

/// The popover's breakdown: fuxx itself (the app and its service), claude's terminal (claude, a
/// `cargo test` and its MCP server) and agent's (a shell). Shared with the Network view's scenes.
pub(super) fn shot_breakdown(
    claude: fuxx_workspace::model::TabId,
    agent: fuxx_workspace::model::TabId,
) -> fuxx_term::resources::Breakdown<fuxx_workspace::model::TabId> {
    use fuxx_term::resources::{Breakdown, Cost, Owner, OwnerCost, Row};
    let row = |pid: u32, name: &str, mb: u64, cpu: f32| Row {
        pid,
        name: name.into(),
        footprint: mb * MB,
        cpu,
    };
    let owner = |owner, rows: Vec<Row>| OwnerCost {
        owner,
        cost: Cost {
            footprint: rows.iter().map(|r| r.footprint).sum(),
            cpu: rows.iter().map(|r| r.cpu).sum(),
        },
        rows,
    };
    let owners = vec![
        owner(
            Owner::Tab(claude),
            vec![
                row(20, "claude", 612, 6.2),
                row(22, "cargo test", 301, 1.7),
                row(21, "node context7-mcp", 118, 0.3),
            ],
        ),
        owner(
            Owner::Fuxx,
            vec![row(1, "fuxx", 412, 3.1), row(2, "fuxx daemon", 38, 0.1)],
        ),
        owner(Owner::Tab(agent), vec![row(30, "zsh", 6, 0.0)]),
    ];
    let total = Cost {
        footprint: owners.iter().map(|o| o.cost.footprint).sum(),
        cpu: owners.iter().map(|o| o.cost.cpu).sum(),
    };
    Breakdown { total, owners }
}

/// The popover open over a breakdown: fuxx itself (the app and its service), claude's terminal
/// (claude, its MCP server and a `cargo test`, opened to its processes) and agent's (a shell),
/// in both themes:
/// - `resources`: Energy not read yet (`…`);
/// - `resources-energy`: Energy read.
///
/// Panics unless the gauge opens and closes it (a click, a second click), Esc closes it, and
/// the panel is drawn above the bar from the gauge's left edge.
fn resources_scenes() {
    use crate::status_bar::resources_state::EnergyShown;
    use crate::status_bar::{PAD, ResourcesShown, bar_text};
    use fuxx_ui::theme::tokens::size::{SIDEBAR_DEFAULT_WIDTH, STATUS_BAR};
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::rc::Rc;

    let dims = size(px(1000.0), px(640.0));
    let h = f32::from(dims.height);
    for &(slug, name) in shot_themes() {
        let theme = shot_theme(name);
        let ui = theme.ui();
        for read in [false, true] {
            let scene = if read {
                "resources-energy"
            } else {
                "resources"
            };
            let n = format!("{scene}-{slug}");
            let slot: Slot = Rc::new(RefCell::new(None));
            let keep = slot.clone();
            let build = move |window: &mut Window, cx: &mut App| -> AnyView {
                install_shot(theme, sidebar_appearance(cx), cx);
                let ws = cx.new(|cx| {
                    let mut ws =
                        bar_workspace(0, SIDEBAR_DEFAULT_WIDTH, (FUXX, "main"), &[], window, cx);
                    let tab_of = |i: usize| {
                        let id = ws.sessions.items()[i].id;
                        ws.model.terminal_tab(id).expect("a terminal's tab")
                    };
                    let (claude, agent) = (tab_of(0), tab_of(1));
                    let b = shot_breakdown(claude, agent);
                    ws.resources.set_for_shots(b, EnergyShown::Pending);
                    ws.resources
                        .toggled
                        .insert(crate::status_bar::resources_rows::OpenKey::Tab(claude));
                    ws.resources.set_open(true);
                    ws
                });
                *keep.borrow_mut() = Some(ws.clone());
                ws.into()
            };
            let act = {
                let n = n.clone();
                move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
                    let ws = slotted(&slot);
                    let open =
                        |cx: &mut VisualTestAppContext| cx.read(|cx| ws.read(cx).resources.open());
                    let total = cx.read(|cx| ws.read(cx).resources.shown().map(|b| b.total));
                    assert_eq!(
                        bar_text(total, ResourcesShown::Full).as_deref(),
                        Some("1.5 GB \u{b7} 11%"),
                        "{n}: the bar's total"
                    );
                    let _ = frame_fresh(cx, window);
                    assert!(open(cx), "{n}: open");
                    let gauge = cx
                        .read(|cx| ws.read(cx).resources.gauge_at.get())
                        .expect("the gauge was drawn");
                    cx.simulate_click(window, gauge.center(), gpui::Modifiers::none());
                    cx.run_until_parked();
                    assert!(!open(cx), "{n}: a click on the gauge closes it");
                    cx.simulate_click(window, gauge.center(), gpui::Modifiers::none());
                    cx.run_until_parked();
                    assert!(open(cx), "{n}: a second click opens it");
                    cx.simulate_keystrokes(window, "escape");
                    cx.run_until_parked();
                    assert!(!open(cx), "{n}: Esc closes it");
                    cx.simulate_click(window, gauge.center(), gpui::Modifiers::none());
                    cx.run_until_parked();
                    assert!(open(cx), "{n}: open again for the shot");
                    // Closing forgot the Energy read: `top`'s answer, as it would come.
                    if read {
                        let energy = HashMap::from([
                            (1, 2.4),
                            (2, 0.1),
                            (20, 7.0),
                            (21, 0.4),
                            (22, 1.6),
                            (30, 0.0),
                        ]);
                        cx.update(|cx| {
                            ws.update(cx, |ws, cx| {
                                let now = std::time::Instant::now();
                                ws.resources.take_energy(Some(energy), now);
                                cx.notify();
                            })
                        });
                        cx.run_until_parked();
                    }
                    slot.borrow_mut().take();
                }
            };
            let shot = render_with(&theme, dims, build, act);
            save_shot(scene, slug, &shot);
            // The panel above the bar, from the gauge's left edge: its fill down a strip just
            // inside its right end (past the Energy column), above the bar.
            let x = PAD + 434.0;
            let top = h - STATUS_BAR;
            let panel =
                (40..200).any(|dy| near_by(pixel_at(&shot, dims, x, top - dy as f32), ui.panel, 4));
            assert!(panel, "{n}: the popover's panel above the bar");
        }
    }
}
