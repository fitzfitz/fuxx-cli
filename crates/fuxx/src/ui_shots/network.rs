//! The resources popover's Network view (M11bd), over `bar_workspace`.

use super::status_bar::{FUXX, bar_workspace};
use super::*;
use fuxx_terminal_ui::layout::TerminalLayout;

/// This file, as `file!()` gives it (repo-relative under cargo): `registry::AREAS` pairs it with
/// `SCENES`, so `--changed` runs these scenes when this file changes.
pub(super) const FILE: &str = file!();

/// The sources both scenes draw from.
const SOURCES: &[&str] = &[
    "crates/fuxx/src/status_bar/network_popover.rs",
    "crates/fuxx/src/status_bar/network_rows.rs",
    "crates/fuxx/src/status_bar/network_state.rs",
    "crates/fuxx/src/status_bar/resources_popover.rs",
    "crates/fuxx/src/status_bar/resources_rows.rs",
    "crates/fuxx-term/src/network/ledger.rs",
];

/// This area's scenes (`registry.rs` runs them in its `ORDER`).
pub(super) const SCENES: &[Scene] = &[
    Scene {
        name: "resources-network",
        run: network_scenes,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: SOURCES,
    },
    Scene {
        name: "resources-network-tab",
        run: network_tab,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: SOURCES,
    },
];

/// The popover's breakdown: fuxx itself (the app and its service), claude's terminal (claude, a
/// `cargo test` and its MCP server) and agent's (a shell). Shared with the Network view's scenes.
fn shot_breakdown(
    claude: fuxx_workspace::model::TabId,
    agent: fuxx_workspace::model::TabId,
) -> fuxx_term::resources::Breakdown<fuxx_workspace::model::TabId> {
    use fuxx_term::resources::{Breakdown, Cost, Owner, OwnerCost, Row};
    let row = |pid: u32, name: &str, mb: u64, cpu: f32| Row {
        pid,
        name: name.into(),
        footprint: mb * 1024 * 1024,
        cpu,
        ended: 0.0,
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
    Breakdown {
        total,
        owners,
        mac: Some(super::status_spaces::shot_mac()),
    }
}

const ROW: f32 = 26.0;

/// `bar_workspace` with `shot_breakdown`'s processes and, over two reads 5 s apart, their
/// traffic: claude (pid 20) to `203.0.113.10` (moving), its MCP server (21) to a named
/// `198.51.100.20` (quiet in the second read), fuxx (1) to `192.0.2.30`, agent's shell (30) to
/// `203.0.113.40`. The popover open on the Resources view; `open_claude`: claude's tab opened.
fn network_workspace(
    open_claude: bool,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Workspace {
    use crate::status_bar::popover::Fold;
    use fuxx_term::network::Flow;
    use fuxx_term::resources::Owner;
    use fuxx_ui::theme::tokens::size::SIDEBAR_DEFAULT_WIDTH;
    use std::time::{Duration, Instant};

    let mut ws = bar_workspace(0, SIDEBAR_DEFAULT_WIDTH, (FUXX, "main"), &[], window, cx);
    let tab_of = |ws: &Workspace, i: usize| {
        let id = ws.sessions.items()[i].id;
        ws.model.terminal_tab(id).expect("a terminal's tab")
    };
    let (claude, agent) = (tab_of(&ws, 0), tab_of(&ws, 1));
    let b = shot_breakdown(claude, agent);
    ws.resources.set_for_shots(b, Default::default());
    let flow = |pid: u32, port: u16, remote: &str, sent: u64, received: u64| Flow {
        pid,
        local: format!("192.168.0.5:{port}").parse().expect("local"),
        remote: format!("{remote}:443").parse().expect("remote"),
        sent,
        received,
    };
    let owner_of = |pid: u32| match pid {
        20..=22 => Some(Owner::Tab(claude)),
        30 => Some(Owner::Tab(agent)),
        1 | 2 => Some(Owner::Fuxx),
        _ => None,
    };
    let read = |claude_sent: u64, shell_sent: u64| {
        vec![
            flow(20, 50000, "203.0.113.10", claude_sent, 280_000),
            flow(21, 50001, "198.51.100.20", 96_000, 21_000),
            flow(1, 50002, "192.0.2.30", 12_400, 41_000),
            flow(30, 50003, "203.0.113.40", shell_sent, 9_800),
        ]
    };
    let now = Instant::now();
    let before = now.checked_sub(Duration::from_secs(5)).unwrap_or(now);
    let net = &mut ws.resources.network;
    // The first read only sets where connections stand; these opened after it.
    net.take(Some(Vec::new()), owner_of, |_| true, before);
    net.take(Some(read(1_400_000, 70_000)), owner_of, |_| true, before);
    net.take(Some(read(2_100_000, 80_000)), owner_of, |_| true, now);
    net.named(vec![(
        "198.51.100.20".parse().expect("an address"),
        Some(Some("edge-20.example.net".into())),
    )]);
    if open_claude {
        ws.resources.folds.toggle(Fold::Tab(claude));
    }
    ws.resources.set_open(true);
    ws
}

/// The popover in its Network view, claude's tab opened to its hosts, in both themes. Panics
/// unless a click on `Network` shows it, one on `Resources` goes back, the panel is drawn, and
/// the moving host's name and numbers are in the text colour while the quiet one's are dim.
fn network_scenes() {
    use crate::status_bar::network_state::View;
    use crate::status_bar::{PAD, POPOVER_HEADER as HEADER, POPOVER_WIDTH};
    use fuxx_ui::theme::tokens::size::STATUS_BAR;
    use gpui::Modifiers;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    let dims = size(px(1000.0), px(640.0));
    let h = f32::from(dims.height);
    for &(slug, name) in shot_themes() {
        let theme = shot_theme(name);
        let ui = theme.ui();
        let n = format!("resources-network-{slug}");
        let slot: Slot = Rc::new(RefCell::new(None));
        let keep = slot.clone();
        let build = move |window: &mut Window, cx: &mut App| -> AnyView {
            install_sidebar_shot(theme, cx);
            let ws = cx.new(|cx| network_workspace(true, window, cx));
            *keep.borrow_mut() = Some(ws.clone());
            ws.into()
        };
        let words = Rc::new(Cell::new(None));
        let act = {
            let (n, words) = (n.clone(), words.clone());
            move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
                let ws = slotted(&slot);
                let view = |cx: &mut VisualTestAppContext| {
                    cx.read(|cx| ws.read(cx).resources.network.view)
                };
                let _ = frame_fresh(cx, window);
                assert_eq!(view(cx), View::Resources, "{n}: the Resources view first");
                // The words' place, read afresh each time (the two views differ in height, and
                // the popover grows up from the bar).
                let word = |cx: &mut VisualTestAppContext, ix: usize| {
                    let _ = frame_fresh(cx, window);
                    let at = cx.read(|cx| ws.read(cx).resources.network.switch_at.get());
                    at[ix].unwrap_or_else(|| panic!("{n}: the switch's words drawn: {at:?}"))
                };
                let click = |cx: &mut VisualTestAppContext, ix: usize| {
                    let at = word(cx, ix).center();
                    cx.simulate_click(window, at, Modifiers::none());
                    cx.run_until_parked();
                };
                click(cx, 1);
                assert_eq!(view(cx), View::Network, "{n}: Network shown");
                click(cx, 0);
                assert_eq!(view(cx), View::Resources, "{n}: and back");
                click(cx, 1);
                assert_eq!(view(cx), View::Network, "{n}: Network for the shot");
                let resources = word(cx, 0);
                words.set(Some(resources));
                slot.borrow_mut().take();
            }
        };
        let shot = render_with(&theme, dims, build, act);
        save_shot("resources-network", slug, &shot);
        let panel_x = PAD + 434.0;
        let panel = (40..200).any(|dy| {
            let y = h - STATUS_BAR - dy as f32;
            near_by(pixel_at(&shot, dims, panel_x, y), ui.panel, 4)
        });
        assert!(panel, "{n}: the popover's panel above the bar");
        // Rows: fuxx, its workspace, claude (opened), its two hosts (the moving one first).
        let switch = words.get().expect("the switch's place");
        let header_top = f32::from(switch.center().y) - HEADER / 2.0;
        let row_y = |i: f32| header_top + HEADER + 3.0 + ROW * i + ROW / 2.0;
        // The name from 50 px in; the numbers in the last 180 px (the three columns).
        let left = f32::from(switch.left());
        let name_x = left + 50.0;
        let numbers_x = left + POPOVER_WIDTH - 180.0;
        let inks = |x0: f32, y: f32, c| {
            (0..150)
                .filter(|dx| near_by(pixel_at(&shot, dims, x0 + *dx as f32, y), c, 24))
                .count()
        };
        let (moving, quiet) = (row_y(3.0), row_y(4.0));
        println!(
            "ui-shots: {n}: moving host name {} text, numbers {} text / quiet host name {} text \
             {} dim, numbers {} text",
            inks(name_x, moving, ui.text),
            inks(numbers_x, moving, ui.text),
            inks(name_x, quiet, ui.text),
            inks(name_x, quiet, ui.text_dim),
            inks(numbers_x, quiet, ui.text),
        );
        assert!(
            inks(name_x, moving, ui.text) > 0,
            "{n}: the moving host in the text colour"
        );
        assert!(
            inks(numbers_x, moving, ui.text) > 0,
            "{n}: the moving host's numbers in the text colour"
        );
        assert_eq!(
            inks(name_x, quiet, ui.text),
            0,
            "{n}: the quiet host not in it"
        );
        assert_eq!(inks(numbers_x, quiet, ui.text), 0, "{n}: nor its numbers");
        assert!(
            inks(name_x, quiet, ui.text_dim) > 0,
            "{n}: the quiet host dim"
        );
    }
}

/// In the Network view, a click on agent's tab name (in the other workspace) goes to that tab
/// and closes the popover.
fn network_tab() {
    use crate::status_bar::POPOVER_HEADER as HEADER;
    use crate::status_bar::network_state::View;
    use gpui::Modifiers;

    let n = "resources-network-tab";
    let (mut cx, window, ws) = super::chrome_parts::chrome_window(|ws, window, cx| {
        *ws = network_workspace(false, window, cx);
        ws.resources.network.view = View::Network;
    });
    settle_frames(&mut cx, window);
    let (switch, agent) = cx.read(|cx| {
        let ws = ws.read(cx);
        let id = ws.sessions.items()[1].id;
        let agent = ws.model.terminal_tab(id).expect("agent's tab");
        (ws.resources.network.switch_at.get()[0], agent)
    });
    let switch = switch.expect("the switch was drawn");
    // Rows: fuxx, workspace one, claude, workspace two, agent.
    let header_top = f32::from(switch.center().y) - HEADER / 2.0;
    let y = header_top + HEADER + 3.0 + ROW * 4.0 + ROW / 2.0;
    let x = f32::from(switch.left()) + 62.0;
    cx.simulate_click(window, point(px(x), px(y)), Modifiers::none());
    cx.run_until_parked();
    let (focused, open) = cx.read(|cx| {
        let ws = ws.read(cx);
        (ws.model.focused_tab(), ws.resources.open())
    });
    assert_eq!(focused, Some(agent), "{n}: agent's tab shown");
    assert!(!open, "{n}: the popover closed");
}
