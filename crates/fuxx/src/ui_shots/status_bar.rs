//! The status bar (M11v): its facts, hidden, its ports chip (M11bc), a narrow window, and the
//! update pill.

use super::*;
use crate::window_settings::WindowSettings;
use fuxx_terminal_ui::layout::TerminalLayout;

/// This file, as `file!()` gives it (repo-relative under cargo): `registry::AREAS` pairs it with
/// `SCENES`, so `--changed` runs these scenes when this file changes.
pub(super) const FILE: &str = file!();

/// This area's scenes (`registry.rs` runs them in its `ORDER`).
pub(super) const SCENES: &[Scene] = &[
    Scene {
        name: "status-bar",
        run: status_bar_scenes,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: &[
            "crates/fuxx/src/status_bar/",
            "crates/fuxx-ui/src/marks/status_mark.rs",
            "crates/fuxx/src/sidebar.rs",
            "crates/fuxx/src/workspace_git.rs",
            "crates/fuxx-git/src/run.rs",
            "crates/fuxx-term/src/procs.rs",
            "crates/fuxx-term/src/status.rs",
            "crates/fuxx/src/file_tab/mod.rs",
            "crates/fuxx-workspace/src/model/",
            "crates/fuxx-ui/src/platform/reduce_motion.rs",
        ],
    },
    Scene {
        name: "status-bar-usage",
        run: status_bar_usage_scenes,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: &[
            "crates/fuxx/src/status_bar/",
            "crates/fuxx/src/usage_strip.rs",
            "crates/fuxx-ui/src/components/ring.rs",
            "crates/fuxx/src/usage_view.rs",
            "crates/fuxx/src/agent_catalog.rs",
            "crates/fuxx/src/logos.rs",
        ],
    },
    Scene {
        name: "status-bar-hidden",
        run: status_bar_hidden_scenes,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: &[
            "crates/fuxx/src/status_bar/",
            "crates/fuxx/src/panes.rs",
            "crates/fuxx/src/workspace_git.rs",
            "crates/fuxx-git/src/run.rs",
        ],
    },
    Scene {
        name: "status-bar-ports",
        run: status_bar_ports_scenes,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: &["crates/fuxx/src/status_bar/"],
    },
    Scene {
        name: "status-bar-narrow",
        run: status_bar_narrow_scenes,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: &[
            "crates/fuxx/src/status_bar/",
            "crates/fuxx/src/updater.rs",
            "crates/fuxx-term/src/procs.rs",
            "crates/fuxx/src/workspace_git.rs",
            "crates/fuxx-git/src/run.rs",
            "crates/fuxx/src/sidebar.rs",
        ],
    },
    Scene {
        name: "update-button",
        run: update_button_scenes,
        themes: Themes::One,
        serial: false,
        kind: Kind::Visual,
        sources: &[
            "crates/fuxx/src/status_bar/",
            "crates/fuxx/src/updater.rs",
            "crates/fuxx/src/update_release.rs",
        ],
    },
];

/// The folder the status bar's terminals work in, a deep one, and a 40-character branch.
pub(super) const FUXX: &str = "/Users/me/code/fuxx-cli";

const DEEP: &str = "/Users/me/code/clients/acme-corporation/platform/services/payments/api-gateway";

const BRANCH_40: &str = "feature/status-bar-ports-and-update-pill";

/// The status bar's two terminals: claude working 4 minutes in fuxx-cli (on `main`, running
/// `claude`), agent waiting 2 minutes in web; claude active.
const BAR_SESSIONS: [ShotSession; 2] = [
    shot("claude", FUXX, Status::Working, 4 * 60 + 5, AGENT_TEXT),
    shot("agent", WEB, Status::Waiting, 2 * 60 + 5, CLAUDE_PROMPT),
];

/// `BAR_SESSIONS`, `active` the one shown, claude found in `folder` on `branch` and running
/// `claude`, the sidebar `width` wide; `ports`, listening under claude's tab (M11bc).
pub(super) fn bar_workspace(
    active: usize,
    width: f32,
    (folder, branch): (&str, &str),
    ports: &[u16],
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Workspace {
    let mut ws = sidebar_workspace(&BAR_SESSIONS, None, active, &[], window, cx);
    ws.sidebar.hint_dismissed = true;
    ws.sidebar.width = width;
    let claude = ws.sessions.items()[0].id;
    // As looked up (a folder no terminal is found in loses its branch on the next sync).
    let found = Some(PathBuf::from(folder));
    ws.places
        .set_folder(claude, found, std::time::Instant::now());
    ws.places
        .set_branch(std::path::Path::new(folder), Some(branch.into()));
    ws.programs
        .set_for_shots(claude, ProgramState::Running("claude".into()));
    let tab = ws.model.terminal_tab(claude).expect("claude's tab");
    ws.ports
        .set_for_shots(shot_port_rows(tab, ports), Vec::new());
    ws
}

/// A row for each of `ports`, a `node` server under `tab` that Stop is offered for (pids 900
/// on, as `lsof` would find them).
pub(super) fn shot_port_rows(
    tab: fuxx_workspace::model::TabId,
    ports: &[u16],
) -> Vec<crate::status_bar::ports_rows::PortRow> {
    use crate::status_bar::ports_rows::{PortRow, StopOffer};
    (ports.iter().zip(900..))
        .map(|(&port, pid)| PortRow {
            port,
            pid,
            started: u64::from(pid),
            label: "node server".into(),
            owner: fuxx_term::resources::Owner::Tab(tab),
            stop: StopOffer::Yes,
        })
        .collect()
}

/// `bar_workspace` short of room (Review Focus 4): claude in a deep folder on a 40-character
/// branch, listening on 3 ports, beside the narrowest sidebar.
pub(super) fn narrow_bar_workspace(window: &mut Window, cx: &mut Context<Workspace>) -> Workspace {
    use fuxx_term::resources::{Breakdown, Cost};
    let ports = [3000, 5173, 8080];
    let width = fuxx_ui::theme::tokens::size::SIDEBAR_MIN_WIDTH;
    let mut ws = bar_workspace(0, width, (DEEP, BRANCH_40), &ports, window, cx);
    // The resources' total on the left (M11bb), as read.
    let total = Cost {
        footprint: 1_932_735_283,
        cpu: 124.0,
    };
    let b = Breakdown {
        total,
        owners: Vec::new(),
        mac: Some(super::status_spaces::shot_mac()),
    };
    ws.resources.set_for_shots(b, Default::default());
    ws
}

/// The narrow scenes' window width: beside the narrowest sidebar, short of room for the update's version and the ports'
/// word, not for the resources' total.
pub(super) const NARROW: f32 = 514.0;

/// The runs of device pixels along the line `y` (points) that are colour `c`, 6 pt long or
/// more (not text's anti-aliasing that happens to match): (start, end) in points, end
/// exclusive.
pub(super) fn runs_of(
    shot: &Shot,
    dims: Size<Pixels>,
    y: f32,
    c: alacritty_terminal::vte::ansi::Rgb,
) -> Vec<(f32, f32)> {
    runs_over(shot, dims, y, c, None)
}

/// `runs_of`, and with `backdrop` a point count above `y` (below, if negative), only where the pixel there differs from
/// the one at `y`: a fill that the card's shadow over the bar (M11al) darkens to about its own
/// colour is told from that shadow.
fn runs_over(
    shot: &Shot,
    dims: Size<Pixels>,
    y: f32,
    c: alacritty_terminal::vte::ansi::Rgb,
    backdrop: Option<f32>,
) -> Vec<(f32, f32)> {
    let scale = shot.width as f32 / f32::from(dims.width);
    let mut runs = Vec::new();
    let mut start: Option<f32> = None;
    for dx in 0..shot.width as usize {
        let x = dx as f32 / scale;
        let here = pixel_at(shot, dims, x, y);
        let apart = backdrop.is_none_or(|up| {
            let there = pixel_at(shot, dims, x, y - up);
            here.iter().zip(there).any(|(a, b)| a.abs_diff(b) > 3)
        });
        let on = near_by(here, c, 3) && apart;
        match (on, start) {
            (true, None) => start = Some(x),
            (false, Some(s)) => {
                runs.push((s, x));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        runs.push((s, f32::from(dims.width)));
    }
    runs.retain(|(a, b)| b - a >= 6.0);
    runs
}

/// Whether two pixels differ by more than the card's shadow shading the bar would make them.
fn apart(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter().zip(b).any(|(x, y)| x.abs_diff(y) > 4)
}

/// `status-bar-hidden` (M11v part 3): Settings → General → Status Bar off: no bottom row; the card reaches down instead, and
/// the sidebar has its own footer, 48 pt with its line.
fn status_bar_hidden_scenes() {
    use fuxx_ui::theme::tokens::size::{BOTTOM_ROW, SIDEBAR_DEFAULT_WIDTH};
    use std::cell::RefCell;
    use std::rc::Rc;

    let dims = size(px(1000.0), px(480.0));
    let h = f32::from(dims.height);
    for &(slug, name) in shot_themes() {
        let theme = shot_theme(name);
        let ui = theme.ui();
        for shown in [true, false] {
            let n = format!("status-bar-hidden-{shown}-{slug}");
            let slot: Slot = Rc::new(RefCell::new(None));
            let keep = slot.clone();
            let build = move |window: &mut Window, cx: &mut App| -> AnyView {
                install_sidebar_shot(theme, cx);
                adjust(cx, |w: &mut WindowSettings| w.status_bar = shown);
                let ws = cx.new(|cx| {
                    bar_workspace(0, SIDEBAR_DEFAULT_WIDTH, (DEEP, BRANCH_40), &[], window, cx)
                });
                *keep.borrow_mut() = Some(ws.clone());
                ws.into()
            };
            let act = move |_: &mut VisualTestAppContext, _: AnyWindowHandle| {
                slot.borrow_mut().take();
            };
            let shot = render_with(&theme, dims, build, act);
            if !shown {
                save_shot("status-bar-hidden", slug, &shot);
            }
            // The bar's band, right of the sidebar: canvas while it shows; the card's inside once
            // it's off (the cards reach down).
            let band = pixel_at(
                &shot,
                dims,
                SIDEBAR_DEFAULT_WIDTH + 40.0,
                h - BOTTOM_ROW + 4.0,
            );
            assert_eq!(
                near_by(band, ui.card, 4),
                !shown,
                "{n}: the card reaches into the bar's band only with the bar off: {band:?}"
            );
            let line = pixel_at(&shot, dims, 145.0, h - crate::sidebar::FOOTER + 0.5);
            assert_eq!(
                near_by(line, ui.card_border, 3),
                !shown,
                "{n}: the footer's line only with the bar off: {line:?}"
            );
        }
    }
}

/// The usage the M11ap scenes show: Claude 37 % used this session, Antigravity's two groups.
pub(super) fn usage_catalogs() -> crate::agent_catalog::Catalogs {
    use crate::agent_catalog::{Catalogs, Lookup};
    use fuxx_agent::providers::{UsageGroup, UsageLimit};
    let now = fuxx_base::clock::now_unix() as i64;
    let read = |name: &str, left: u8, secs: i64| UsageLimit::Read {
        name: name.into(),
        left_pct: left,
        resets: Some(now + secs),
    };
    let group = |name: &str, limits| UsageGroup {
        name: name.into(),
        about: None,
        limits,
    };
    let mut c = Catalogs::default();
    let at = std::time::Instant::now();
    c.set_usage(
        "claude",
        Lookup::Ready(vec![group(
            "",
            vec![
                read("Current session", 63, 3_700),
                read("Current week (all models)", 23, 83_000),
                read("Current week (Fable)", 35, 83_000),
            ],
        )]),
        at,
    );
    c.set_usage(
        "agy",
        Lookup::Ready(vec![
            group(
                "Gemini Models",
                vec![
                    read("Weekly Limit", 2, 600_000),
                    read("Five Hour Limit", 2, 16_000),
                ],
            ),
            group(
                "Claude and GPT models",
                vec![read("Weekly Limit", 45, 470_000)],
            ),
        ]),
        at,
    );
    c
}

/// M11ap: the usage strip (Claude 77 % used, Antigravity 98 %: a ring each in its band's colour, since 2026-12-30), then its
/// popover open with both agents' limits as "% used" in their bands.
fn status_bar_usage_scenes() {
    use crate::status_bar::{CHIP_PAD, PAD_END, RING, RING_GAP};
    use fuxx_ui::theme::tokens::size::SIDEBAR_DEFAULT_WIDTH;
    use std::cell::RefCell;
    use std::rc::Rc;

    let dims = size(px(1000.0), px(760.0));
    for &(slug, name) in shot_themes() {
        let theme = shot_theme(name);
        for open in [false, true] {
            let slot: Slot = Rc::new(RefCell::new(None));
            let keep = slot.clone();
            let build = move |window: &mut Window, cx: &mut App| -> AnyView {
                install_sidebar_shot(theme, cx);
                let c = usage_catalogs();
                cx.set_global(c);
                let ws = cx.new(|cx| {
                    let mut ws = bar_workspace(
                        0,
                        SIDEBAR_DEFAULT_WIDTH,
                        (FUXX, "main"),
                        &[3000],
                        window,
                        cx,
                    );
                    // The open shot: the list, and Claude's row hovered (its detail beside it).
                    ws.usage_item.show_for_shots(open.then_some("claude"));
                    ws
                });
                *keep.borrow_mut() = Some(ws.clone());
                ws.into()
            };
            let n = format!("status-bar-usage-{slug}");
            let strip_at: Rc<std::cell::Cell<(f32, f32)>> = Rc::default();
            let seen = strip_at.clone();
            let act = move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
                // The review's findings 2 and 3: the strip toggles the popover (a press on it
                // never counts as outside), Esc closes it, and so does a press elsewhere.
                if !open {
                    // Orca-style (your word, 2026-11-22): hovering the strip opens the list,
                    // hovering an agent's row shows its detail beside it, moving away closes it;
                    // Esc closes it too.
                    let ws = slot.borrow().clone().expect("the workspace");
                    let is_open = |cx: &mut VisualTestAppContext| {
                        cx.read(|cx| ws.read(cx).usage_item.is_open())
                    };
                    let detail = |cx: &mut VisualTestAppContext| {
                        cx.read(|cx| ws.read(cx).usage_item.detail())
                    };
                    let strip = cx
                        .read(|cx| ws.read(cx).usage_item.strip())
                        .expect("the strip was drawn");
                    seen.set((f32::from(strip.left()), f32::from(strip.right())));
                    let hover = |cx: &mut VisualTestAppContext, at, wait_ms: u64| {
                        cx.simulate_mouse_move(window, at, None, gpui::Modifiers::none());
                        cx.run_until_parked();
                        cx.advance_clock(std::time::Duration::from_millis(wait_ms));
                        cx.run_until_parked();
                        let _ = frame_fresh(cx, window);
                    };
                    hover(cx, strip.center(), 300);
                    assert!(is_open(cx), "{n}: hovering the strip opens the list");
                    let row = cx
                        .read(|cx| ws.read(cx).usage_item.first_row())
                        .expect("the list's rows were drawn");
                    hover(cx, row.1.center(), 50);
                    assert_eq!(detail(cx), Some(row.0), "{n}: its row shows its detail");
                    // Resting on the row past the close delay keeps it open (your report,
                    // 2026-11-22: "the popup usage is shown then the overall popup is closed").
                    hover(cx, row.1.center(), 500);
                    assert!(is_open(cx), "{n}: resting on a row keeps it open");
                    assert_eq!(detail(cx), Some(row.0), "{n}: and its detail");
                    hover(cx, point(px(400.), px(200.)), 500);
                    assert!(!is_open(cx), "{n}: moving away closes it");
                    hover(cx, strip.center(), 300);
                    cx.simulate_keystrokes(window, "escape");
                    cx.run_until_parked();
                    assert!(!is_open(cx), "{n}: Esc closes it");
                }
                slot.borrow_mut().take();
            };
            let shot = render_with(&theme, dims, build, act);
            let scene = if open {
                "status-bar-usage-open"
            } else {
                "status-bar-usage"
            };
            save_shot(scene, slug, &shot);
            if open {
                continue;
            }
            // Two rings and no words, their ground `PAD_END` from the edge; at each one's right its band's colour.
            let (n, pitch) = (format!("{scene}-{slug}"), RING + RING_GAP);
            let end = 1000.0 - PAD_END;
            let first = end - CHIP_PAD - pitch - RING;
            assert_eq!(strip_at.get(), (first - CHIP_PAD, end), "{n}: the strip");
            let mid = 760.0 - fuxx_ui::theme::tokens::size::BOTTOM_ROW / 2.0;
            let ui = theme.ui();
            let on = [ui.sidebar_background, ui.row_hover, ui.row_active];
            for (i, color) in [theme.palette[3], theme.palette[1]].into_iter().enumerate() {
                let ink = fuxx_ui::theme::readable(color, &on, fuxx_ui::theme::tokens::MARK_MIN);
                let p = pixel_at(&shot, dims, first + pitch * i as f32 + RING - 0.8, mid);
                assert!(near_by(p, ink, 12), "{n}: ring {i} is {p:?}, not {ink:?}");
                let off = ring_edge_off(&shot, dims, (first + pitch * i as f32, mid), ink);
                println!("ui-shots: {n}: ring {i}'s edge is at most {off:.2} px off a circle");
                assert!(
                    off < 0.3,
                    "{n}: ring {i}'s edge is {off:.2} px off a circle"
                );
            }
        }
    }
}

/// How far (device pixels) the filled part of a usage ring strays from a true circle at its outer edge: the most any pixel
/// there, from just past its top round to its left, differs from what a smooth circle covers of it. The ring starts at `left`,
/// its middle at `mid`, filled with `ink` (chore 2027-01-01: on a 1x screen it was jagged).
fn ring_edge_off(
    shot: &Shot,
    dims: gpui::Size<Pixels>,
    (left, mid): (f32, f32),
    ink: alacritty_terminal::vte::ansi::Rgb,
) -> f32 {
    use crate::status_bar::RING;
    let scale = shot_scale() as f32;
    let (r, cx) = (RING / 2.0, left + RING / 2.0);
    // The ground, just outside the ring's corner.
    let ground = pixel_at(shot, dims, left + 0.5, mid - r + 0.5);
    let ink = [ink.r, ink.g, ink.b];
    // The channel the two differ most in tells how much of a pixel is covered.
    let c = (0..3)
        .max_by_key(|&c| ink[c].abs_diff(ground[c]))
        .expect("a channel");
    let share = |p: [u8; 3]| {
        (f32::from(p[c]) - f32::from(ground[c])) / (f32::from(ink[c]) - f32::from(ground[c]))
    };
    let side = (RING * scale) as i32;
    let mut worst = 0.0f32;
    for (i, j) in (-1..=side).flat_map(|i| (-1..=side).map(move |j| (i, j))) {
        let (x, y) = ((i as f32 + 0.5) / scale - r, (j as f32 + 0.5) / scale - r);
        // Degrees from the top, clockwise above 0: clear of both ends of the fullest and the emptier arc.
        let turn = x.atan2(-y).to_degrees();
        let out = ((x * x + y * y).sqrt() - r) * scale;
        if (-105.0..20.0).contains(&turn) || !(-1.0..=2.0).contains(&out) {
            continue;
        }
        let want = (0.5 - out).clamp(0.0, 1.0);
        let got = share(pixel_at(shot, dims, cx + x, mid + y));
        worst = worst.max((got - want).abs());
    }
    worst
}

/// The status bar over a real workspace, in both themes (M11bb):
/// - `status-bar`: fuxx's total read: the gauge, then `1.8 GB · 12%` in `text_dim`;
/// - `status-bar-reading`: nothing read yet: the gauge alone.
///
/// Panics unless the bottom row is `BOTTOM_ROW` pt of canvas along the window's whole bottom, right under the card, the
/// ports end `PAD` from the window's edge (the sidebar shown: the status stands together there), and the ink before them
/// is as wide as the gauge and the total measured, the total in `text_dim`.
fn status_bar_scenes() {
    use crate::status_bar::{
        ITEM_GAP, LEFT_GAP, LEFT_ICON, PAD, ResourcesShown, bar_text, text_width,
    };
    use fuxx_term::resources::{Breakdown, Cost};
    use fuxx_ui::theme::tokens::size::{BOTTOM_ROW, HAIRLINE, SIDEBAR_DEFAULT_WIDTH};
    use gpui::FontWeight;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    let dims = size(px(1000.0), px(480.0));
    let (w, h) = (f32::from(dims.width), f32::from(dims.height));
    let (top, mid) = (h - BOTTOM_ROW, h - BOTTOM_ROW / 2.0);
    let total = Cost {
        footprint: 1_932_735_283,
        cpu: 124.0,
    };
    for &(slug, name) in shot_themes() {
        let theme = shot_theme(name);
        let ui = theme.ui();
        for scene in ["status-bar", "status-bar-reading"] {
            let n = format!("{scene}-{slug}");
            let slot: Slot = Rc::new(RefCell::new(None));
            let keep = slot.clone();
            let read = scene == "status-bar";
            let build = move |window: &mut Window, cx: &mut App| -> AnyView {
                install_sidebar_shot(theme, cx);
                let ws = cx.new(|cx| {
                    let mut ws =
                        bar_workspace(0, SIDEBAR_DEFAULT_WIDTH, (FUXX, "main"), &[], window, cx);
                    if read {
                        let b = Breakdown {
                            total,
                            owners: Vec::new(),
                            mac: Some(super::status_spaces::shot_mac()),
                        };
                        ws.resources.set_for_shots(b, Default::default());
                    }
                    ws
                });
                *keep.borrow_mut() = Some(ws.clone());
                ws.into()
            };
            // The total's width as drawn (tabular figures); 0 before a read. And where the ports are.
            let text_w: Rc<Cell<f32>> = Rc::default();
            let ports_at: Rc<Cell<(f32, f32)>> = Rc::default();
            let act = {
                let n = n.clone();
                let text_w = text_w.clone();
                let ports_at = ports_at.clone();
                move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
                    let ws = slotted(&slot);
                    let _ = frame_fresh(cx, window);
                    let at = cx.read(|cx| ws.read(cx).ports.chip_at.get());
                    let at = at.expect("the ports were drawn");
                    ports_at.set((f32::from(at.left()), f32::from(at.right())));
                    let words = cx.read(|cx| {
                        let shown = ws.read(cx).resources.shown();
                        assert_eq!(shown.is_some(), read, "{n}: read or not");
                        bar_text(shown, ResourcesShown::Full)
                    });
                    let want = read.then_some("1.8 GB \u{b7} 12%");
                    assert_eq!(words.as_deref(), want, "{n}");
                    cx.update_window(window, |_, window, _| {
                        let width = words
                            .as_deref()
                            .map_or(0.0, |t| text_width(t, FontWeight::NORMAL, true, window));
                        text_w.set(width);
                    })
                    .expect("measure");
                    slot.borrow_mut().take();
                }
            };
            let shot = render_with(&theme, dims, build, act);
            save_shot(scene, slug, &shot);
            let at = |x: f32, y: f32| pixel_at(&shot, dims, x, y);
            let scale = shot.width as f32 / w;
            // The window's corners are macOS's own (your report, 2026-11-21: "a slight border or
            // shadow" on the 4 corners): fuxx's one-pixel edge runs along the straight sides
            // only, so where a circular corner of it would cross the diagonal, the window's
            // own colour shows (a dark theme's edge is black: that pixel was it).
            if theme.is_dark() {
                let d = crate::panes::WINDOW_RADIUS * (1.0 - std::f32::consts::FRAC_1_SQRT_2);
                for (what, x, y) in [("top left", d, d), ("bottom left", d, h - d)] {
                    let p = at(x, y);
                    assert!(
                        !near_by(p, ui.window_edge, 12),
                        "{n}: no edge drawn round the {what} corner: {p:?}"
                    );
                }
            }
            let canvas = |p: [u8; 3]| near_by(p, ui.sidebar_background, 2);
            // `BOTTOM_ROW` of canvas along the window's bottom, from its left end.
            assert!(
                canvas(at(2.0, top + 1.0)),
                "{n}: the bar's top at its left end"
            );
            assert!(
                canvas(at(2.0, h - 1.0)),
                "{n}: the bar's bottom at its left end"
            );
            // No fill of its own (M11al §7): under the sidebar the bar is the canvas's colour,
            // and just under the card too (no card shadow since the dark-panel chore).
            assert!(canvas(at(2.0, mid)), "{n}: the bar's middle is the canvas");
            let (under, bare) = (
                at(SIDEBAR_DEFAULT_WIDTH + 40.0, top + 1.0),
                at(2.0, top + 1.0),
            );
            assert!(
                under == bare,
                "{n}: the bar's top under the card is the canvas: {under:?} vs canvas {bare:?}"
            );
            // The card's inside (the terminal's background) stops at the rim's 1 pt ring of the
            // canvas colour inside its 1 pt edge (2026-11-20), right over the row: the lowest pixel of the
            // fill with the card's edge (the canvas colour since 2026-11-20) right under it.
            let card_x = SIDEBAR_DEFAULT_WIDTH + 40.0;
            let inside = (0..(top * scale) as usize)
                .map(|dy| dy as f32 / scale)
                .filter(|&y| {
                    near_by(at(card_x, y), ui.card, 2)
                        && near_by(at(card_x, y + 1.0 / scale), ui.sidebar_background, 2)
                })
                .fold(0.0, f32::max)
                + 1.0 / scale;
            assert!(
                (top - inside - HAIRLINE).abs() <= 0.75,
                "{n}: the card's inside ends at {inside}, {} above the bar",
                top - inside
            );
            // The left side's ink, from the gauge to the total's end, as wide as measured.
            // (The bar's upper rows: the window's edge, 2026-11-20, rounds its bottom corners
            // through the lower ones.)
            let ys: Vec<f32> = (0..((BOTTOM_ROW / 2.0 - 2.0) * scale) as usize)
                .map(|dy| top + 2.0 + dy as f32 / scale)
                .collect();
            // Ink is where a pixel differs from the one before it.
            let inked = |x: f32| ys.iter().any(|&y| apart(at(x, y), at(x - 1.0 / scale, y)));
            let text_w = text_w.get();
            let expected = match text_w > 0.0 {
                true => LEFT_ICON + LEFT_GAP + text_w,
                false => LEFT_ICON,
            };
            // As far as the ports, which stand `ITEM_GAP` after it and end the row.
            let (ports, end) = ports_at.get();
            assert!(
                (end - (w - PAD)).abs() <= 1.0,
                "{n}: the ports end at {end}, not {PAD} from the edge"
            );
            let start = ports - ITEM_GAP - expected;
            let from = SIDEBAR_DEFAULT_WIDTH + 1.0;
            let xs: Vec<f32> = ((from * scale) as usize..((ports - 1.0) * scale) as usize)
                .map(|dx| dx as f32 / scale)
                .collect();
            let ink: Vec<f32> = xs.iter().copied().filter(|&x| inked(x)).collect();
            let (first, last) = (ink[0], ink[ink.len() - 1] + 1.0 / scale);
            println!(
                "ui-shots: {n}: left ink {first}..{last}, expected {start}..{}",
                start + expected
            );
            assert!(
                (first - start).abs() <= 2.5,
                "{n}: the gauge starts at {first}"
            );
            assert!(
                (last - (start + expected)).abs() <= 2.5,
                "{n}: the left side ends at {last}, expected {}",
                start + expected
            );
            assert!(
                first > w / 2.0,
                "{n}: the status stands together at the right"
            );
            if text_w > 0.0 {
                let x0 = start + LEFT_ICON + LEFT_GAP;
                let in_dim = xs
                    .iter()
                    .filter(|&&x| x >= x0 && x < x0 + text_w)
                    .any(|&x| ys.iter().any(|&y| near_by(at(x, y), ui.text_dim, 12)));
                assert!(in_dim, "{n}: the total in text_dim");
            }
        }
    }
}

/// The status bar's ports (M11bc, on the left since M11bo), in both themes, none listening:
/// - `status-bar-ports`: `0 ports`, `ITEM_GAP` after the resources' gauge, `PAD` from the window's edge;
/// - `status-bar-ports-click`: clicked: the ports popover opens (the resources one doesn't); clicked again, it closes.
fn status_bar_ports_scenes() {
    use crate::status_bar::{ITEM_GAP, LEFT_GAP, LEFT_ICON, PAD, text_width};
    use fuxx_ui::theme::tokens::size::SIDEBAR_DEFAULT_WIDTH;
    use gpui::{FontWeight, Modifiers};
    use std::cell::RefCell;
    use std::rc::Rc;

    let dims = size(px(1000.0), px(480.0));
    for &(slug, name) in shot_themes() {
        let theme = shot_theme(name);
        for scene in ["status-bar-ports", "status-bar-ports-click"] {
            let n = format!("{scene}-{slug}");
            let slot: Slot = Rc::new(RefCell::new(None));
            let keep = slot.clone();
            let build = move |window: &mut Window, cx: &mut App| -> AnyView {
                install_sidebar_shot(theme, cx);
                let place = (FUXX, "main");
                let ws =
                    cx.new(|cx| bar_workspace(0, SIDEBAR_DEFAULT_WIDTH, place, &[], window, cx));
                *keep.borrow_mut() = Some(ws.clone());
                ws.into()
            };
            let act = move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
                let ws = slotted(&slot);
                let _ = frame_fresh(cx, window);
                let at = cx.read(|cx| ws.read(cx).ports.chip_at.get());
                let at = at.expect("the ports were drawn");
                let words = cx
                    .update_window(window, |_, window, _| {
                        text_width("0 ports", FontWeight::NORMAL, true, window)
                    })
                    .expect("measure");
                // Nothing stands at the right of them here: they end the row, the gauge alone before them.
                let wide = LEFT_ICON + LEFT_GAP + words;
                let left = f32::from(dims.width) - PAD - wide;
                let gauge = cx.read(|cx| ws.read(cx).resources.gauge_at.get());
                let gauge = f32::from(gauge.expect("the gauge was drawn").right());
                assert!((gauge + ITEM_GAP - left).abs() <= 1.0, "{n}: {gauge}");
                let got = (f32::from(at.left()), f32::from(at.size.width));
                assert!((got.0 - left).abs() <= 1.0, "{n}: at {got:?}, not {left}");
                assert!((got.1 - wide).abs() <= 1.0, "{n}: {got:?}, not {wide} wide");
                let open = |cx: &mut VisualTestAppContext| {
                    cx.read(|cx| (ws.read(cx).ports.open(), ws.read(cx).resources.open()))
                };
                if scene == "status-bar-ports-click" {
                    cx.simulate_click(window, at.center(), Modifiers::none());
                    cx.run_until_parked();
                    assert_eq!(open(cx), (true, false), "{n}: the ports popover opens");
                    cx.simulate_click(window, at.center(), Modifiers::none());
                    cx.run_until_parked();
                    assert_eq!(open(cx), (false, false), "{n}: a second click closes it");
                }
                slot.borrow_mut().take();
            };
            let shot = render_with(&theme, dims, build, act);
            save_shot(scene, slug, &shot);
        }
    }
}

/// The status bar short of room (Review Focus 4), in both themes: a `NARROW` window, the
/// narrowest sidebar, fuxx's total on the left, 3 ports and an update pending.
///
/// Panics unless the update pill is whole at the bar's right end with its short label
/// ("Update Available", the version dropped) and the left
/// side's ink stops at least `ITEM_GAP` short of the right side (nothing overlaps).
fn status_bar_narrow_scenes() {
    use crate::status_bar::{
        ITEM_GAP, PAD_END, PILL, PILL_GAP, PILL_ICON, PILL_PAD, UPDATE_FILL, text_width,
    };
    use crate::updater::Updates;
    use fuxx_ui::theme::tokens::size::BOTTOM_ROW;
    use gpui::FontWeight;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    let dims = size(px(NARROW), px(480.0));
    let (w, h) = (f32::from(dims.width), f32::from(dims.height));
    let (top, mid) = (h - BOTTOM_ROW, h - BOTTOM_ROW / 2.0);
    for &(slug, name) in shot_themes() {
        let theme = shot_theme(name);
        let n = format!("status-bar-narrow-{slug}");
        let slot: Slot = Rc::new(RefCell::new(None));
        let keep = slot.clone();
        let build = move |window: &mut Window, cx: &mut App| -> AnyView {
            install_sidebar_shot(theme, cx);
            cx.set_global(Updates {
                state: crate::updater::UpdateState::Available(shot_release()),
            });
            let ws = cx.new(|cx| narrow_bar_workspace(window, cx));
            *keep.borrow_mut() = Some(ws.clone());
            ws.into()
        };
        let label = Rc::new(Cell::new((0.0, 0.0)));
        let act = {
            let label = label.clone();
            move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
                cx.update_window(window, |_, window, _| {
                    let medium = |t: &str| text_width(t, FontWeight::MEDIUM, false, window);
                    label.set((
                        medium("Update Available"),
                        medium("Update Available \u{b7} v0.3.2"),
                    ));
                })
                .expect("measure");
                slot.borrow_mut().take();
            }
        };
        let shot = render_with(&theme, dims, build, act);
        save_shot("status-bar-narrow", slug, &shot);
        let (short, long) = label.get();
        // Along its middle the icon and words cut the run: its first start, its last end.
        let pills = runs_of(&shot, dims, mid, UPDATE_FILL);
        assert!(!pills.is_empty(), "{n}: the update pill");
        let pill = (pills[0].0, pills[pills.len() - 1].1);
        let expected = 2.0 * PILL_PAD + PILL_ICON + PILL_GAP + short;
        println!("ui-shots: {n}: pill {pill:?}, expected {expected} wide (long {long})");
        assert!(
            (pill.1 - (w - PAD_END)).abs() <= 1.0,
            "{n}: the pill ends at the bar's right end: {pill:?}"
        );
        assert!(
            (pill.1 - pill.0 - expected).abs() <= 2.0,
            "{n}: the pill is whole, its version dropped: {} wide, expected {expected}",
            pill.1 - pill.0
        );
        // `PILL` tall, centred in the bar.
        let scale = shot.width as f32 / w;
        // Down the gap between its icon and its words.
        let x = pill.0 + PILL_PAD + PILL_ICON + PILL_GAP / 2.0;
        let rows = (0..(h * scale) as usize)
            .map(|dy| dy as f32 / scale)
            .filter(|&y| near_by(pixel_at(&shot, dims, x, y), UPDATE_FILL, 3))
            .count();
        assert_eq!(
            rows,
            (PILL * scale) as usize,
            "{n}: the pill is {PILL} pt tall"
        );
        // Nothing overlaps: canvas from the left side's last ink to the update pill's start.
        let right = pill.0;
        let ys: Vec<f32> = (0..((BOTTOM_ROW - 4.0) * scale) as usize)
            .map(|dy| top + 2.0 + dy as f32 / scale)
            .collect();
        let clear = |x: f32| {
            ys.iter().all(|&y| {
                let here = pixel_at(&shot, dims, x, y);
                !apart(here, pixel_at(&shot, dims, x - 1.0 / scale, y))
            })
        };
        // (From 1 pt before the pill: its own edge is a step in the pixels.)
        let mut x = right - 1.0;
        while x > 0.0 && clear(x) {
            x -= 1.0 / scale;
        }
        let gap = right - x - 1.0 / scale;
        println!("ui-shots: {n}: {gap} pt clear before the pill at {right}");
        assert!(
            gap >= ITEM_GAP - 2.0,
            "{n}: only {gap} pt between the left side and the right"
        );
        assert!(
            x >= fuxx_ui::theme::tokens::size::SIDEBAR_MIN_WIDTH
                + crate::status_bar::PAD
                + crate::status_bar::LEFT_ICON
                + 20.0,
            "{n}: the gauge and its total show (their ink ends at {x})"
        );
    }
}

/// The update pill at the status bar's right end (M11i; it was above the sidebar's footer), over
/// `switcher_workspace`, in Mocha (both themes with `--all-themes`), with v0.3.2 the newer
/// release:
/// - `update-idle`: nothing known: no pill;
/// - `update-available`: a newer release known: the blue pill, a white package icon, then
///   white "Update Available" and a fainter " · v0.3.2";
/// - `update-hover`: the pointer on it: the darker blue;
/// - `update-downloading`: "Downloading v0.3.2…", with the pointer on it and a click: still
///   the plain blue (no hover) and still downloading;
/// - `update-narrow`: a `NARROW` window short of room (`narrow_bar_workspace`): the version left
///   out, "Update Available" whole.
///
/// Panics unless the pill shows exactly when there is something to say, and nowhere above the
/// bar (not over the sidebar's footer any more); is `PILL` tall, centred in the bar, ending
/// `PAD_END` from the window's right edge; filled `#1F6FEB` (`#1A5FCC` hovered while clickable);
/// its icon's ink is about 12 pt wide and 6 pt before the words, the pair `PILL_PAD` from each
/// end; the words' ink is as wide as the text it should say; and the version part is white at
/// 75% (never full white) while the words are full white.
fn update_button_scenes() {
    use crate::status_bar::{
        PAD_END, PILL, PILL_GAP, PILL_ICON, PILL_PAD, UPDATE_FILL, UPDATE_HOVER, UPDATE_TEXT,
        text_width,
    };
    use crate::update_release::Version;
    use crate::updater::{UpdateState, Updates};
    use fuxx_ui::theme::tokens::size::BOTTOM_ROW;
    use gpui::{FontWeight, Modifiers};
    use std::cell::RefCell;
    use std::rc::Rc;

    let version = Version(0, 3, 2);
    let near = |p: [u8; 3], c| near_by(p, c, 3);
    for &(slug, name) in shot_themes() {
        let theme = shot_theme(name);
        // The ink's width, per scene, to compare.
        let mut ink = Vec::new();
        for scene in [
            "update-idle",
            "update-available",
            "update-hover",
            "update-downloading",
            "update-narrow",
        ] {
            let narrow = scene == "update-narrow";
            let dims = if narrow {
                size(px(NARROW), px(480.0))
            } else {
                size(px(760.0), px(420.0))
            };
            let (w, h) = (f32::from(dims.width), f32::from(dims.height));
            let (top, bottom) = (h - (BOTTOM_ROW + PILL) / 2.0, h - (BOTTOM_ROW - PILL) / 2.0);
            let mid = (top + bottom) / 2.0;
            let state = match scene {
                "update-idle" => UpdateState::Idle,
                "update-downloading" => UpdateState::Downloading(version),
                _ => UpdateState::Available(shot_release()),
            };
            // What it should say, all of it (`None`: no pill).
            let says: Option<&str> = match scene {
                "update-idle" => None,
                "update-downloading" => Some("Downloading v0.3.2\u{2026}"),
                "update-narrow" => Some("Update Available"),
                _ => Some("Update Available \u{b7} v0.3.2"),
            };
            let slot: Slot = Rc::new(RefCell::new(None));
            let keep = slot.clone();
            let build = move |window: &mut Window, cx: &mut App| -> AnyView {
                install_sidebar_shot(theme, cx);
                cx.set_global(Updates { state });
                let ws = cx.new(|cx| {
                    if narrow {
                        narrow_bar_workspace(window, cx)
                    } else {
                        switcher_workspace(window, cx)
                    }
                });
                *keep.borrow_mut() = Some(ws.clone());
                ws.into()
            };
            let n = format!("{scene}-{slug}");
            // The words' widths as the pill draws them: what it says, and "Update Available".
            let widths: Rc<RefCell<(f32, f32)>> = Rc::default();
            let act = {
                let n = n.clone();
                let widths = widths.clone();
                move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
                    cx.update_window(window, |_, window, _| {
                        let measure = |t: &str| text_width(t, FontWeight::MEDIUM, false, window);
                        *widths.borrow_mut() =
                            (measure(says.unwrap_or("")), measure("Update Available"));
                    })
                    .expect("measure the words");
                    let (said, _) = *widths.borrow();
                    let pill_w = 2.0 * PILL_PAD + PILL_ICON + PILL_GAP + said;
                    let on = point(px(w - PAD_END - pill_w / 2.0), px(mid));
                    if matches!(scene, "update-hover" | "update-downloading") {
                        cx.simulate_mouse_move(window, on, None, Modifiers::none());
                    }
                    if scene == "update-downloading" {
                        cx.simulate_click(window, on, Modifiers::none());
                        cx.run_until_parked();
                        let state = cx.read(|cx| cx.global::<Updates>().state.clone());
                        assert_eq!(
                            state,
                            UpdateState::Downloading(version),
                            "{n}: the click is ignored"
                        );
                        // And the pointer is put back over it, for the still.
                        cx.simulate_mouse_move(window, on, None, Modifiers::none());
                    }
                    slot.borrow_mut().take();
                }
            };
            let shot = render_with(&theme, dims, build, act);
            save_shot(scene, slug, &shot);

            let scale = shot.width as f32 / w;
            let at = |x: f32, y: f32| pixel_at(&shot, dims, x, y);
            let blue = |p: [u8; 3]| near(p, UPDATE_FILL) || near(p, UPDATE_HOVER);
            // Nowhere above the bar: not over the sidebar's footer, not anywhere.
            let above = (0..((h - BOTTOM_ROW) * scale) as usize)
                .step_by(2)
                .any(|dy| {
                    (0..shot.width as usize)
                        .step_by(2)
                        .any(|dx| blue(at(dx as f32 / scale, dy as f32 / scale)))
                });
            assert!(!above, "{n}: blue above the status bar");
            let pills: Vec<(f32, f32)> = runs_of(&shot, dims, mid, UPDATE_FILL)
                .into_iter()
                .chain(runs_of(&shot, dims, mid, UPDATE_HOVER))
                .collect();
            let Some(says) = says else {
                assert!(pills.is_empty(), "{n}: no pill, but blue at {pills:?}");
                continue;
            };
            // Its ends along its middle (the icon and words cut the run: first start, last end).
            let left = pills.iter().map(|r| r.0).fold(f32::MAX, f32::min);
            let right = pills.iter().map(|r| r.1).fold(0.0, f32::max);
            println!("ui-shots: {n}: pill {left}..{right}");
            assert!(
                (right - (w - PAD_END)).abs() <= 1.0,
                "{n}: the pill ends {PAD_END} from the right edge: {right}"
            );
            // Down the gap between its icon and its words: one unbroken `PILL` run, centred in
            // the bar.
            let x = left + PILL_PAD + PILL_ICON + PILL_GAP / 2.0;
            let rows: Vec<f32> = (0..(h * scale) as usize)
                .map(|dy| dy as f32 / scale)
                .filter(|&y| blue(at(x, y)))
                .collect();
            assert!(!rows.is_empty(), "{n}: no pill");
            let (first, last) = (rows[0], rows[rows.len() - 1] + 1.0 / scale);
            assert!(
                (first - top).abs() <= 0.5 && (last - bottom).abs() <= 0.5,
                "{n}: the pill spans {first}..{last}, expected {top}..{bottom}"
            );
            assert_eq!(
                rows.len(),
                (PILL * scale) as usize,
                "{n}: one {PILL} pt run"
            );
            let fill = if scene == "update-hover" {
                UPDATE_HOVER
            } else {
                UPDATE_FILL
            };
            assert!(
                near(at(x, mid), fill),
                "{n}: filled {fill:?}: {:?}",
                at(x, mid)
            );
            // The ink: any pixel far brighter than the blue (red over 128; the fills' is 0x1F
            // or 0x1A). Looked for inside the rounded ends, where the canvas doesn't show.
            let ys: Vec<f32> = (0..((PILL - 4.0) * scale) as usize)
                .map(|dy| top + 2.0 + dy as f32 / scale)
                .collect();
            let brightest = |x: f32| ys.iter().map(|&y| at(x, y)[0]).max().unwrap_or(0);
            let xs: Vec<f32> = (0..((right - left - 12.0) * scale) as usize)
                .map(|dx| left + 6.0 + dx as f32 / scale)
                .collect();
            let inked: Vec<f32> = xs.iter().copied().filter(|&x| brightest(x) > 128).collect();
            assert!(!inked.is_empty(), "{n}: no icon or words");
            let step = 1.0 / scale;
            let (w0, w1) = (inked[0], inked[inked.len() - 1] + step);
            // The icon: the first stretch of ink, up to the first clear gap of 3 pt or more.
            let icon_end = inked
                .windows(2)
                .find(|w| w[1] - w[0] >= 3.0)
                .map(|w| w[0] + step)
                .expect("a gap between the icon and the words");
            let words_start = inked.iter().copied().find(|&x| x > icon_end).unwrap();
            let (icon, gap) = (icon_end - w0, words_start - icon_end);
            let (said, plain) = *widths.borrow();
            println!(
                "ui-shots: {n}: icon {icon} pt, gap {gap} pt, ink {} pt for {said} pt of words, \
                 {} from the left, {} from the right",
                w1 - w0,
                w0 - left,
                right - w1
            );
            assert!(
                (w0 - left - PILL_PAD).abs() <= 1.5,
                "{n}: the icon starts {} in, expected {PILL_PAD}",
                w0 - left
            );
            assert!(
                (right - (w0 + PILL_ICON + PILL_GAP + said) - PILL_PAD).abs() <= 2.0,
                "{n}: the words end short of {PILL_PAD} from the right"
            );
            // The icon set's package (2026-11-20) keeps a margin inside its box: its ink is
            // three quarters of it or more.
            assert!(
                (PILL_ICON * 0.75..=PILL_ICON + 1.0).contains(&icon),
                "{n}: the icon's ink is {icon} pt wide, its box {PILL_ICON}"
            );
            // The words' own side bearing adds a little to the gap, and the icon's margin
            // inside its box up to a point and a half more.
            assert!(
                (PILL_GAP - 0.5..=PILL_GAP + 3.0).contains(&gap),
                "{n}: {gap} pt between the icon and the words, expected {PILL_GAP}"
            );
            let expected = PILL_ICON + PILL_GAP + said;
            assert!(
                ((w1 - w0) - expected).abs() <= 2.0,
                "{n}: ink {} pt wide, expected {expected} for {says:?}",
                w1 - w0
            );
            let white = |p: [u8; 3]| near(p, UPDATE_TEXT);
            let any_white = |x0: f32, x1: f32| {
                xs.iter()
                    .filter(|&&x| x >= x0 && x < x1)
                    .any(|&x| ys.iter().any(|&y| white(at(x, y))))
            };
            assert!(any_white(w0, icon_end), "{n}: the icon is white");
            assert!(
                any_white(words_start, words_start + plain),
                "{n}: the words are white"
            );
            if scene != "update-narrow" && scene != "update-downloading" {
                // The version part, after "Update Available": white at 75% over the blue, never
                // full white, but plainly drawn.
                let from = words_start + plain + 1.0;
                let faint: Vec<u8> = xs
                    .iter()
                    .filter(|&&x| x >= from && x < w1)
                    .map(|&x| brightest(x))
                    .collect();
                let most = faint.iter().copied().max().unwrap_or(0);
                println!("ui-shots: {n}: the version's brightest red {most}");
                assert!(
                    (150..=225).contains(&most),
                    "{n}: the version part's brightest red is {most}, expected about 199 (75% white)"
                );
            }
            ink.push((scene, w1 - w0));
        }
        let wide = |s: &str| ink.iter().find(|(n, _)| *n == s).map(|(_, w)| *w).unwrap();
        assert!(
            wide("update-narrow") + 20.0 < wide("update-available"),
            "{slug}: the narrow pill left its version out: {ink:?}"
        );
    }
}
