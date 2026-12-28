//! The right sidebar (M11g, M11h): the sidebar itself, its panel tabs and the Files panel.

use super::*;

/// This file, as `file!()` gives it (repo-relative under cargo): `registry::AREAS` pairs it with
/// `SCENES`, so `--changed` runs these scenes when this file changes.
pub(super) const FILE: &str = file!();

/// This area's scenes (`registry.rs` runs them in its `ORDER`).
pub(super) const SCENES: &[Scene] = &[
    Scene {
        name: "right-sidebar",
        run: right_sidebar_scenes,
        themes: Themes::Both,
        // Serial: (c) the slide still running right after the key (160 ms, real clock).
        serial: true,
        kind: Kind::Visual,
        sources: &[
            "crates/fuxx/src/right_sidebar/",
            "crates/fuxx/src/files_panel/",
            "crates/fuxx/src/sidebar_toggle.rs",
            "crates/fuxx/src/tab_bar.rs",
            "crates/fuxx-workspace/src/model/",
            "crates/fuxx-ui/src/platform/reduce_motion.rs",
        ],
    },
    Scene {
        name: "files",
        run: files_scenes,
        themes: Themes::Both,
        // Serial: (b) adds src/zz.rs to the shared Files fixture for a while.
        serial: true,
        kind: Kind::Visual,
        sources: &[
            "crates/fuxx/src/right_sidebar/",
            "crates/fuxx/src/files_panel/",
            "crates/fuxx/src/file_tree.rs",
            "crates/fuxx-git/src/status.rs",
            "crates/fuxx/src/file_tab/mod.rs",
            "crates/fuxx-workspace/src/model/",
            "crates/fuxx/src/tab_bar.rs",
        ],
    },
    Scene {
        name: "files-follow",
        run: files_follow_scenes,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: &[
            "crates/fuxx/src/right_sidebar/",
            "crates/fuxx/src/files_panel/",
            "crates/fuxx/src/file_tree.rs",
            "crates/fuxx-git/src/status.rs",
            "crates/fuxx/src/file_tab/mod.rs",
            "crates/fuxx-workspace/src/model/",
        ],
    },
    Scene {
        name: "right-panels",
        run: right_panel_scenes,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: &[
            "crates/fuxx/src/right_sidebar/",
            "crates/fuxx/src/files_panel/",
            "crates/fuxx/src/file_tree.rs",
            "crates/fuxx/src/changes_panel.rs",
            "crates/fuxx/src/activity_panel.rs",
        ],
    },
    Scene {
        name: "right-panel-comfortable",
        run: right_panel_comfortable_scenes,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: &[
            "crates/fuxx/src/right_sidebar/",
            "crates/fuxx/src/files_panel/",
            "crates/fuxx/src/changes_panel.rs",
            "crates/fuxx/src/graph_panel.rs",
            "crates/fuxx/src/activity_panel.rs",
        ],
    },
];

/// The right sidebar's button's centre, left of its pane's right edge: the buttons' room, then
/// half a button (M11al §4.6).
const RIGHT_SIDEBAR_FROM_EDGE: f32 = crate::tab_bar::BUTTONS_PAD + crate::tab_bar::BUTTON / 2.0;
/// The middle of a pane tab bar at the card's top (inside its 1 pt edge).
const BAR_MIDDLE: f32 = CARD_INSET
    + fuxx_ui::theme::tokens::size::HAIRLINE
    + fuxx_ui::theme::tokens::size::TAB_BAR / 2.0;

/// The right sidebar (M11g Task 4), over `tab_bar_workspace`'s two panes in a 1280 × 600
/// window with the left sidebar shown (the 290 pt default), in both themes:
/// - `right-sidebar-closed`: as a first run has it: no right sidebar; each pane's right-sidebar
///   icon (the far right of its bar) unlit.
/// - `right-sidebar-open`: open, 300 pt wide at the window's right; the icon lit (`ui.text` on
///   `ui.row_hover`) in every pane.
/// - `right-sidebar-resize`: open, its left edge dragged from x to x − 80: 80 pt wider.
///
/// Not shot: ⌥⌘\ opens it with a slide and closes it, and with Reduce motion on, without; the
/// icon in the right pane focuses that pane and opens it; it follows the focused terminal, and a
/// browser tab keeps the last one; ⌘W closes a tab and leaves the sidebar as it was.
fn right_sidebar_scenes() {
    use crate::workspace::{CloseSession, ToggleRightSidebar};
    use fuxx_ui::theme::tokens::size::HAIRLINE;
    use gpui::{KeyBinding, Modifiers, MouseButton};
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::Duration;

    let dims = size(px(1280.0), px(600.0));
    let (left, window_right) = (
        fuxx_ui::theme::tokens::size::SIDEBAR_DEFAULT_WIDTH,
        1280.0_f32,
    );
    for &(slug, name) in shot_themes() {
        let theme = shot_theme(name);
        let ui = theme.ui();
        let near = |p: [u8; 3], c: alacritty_terminal::vte::ansi::Rgb| {
            p.iter()
                .zip([c.r, c.g, c.b])
                .all(|(a, b)| a.abs_diff(b) <= 3)
        };
        assert_ne!(
            ui.sidebar_background, theme.background,
            "{slug}: told apart"
        );
        assert_ne!(ui.row_hover, ui.sidebar_background, "{slug}: told apart");
        for scene in [
            "right-sidebar-closed",
            "right-sidebar-open",
            "right-sidebar-resize",
        ] {
            let slot: Slot = Rc::new(RefCell::new(None));
            let keep = slot.clone();
            let build = move |window: &mut Window, cx: &mut App| -> AnyView {
                install_shot(theme, cx);
                let ws = cx.new(|cx| {
                    let mut ws = tab_bar_workspace(true, 0, window, cx);
                    ws.right_sidebar.hidden = scene == "right-sidebar-closed";
                    ws
                });
                *keep.borrow_mut() = Some(ws.clone());
                ws.into()
            };
            // Each pane's bar's right end, as laid out (the left one's: where the right one's bar
            // starts, less the hairline between them; the right one's: the right sidebar's
            // hairline when it's open, else inside the card's 1 pt edge, M11al).
            let edges: Rc<RefCell<Vec<f32>>> = Rc::default();
            let seen = edges.clone();
            let acting = slot.clone();
            let act = move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
                let ws = slotted(&acting);
                let n = format!("{scene}-{slug}");
                let none = Modifiers::none();
                let open = scene != "right-sidebar-closed";
                let panes = shown_panes(cx, &ws);
                assert_eq!(panes.len(), 2, "{n}: two panes");
                let second = tab_bounds(cx, &ws, panes[1], 0).expect("laid out");
                let pane_right = if open {
                    window_right - CARD_INSET - 300.0 - HAIRLINE
                } else {
                    window_right - CARD_INSET - 1.0
                };
                *seen.borrow_mut() = vec![
                    f32::from(second.left())
                        - fuxx_ui::theme::tokens::size::TABS_LEFT
                        - fuxx_ui::theme::tokens::size::HAIRLINE,
                    pane_right,
                ];
                cx.read(|cx| {
                    let ws = ws.read(cx);
                    assert_eq!(ws.right_sidebar.hidden, !open, "{n}");
                    assert_eq!(ws.right_sidebar.width, 300.0, "{n}: 300 pt by default");
                    assert!(ws.right_sidebar.slide.is_none(), "{n}: still");
                });
                if scene == "right-sidebar-resize" {
                    // The hairline at its left (971, its middle 971.5: the card's right at 1272
                    // less 300 and the line) taken and moved 80 left, then let go.
                    let line = window_right - CARD_INSET - 300.0 - HAIRLINE / 2.0;
                    let (from, to) = (
                        point(px(line), px(300.0)),
                        point(px(line - 80.0), px(300.0)),
                    );
                    cx.simulate_mouse_down(window, from, MouseButton::Left, none);
                    assert!(
                        cx.read(|cx| ws.read(cx).right_sidebar.resizing),
                        "{n}: taken"
                    );
                    cx.simulate_mouse_move(window, to, MouseButton::Left, none);
                    cx.simulate_mouse_up(window, to, MouseButton::Left, none);
                    cx.read(|cx| {
                        let ws = ws.read(cx);
                        assert_eq!(ws.right_sidebar.width, 380.0, "{n}: 80 pt wider");
                        assert!(!ws.right_sidebar.resizing, "{n}: let go");
                    });
                    seen.borrow_mut()[1] = window_right - CARD_INSET - 380.0 - HAIRLINE;
                    // The panes re-fit to the narrower area on the next frame.
                    cx.update_window(window, |_, window, _| window.refresh())
                        .expect("refresh");
                    cx.run_until_parked();
                    let second = tab_bounds(cx, &ws, panes[1], 0).expect("laid out");
                    seen.borrow_mut()[0] = f32::from(second.left())
                        - fuxx_ui::theme::tokens::size::TABS_LEFT
                        - fuxx_ui::theme::tokens::size::HAIRLINE;
                }
                acting.borrow_mut().take();
            };
            let path = shoot_with(scene, slug, &theme, dims, build.clone(), act.clone());
            println!("ui-shots: {}", path.display());
            let shot = render_with(&theme, dims, build, act);
            let n = format!("{scene}-{slug}");
            let at = |x: f32, y: f32| pixel_at(&shot, dims, x, y);
            let width = match scene {
                "right-sidebar-closed" => 0.0,
                "right-sidebar-open" => 300.0,
                _ => 380.0,
            };
            // The sidebar's body, low in the window, in the one card (M11al §3.2, §6.1): from the
            // hairline to the card's right, `CARD_INSET` from the window's right edge, its `side`
            // fill across its width; the 1 px `card_border` hairline left of it (its resize strip
            // centred on it), then the terminal.
            let y = 400.0;
            let card_right = window_right - CARD_INSET;
            let line = card_right - width - HAIRLINE;
            if width > 0.0 {
                for x in [card_right - width + 6.0, card_right - 6.0] {
                    let p = at(x, y);
                    assert!(near_by(p, ui.side, 3), "{n}: sidebar at {x}: {p:?}");
                }
                let x = window_right - CARD_INSET / 2.0;
                let p = at(x, y);
                assert!(is_canvas(p, &ui), "{n}: the card's inset at {x}: {p:?}");
                // (On the line: after a resize the pointer is still there, lighting it.)
                let p = at(line + HAIRLINE / 2.0, y);
                if scene == "right-sidebar-resize" {
                    // A quiet line (M11x, your ask: the blue one was "ugly"): faint text at
                    // half strength over the hairline, never the accent.
                    let want = super::panes::quiet_line(
                        [ui.card_border.r, ui.card_border.g, ui.card_border.b],
                        &ui,
                    );
                    let close = p
                        .iter()
                        .zip([want.r, want.g, want.b])
                        .all(|(a, b)| a.abs_diff(b) <= 6);
                    assert!(close, "{n}: the hovered line: {p:?}, want {want:?}");
                    assert!(!near(p, ui.accent), "{n}: the line is the accent");
                } else {
                    assert!(
                        near(p, ui.card_border),
                        "{n}: the hairline at {line}: {p:?}"
                    );
                }
                let p = at(line - 6.0, y);
                assert!(near(p, theme.background), "{n}: the pane left of it: {p:?}");
            } else {
                let p = at(card_right - 6.0, y);
                assert!(
                    near_by(p, theme.background, 3),
                    "{n}: no right sidebar: {p:?}"
                );
                let p = at(window_right - CARD_INSET / 2.0, y);
                assert!(
                    is_canvas(p, &ui),
                    "{n}: the inset at the window's edge: {p:?}"
                );
            }
            // Every pane's icon: lit (the hover fill beside the icon, the icon in the text
            // colour) while open; else on the bar (the card: no fill, M11al), faint. (The icon
            // is Lucide's outline panel-right since 2026-11-20: its ink is read as the pixel
            // nearest the colour anywhere in its box.)
            let scale = shot.width as f32 / f32::from(dims.width);
            // The button is the top-right bar's alone since 2026-11-20 (critique issue 4): the
            // rightmost pane's here (both panes reach the top); in the other's bar that place
            // holds Split Down (or, narrow, the tabs: batch 3, chore 1), never lit. Since chore
            // 2026-12-08 an open sidebar has it at its strip's right end instead, lit, and no
            // pane's bar has it (the rightmost's last button is Split Down, unlit).
            let half = crate::tab_bar::BUTTON_ICON / 2.0;
            let ink_off = |centre: f32, c: alacritty_terminal::vte::ansi::Rgb| {
                let mut best = u32::MAX;
                let (x0, x1) = ((centre - half) * scale, (centre + half) * scale);
                let (y0, y1) = ((BAR_MIDDLE - half) * scale, (BAR_MIDDLE + half) * scale);
                for dy in y0 as usize..y1 as usize {
                    for dx in x0 as usize..x1 as usize {
                        let p = at(dx as f32 / scale, dy as f32 / scale);
                        let d = p
                            .iter()
                            .zip([c.r, c.g, c.b])
                            .map(|(a, b)| a.abs_diff(b) as u32)
                            .max()
                            .unwrap_or(0);
                        best = best.min(d);
                    }
                }
                best
            };
            // Inside a button centred at `centre`, left of its icon.
            let beside = |centre: f32| at(centre - crate::tab_bar::BUTTON / 2.0 + 2.0, BAR_MIDDLE);
            let rightmost = edges.borrow().iter().copied().fold(f32::MIN, f32::max);
            for (i, right) in edges.borrow().iter().enumerate() {
                let centre = right - RIGHT_SIDEBAR_FROM_EDGE;
                assert!(*right > left, "{n}: pane {i}'s edge {right}");
                let fill = beside(centre);
                if *right < rightmost || width > 0.0 {
                    assert!(
                        !near(fill, ui.card_hover),
                        "{n}: pane {i}'s last button unlit: {fill:?}"
                    );
                    continue;
                }
                assert!(near(fill, ui.card), "{n}: pane {i} unlit: {fill:?}");
                // (A thin stroke's darkest pixel is antialiased a little: within 16. A faint one
                // never reaches the lit colour; a lit one's edges pass through faint shades.)
                let off = ink_off(centre, ui.text_faint);
                assert!(off <= 16, "{n}: pane {i} icon faint ({off} off)");
                let lit = ink_off(centre, ui.text);
                assert!(
                    off < lit,
                    "{n}: pane {i} icon faint, not lit ({off}, {lit})"
                );
            }
            if width > 0.0 {
                let centre =
                    card_right - crate::right_sidebar::SWITCH_SIDE - crate::tab_bar::BUTTON / 2.0;
                let fill = beside(centre);
                assert!(
                    near(fill, ui.card_hover),
                    "{n}: the strip's toggle lit: {fill:?}"
                );
                let off = ink_off(centre, ui.text);
                assert!(off <= 16, "{n}: the strip's toggle icon lit ({off} off)");
            }
        }

        // Acting on it (not shot): the key, Reduce motion, the icon, following, ⌘W.
        for still in [false, true] {
            let slot: Slot = Rc::new(RefCell::new(None));
            let keep = slot.clone();
            let build = move |window: &mut Window, cx: &mut App| -> AnyView {
                install_shot(theme, cx);
                cx.set_reduce_motion(still);
                let ws = cx.new(|cx| tab_bar_workspace(true, 0, window, cx));
                *keep.borrow_mut() = Some(ws.clone());
                ws.into()
            };
            let act = move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
                let ws = slotted(&slot);
                let n = format!(
                    "right-sidebar-act-{slug}{}",
                    if still { "-still" } else { "" }
                );
                let none = Modifiers::none();
                // As main.rs binds them.
                cx.update(|cx| {
                    cx.bind_keys([
                        KeyBinding::new("alt-cmd-\\", ToggleRightSidebar, None),
                        KeyBinding::new("cmd-w", CloseSession, None),
                    ])
                });
                let state = |cx: &mut VisualTestAppContext| {
                    cx.read(|cx| {
                        let rs = &ws.read(cx).right_sidebar;
                        (rs.hidden, rs.slide.map(|s| s.showing))
                    })
                };
                let frame = |cx: &mut VisualTestAppContext| {
                    cx.update_window(window, |_, window, _| window.refresh())
                        .expect("refresh");
                    cx.run_until_parked();
                };
                assert!(state(cx).0, "{n}: closed at first");
                cx.simulate_keystrokes(window, "alt-cmd-\\");
                let slide = if still { None } else { Some(true) };
                assert_eq!(state(cx), (false, slide), "{n}: ⌥⌘\\ opens it");
                cx.simulate_keystrokes(window, "alt-cmd-\\");
                let slide = if still { None } else { Some(false) };
                assert_eq!(state(cx), (true, slide), "{n}: and closes it");
                // Once it has slid away, the right pane's icon: that pane takes the focus and
                // the sidebar opens.
                prof::sleep(crate::sidebar_toggle::SLIDE + Duration::from_millis(30));
                frame(cx);
                assert_eq!(state(cx), (true, None), "{n}: slid away");
                let panes = shown_panes(cx, &ws);
                let icon = point(
                    px(window_right - CARD_INSET - 1.0 - RIGHT_SIDEBAR_FROM_EDGE),
                    px(BAR_MIDDLE),
                );
                cx.simulate_click(window, icon, none);
                cx.read(|cx| {
                    let ws = ws.read(cx);
                    assert_eq!(ws.model.focused_pane(), Some(panes[1]), "{n}: its pane");
                    assert!(!ws.right_sidebar.hidden, "{n}: the icon opens it");
                });
                frame(cx);
                // It follows the focused terminal: tests, in the right pane.
                let id_of = |cx: &mut VisualTestAppContext, name: &str| {
                    cx.read(|cx| {
                        let ws = ws.read(cx);
                        ws.sessions
                            .items()
                            .iter()
                            .find(|s| s.label() == name)
                            .map(|s| s.id)
                    })
                };
                let tests = id_of(cx, "tests");
                let followed = |cx: &mut VisualTestAppContext| {
                    cx.read(|cx| {
                        let ws = ws.read(cx);
                        (ws.right_sidebar.followed, ws.right_sidebar_folder(cx))
                    })
                };
                let api_folder = Some((PathBuf::from(API), false));
                assert_eq!(
                    followed(cx),
                    (tests, api_folder.clone()),
                    "{n}: tests' folder"
                );
                // The left pane's browser tab shown (as a click on it does; the narrowed pane's
                // row scrolls it under the buttons): still tests'.
                let select = |cx: &mut VisualTestAppContext, i: usize| {
                    cx.update_window(window, |_, window, cx| {
                        ws.update(cx, |ws, cx| {
                            let tab = ws.model.pane(panes[0]).expect("the pane").tabs[i].id;
                            ws.select_tab(tab, window, cx)
                        })
                    })
                    .expect("select");
                    frame(cx);
                };
                select(cx, 3);
                let focused_terminal = cx.read(|cx| ws.read(cx).focused_terminal());
                assert_eq!(focused_terminal, None, "{n}: the browser tab is shown");
                assert_eq!(followed(cx).0, tests, "{n}: keeps the last terminal");
                // api shown: it's followed.
                select(cx, 0);
                assert_eq!(followed(cx).0, id_of(cx, "api"), "{n}: follows api");
                // ⌘W: api's tab closes; the sidebar stays open, as wide.
                cx.simulate_keystrokes(window, "cmd-w");
                cx.read(|cx| {
                    let ws = ws.read(cx);
                    assert_eq!(
                        ws.sessions.position(|s| s.label() == "api"),
                        None,
                        "{n}: ⌘W"
                    );
                    assert!(!ws.right_sidebar.hidden, "{n}: still open");
                    assert_eq!(ws.right_sidebar.width, 300.0, "{n}: as wide");
                });
                // Its toggle at the strip's right end (chore 2026-12-08) closes it: once the
                // sidebar has slid in (opened by the icon above; mid-slide the toggle isn't at
                // its place yet).
                prof::sleep(crate::sidebar_toggle::SLIDE + Duration::from_millis(30));
                frame(cx);
                let sliding = cx.read(|cx| ws.read(cx).right_sidebar.slide.is_some());
                assert!(!sliding, "{n}: slid in");
                let toggle = point(
                    px(window_right
                        - CARD_INSET
                        - crate::right_sidebar::SWITCH_SIDE
                        - crate::tab_bar::BUTTON / 2.0),
                    px(BAR_MIDDLE),
                );
                // (Hovered first, as a pointer would: the hover redraws the button.)
                cx.simulate_mouse_move(window, toggle, None, none);
                frame(cx);
                cx.simulate_click(window, toggle, none);
                let hidden = cx.read(|cx| ws.read(cx).right_sidebar.hidden);
                assert!(hidden, "{n}: the strip's toggle closes it");
                slot.borrow_mut().take();
            };
            render_with(&theme, dims, build, act);
            let still = if still { "-still" } else { "" };
            println!("ui-shots: right-sidebar-act-{slug}{still} ok");
        }
    }
}

/// The Files panel's fixture folder (under the temp folder; written, never read back as the
/// user's): docs/ (guide.md), src/ (main.rs, new.rs, util/a.rs), Cargo.toml, README.md and
/// notes.txt. Its real path (the temp folder is a link on macOS).
///
/// The scenes that use it may run in shards side by side, so a file is written only when it is
/// missing or reads differently, and then whole (to a file beside the fixture, moved in): a file
/// tab open on it in another process never sees it change, nor reads half of it. Its "edited …"
/// age is then the fixture's (`changes-click` and `files-follow` show it).
pub(super) fn files_fixture() -> PathBuf {
    const TEXT: &str = "fn main() {}\n";
    let root = fuxx_base::test_temp::dir("fuxx-ui-shots-files");
    for folder in ["docs", "src/util"] {
        std::fs::create_dir_all(root.join(folder)).expect("the fixture's folders");
    }
    // Made by the `files` scene (serial: no other scene runs then), which removes it; gone if a
    // failed run left it.
    std::fs::remove_file(root.join("src/zz.rs")).ok();
    for file in [
        "docs/guide.md",
        "src/main.rs",
        "src/new.rs",
        "src/util/a.rs",
        "Cargo.toml",
        "README.md",
        "notes.txt",
    ] {
        let path = root.join(file);
        if std::fs::read_to_string(&path).is_ok_and(|text| text == TEXT) {
            continue;
        }
        let fresh = fuxx_base::test_temp::dir("fuxx-ui-shots-files-fresh");
        std::fs::write(&fresh, TEXT).expect("the fixture's files");
        std::fs::rename(&fresh, &path).expect("the fixture's files");
    }
    std::fs::canonicalize(&root).unwrap_or(root)
}

/// The fixture's tree as the panel builds it for a terminal in its src/ (listed from the disk,
/// no git): src open and selected (with `util` open too when `open_util`), and a made-up mark
/// map: main.rs and README.md modified, new.rs added, old.rs deleted (so not on the disk).
fn files_tree(root: &std::path::Path, open_util: bool) -> crate::file_tree::FileTree {
    use crate::file_tree::{CAP, FileTree};
    use fuxx_git::status::{Mark, list_dir};
    use std::collections::HashMap;

    let mut tree = FileTree::new(root.to_path_buf(), Some(PathBuf::from("src")));
    let mut folders = tree.wanted();
    if open_util {
        folders.push(PathBuf::from("src/util"));
    }
    for rel in folders {
        let (entries, more) = list_dir(&root.join(&rel), CAP);
        tree.expand(rel, entries, more);
    }
    tree.set_marks(HashMap::from([
        (PathBuf::from("src/main.rs"), Mark::Modified),
        (PathBuf::from("src/new.rs"), Mark::Added),
        (PathBuf::from("old.rs"), Mark::Deleted),
        (PathBuf::from("README.md"), Mark::Modified),
    ]));
    tree
}

/// The Files panel (M11g Task 5) in the right sidebar, on `files_fixture` (no git: a made-up
/// mark map), beside a terminal in its src/, in a 1100 × 560 window, in both themes:
/// - `files`: the left sidebar shown, util open too. The tree: docs, src (open, selected, `M`:
///   it holds a modified and an added file), util (open), a.rs, main.rs (`M`, blue), new.rs
///   (`A`, green), Cargo.toml, notes.txt, old.rs (`D`, red: gone from the disk), README.md
///   (`M`). The panel's header row is level with the pane's tab bar, at the top. M11i: folder
///   icons in the dim text colour (open for src and util), file icons tinted by type (.rs
///   red, .toml cyan, .txt and .md dim), indent guides at depth 1 and 2, none at depth 0.
/// - `files-filter`: "main" typed in the filter box: src and main.rs only.
/// - `files-bare`: the left sidebar hidden: the header row is still level with the tab bar,
///   both under the 52 pt band.
/// - `files-header` (M11i): the root header above the filter: ▾, the root's name, collapse
///   all at the right, and the root's path under them, its start cut at the 300 pt sidebar.
///   After a click on collapse all, every folder is closed (the selection on src).
/// - `files-header-collapsed`: then a click on the name: the root folds away (▸), the filter
///   and the tree are gone; a click again brings them back (every folder still closed), and a
///   third folds it away again for the shot.
///
/// Not shot: in the tree, ↓ → ← ↑ and Return move, open and close; a click on main.rs opens its
/// file tab, which takes the keyboard; Esc in the tree gives the keyboard back to the pane;
/// with the filter box focused, ⌥⌘\ closes the sidebar and the terminal takes the keyboard.
fn files_scenes() {
    use crate::files_panel::{FILE_ROW, FILTER_BAND, LIST_TOP};
    use fuxx_git::status::Mark;
    use fuxx_text::row_map::FileMode;
    use fuxx_ui::components::panel_kit::{EDGE, HEADER, HEADER_PAD_RIGHT, mark_color};
    use fuxx_ui::theme::tokens::size::{HAIRLINE, TAB_BAR};
    use gpui::{Focusable, Modifiers};
    use std::cell::RefCell;
    use std::rc::Rc;

    let dims = size(px(1100.0), px(560.0));
    let window_right = 1100.0_f32;
    // Inside the one card (M11al §3.2): the panel from the hairline to the card's right, 300
    // wide; its header 1 pt under the card's top (under the strip, or the band).
    let sidebar_left = right_panel_left(window_right, 300.0);
    let card_top = CARD_INSET + HAIRLINE;
    let root = files_fixture();
    let rows_of = |cx: &mut VisualTestAppContext, ws: &gpui::Entity<Workspace>| {
        cx.read(|cx| {
            let files = &ws.read(cx).panels.files;
            let rows = files.rows.iter().filter(|r| r.more.is_none());
            rows.map(|r| r.rel.display().to_string())
                .collect::<Vec<_>>()
        })
    };
    for &(slug, name) in shot_themes() {
        let theme = shot_theme(name);
        let ui = theme.ui();
        let near = |p: [u8; 3], c: alacritty_terminal::vte::ansi::Rgb, by: u8| {
            p.iter()
                .zip([c.r, c.g, c.b])
                .all(|(a, b)| a.abs_diff(b) <= by)
        };
        let build_for = |bare: bool, open_util: bool, slot: Slot| {
            let root = root.clone();
            move |window: &mut Window, cx: &mut App| -> AnyView {
                install_shot(theme, cx);
                cx.bind_keys(crate::key_bindings());
                let ws = cx.new(|cx| {
                    let mut ws = Workspace::for_shots(window, cx);
                    ws.sidebar.hint_dismissed = true;
                    ws.sidebar.hidden = bare;
                    ws.right_sidebar.hidden = false;
                    let src = root.join("src");
                    ws.open_shot_session("api", &src, SHELL_TEXT, None, window, cx);
                    let tree = files_tree(&root, open_util);
                    ws.panels.files.show_for_shots(tree);
                    ws
                });
                *slot.borrow_mut() = Some(ws.clone());
                ws.into()
            }
        };
        let frame = |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
            cx.update_window(window, |_, window, _| window.refresh())
                .expect("refresh");
            cx.run_until_parked();
        };
        let tree_rows = [
            "docs",
            "src",
            "src/util",
            "src/main.rs",
            "src/new.rs",
            "Cargo.toml",
            "notes.txt",
            "old.rs",
            "README.md",
        ];

        for scene in ["files", "files-filter", "files-bare"] {
            let bare = scene == "files-bare";
            // The header row's top: under the strip, the left sidebar shown or hidden
            // (2026-11-20: no band over the card).
            let top = card_top;
            let slot: Slot = Rc::new(RefCell::new(None));
            let open_util = scene == "files";
            let build = build_for(bare, open_util, slot.clone());
            let tab_top: Rc<RefCell<Option<f32>>> = Rc::default();
            let seen = tab_top.clone();
            let act = move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
                let ws = slotted(&slot);
                let n = format!("{scene}-{slug}");
                frame(cx, window);
                let mut rows = tree_rows.to_vec();
                if open_util {
                    rows.insert(3, "src/util/a.rs");
                }
                assert_eq!(rows_of(cx, &ws), rows, "{n}: the tree");
                let pane = cx.read(|cx| ws.read(cx).model.focused_pane().expect("a pane"));
                let tab = tab_bounds(cx, &ws, pane, 0).expect("the tab laid out");
                *seen.borrow_mut() = Some(f32::from(tab.top()));
                if scene == "files-filter" {
                    let field = point(
                        px(sidebar_left + 60.0),
                        px(top + TAB_BAR + HEADER + FILTER_BAND / 2.0),
                    );
                    cx.simulate_click(window, field, Modifiers::none());
                    let typing = cx
                        .update_window(window, |_, window, cx| {
                            let ws = ws.read(cx);
                            let input = ws.panels.files.input.clone().expect("the box");
                            input.focus_handle(cx).is_focused(window)
                        })
                        .expect("read");
                    assert!(typing, "{n}: a click in the box focuses it");
                    cx.simulate_input(window, "main");
                    frame(cx, window);
                    assert_eq!(
                        rows_of(cx, &ws),
                        ["src", "src/main.rs"],
                        "{n}: main.rs with its folder"
                    );
                }
                slot.borrow_mut().take();
            };
            let path = shoot_with(scene, slug, &theme, dims, build.clone(), act.clone());
            println!("ui-shots: {}", path.display());
            let shot = render_with(&theme, dims, build, act);
            let n = format!("{scene}-{slug}");
            let at = |x: f32, y: f32| pixel_at(&shot, dims, x, y);
            // The header row lines up with the pane's tab bar: same top (its tabs in its
            // middle, M11al), and its bottom edge where the bar ends.
            let bar_top =
                tab_top.borrow().expect("the tab's top") - (TAB_BAR - crate::tab_bar::TAB) / 2.0;
            assert!(
                (bar_top - top).abs() < 0.5,
                "{n}: the tab bar at {bar_top}, not {top}"
            );
            // M11h: the strip holds the panel switch; since M11al Task 5 it has no fill of its
            // own (the panel's `side` shows in its padding, left of the track) and the pane tab
            // bars' `card_border` line along its bottom; the panel's `side` right below (§6.1,
            // §6.2).
            // (Left of the track, which starts `SWITCH_SIDE` in.)
            let inside = at(
                sidebar_left + crate::right_sidebar::SWITCH_SIDE / 2.0,
                top + TAB_BAR / 2.0,
            );
            assert!(near(inside, ui.side, 3), "{n}: the strip: {inside:?}");
            let edge = at(sidebar_left + 250.0, top + TAB_BAR - 0.5);
            assert!(
                near(edge, ui.card_border, 3),
                "{n}: the line under the strip: {edge:?}"
            );
            let below = at(sidebar_left + 250.0, top + TAB_BAR + 0.5);
            assert!(
                near(below, ui.side, 3),
                "{n}: the panel under it: {below:?}"
            );
            // Each row's mark colour, somewhere along its name and letter (drawn in it), right
            // of its icon.
            let list_top = top + TAB_BAR + HEADER + FILTER_BAND + LIST_TOP;
            let depths: &[usize] = match scene {
                "files" => &[0, 0, 1, 2, 1, 1, 0, 0, 0, 0],
                "files-filter" => &[0, 1],
                _ => &[0, 0, 1, 1, 1, 0, 0, 0, 0],
            };
            // A row's icon box (M11v part 4): on the 22 pt edge (the pill `PILL_INSET` in, its
            // padding `PILL_PAD`; M11al §6.5), 16 pt a level, no chevron column.
            let edge = fuxx_ui::components::panel_kit::PILL_INSET
                + fuxx_ui::components::panel_kit::PILL_PAD;
            let icon_left = |row: usize| sidebar_left + edge + depths[row] as f32 * 16.0;
            let ink_in = |row: usize, x0: f32, x1: f32, c: alacritty_terminal::vte::ansi::Rgb| {
                let y0 = list_top + row as f32 * FILE_ROW;
                let steps = ((x1 - x0) * 2.0) as usize;
                (4..(FILE_ROW as usize * 2 - 4)).any(|dy| {
                    let y = y0 + dy as f32 * 0.5;
                    (0..steps).any(|dx| near(at(x0 + dx as f32 * 0.5, y), c, 24))
                })
            };
            let inked = |row: usize, c: alacritty_terminal::vte::ansi::Rgb| {
                let x0 = icon_left(row) + 12.0 + 1.0;
                ink_in(row, x0, sidebar_left + 290.0, c)
            };
            let (m, a, d) = (
                mark_color(Mark::Modified, &theme),
                mark_color(Mark::Added, &theme),
                mark_color(Mark::Deleted, &theme),
            );
            let expect: Vec<(usize, Option<alacritty_terminal::vte::ansi::Rgb>)> = match scene {
                "files-filter" => vec![(0, Some(m)), (1, Some(m))],
                "files" => vec![
                    (0, None),
                    (1, Some(m)),
                    (3, None),
                    (4, Some(m)),
                    (5, Some(a)),
                    (7, None),
                    (8, Some(d)),
                    (9, Some(m)),
                ],
                _ => vec![
                    (0, None),
                    (1, Some(m)),
                    (3, Some(m)),
                    (4, Some(a)),
                    (6, None),
                    (7, Some(d)),
                    (8, Some(m)),
                ],
            };
            for (row, colour) in expect {
                match colour {
                    Some(c) => assert!(inked(row, c), "{n}: row {row} in {c:?}"),
                    None => {
                        for c in [m, a, d] {
                            assert!(!inked(row, c), "{n}: row {row} unmarked, has {c:?}");
                        }
                    }
                }
            }
            if scene != "files" {
                continue;
            }
            // The icons chore (2026-12-04): each row its kind's logo, in its own colours (each
            // logo's main fill; Cargo.toml's red is the same in its light variant). The changed
            // files' names and letters keep their git colours.
            let rgb = |v: u32| alacritty_terminal::vte::ansi::Rgb {
                r: (v >> 16) as u8,
                g: (v >> 8) as u8,
                b: v as u8,
            };
            let icon = |row: usize, c| ink_in(row, icon_left(row), icon_left(row) + 16.0, c);
            for (row, what, logo) in [
                (0, "docs", 0x0277bd),
                (1, "src (open)", 0x4caf50),
                (2, "util (open)", 0x8d6e63),
                (3, "a.rs", 0xff7043),
                (4, "main.rs", 0xff7043),
                (6, "Cargo.toml", 0xef5350),
                (7, "notes.txt", 0x42a5f5),
                (9, "README.md", 0x42a5f5),
            ] {
                assert!(icon(row, rgb(logo)), "{n}: {what}'s logo");
            }
            // An open folder's icon differs from a closed one's, in its 16 pt box (`(FILE_ROW - 16) / 2`
            // down the row). (No triangles, part 4: the icon alone says open or closed.)
            // (Since the icons chore: their logos' pixels differ.)
            let ink = |row: usize| {
                let top = list_top + row as f32 * FILE_ROW + (FILE_ROW - 16.0) / 2.0;
                (0..16 * 16)
                    .map(|k| {
                        let (x, y) = (k % 16, k / 16);
                        at(icon_left(row) + x as f32 + 0.5, top + y as f32 + 0.5)
                    })
                    .collect::<Vec<_>>()
            };
            assert_ne!(ink(1), ink(0), "{n}: src open, docs closed");
            // Indent guides: 1 pt in `guide` at each level above the row, at the middle of
            // that level's icon (`edge` + 8 + 16 d), the row's full height; none at the
            // top level. (It spans x - 0.5 to x + 0.5: on a 1x shot it lands on one side.)
            let guide_at = |row: usize, x: f32| {
                let y0 = list_top + row as f32 * FILE_ROW;
                [x - 1.0, x].iter().any(|&x| {
                    [0.5, FILE_ROW / 2.0, FILE_ROW - 0.5]
                        .iter()
                        .all(|dy| near(at(sidebar_left + x, y0 + dy), ui.guide, 3))
                })
            };
            // Part 4: a level's guide runs down the middle of that level's icon box: 12 pt
            // in, 16 pt a level, 8 pt to its middle.
            // (The icon 12 pt since 2026-11-22: its middle 6 in; the Files tree's 14 since the fold motion chore.)
            let mid = crate::files_panel::FILE_ICON / 2.0;
            for row in [2, 3, 4, 5] {
                assert!(guide_at(row, edge + mid), "{n}: row {row}'s depth-1 guide");
            }
            assert!(guide_at(3, edge + 16.0 + mid), "{n}: a.rs's depth-2 guide");
            assert!(
                !guide_at(4, edge + 16.0 + mid),
                "{n}: main.rs is at depth 1"
            );
            for row in [6, 7, 9] {
                assert!(
                    !guide_at(row, edge + 8.0),
                    "{n}: no guide at the top level ({row})"
                );
            }
        }

        // M11i: the root header; collapse all, then the root folded away.
        for scene in ["files-header", "files-header-collapsed"] {
            let fold = scene == "files-header-collapsed";
            let slot: Slot = Rc::new(RefCell::new(None));
            let build = build_for(false, true, slot.clone());
            let header_top = card_top + TAB_BAR;
            // One line, centred in the plain header row (the designer's redesign); Collapse all
            // a 26 pt button `HEADER_PAD_RIGHT` in from the panel's right.
            let line_one = header_top + HEADER / 2.0;
            let button = point(
                px(right_panel_right(window_right) - HEADER_PAD_RIGHT - 13.0),
                px(line_one),
            );
            let name = point(px(sidebar_left + 60.0), px(line_one));
            let act = move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
                let ws = slotted(&slot);
                let n = format!("{scene}-{slug}");
                let none = Modifiers::none();
                frame(cx, window);
                let state = |cx: &mut VisualTestAppContext| {
                    cx.read(|cx| {
                        let tree = ws.read(cx).panels.files.tree.as_ref();
                        let tree = tree.expect("the tree");
                        let selected = tree.selected().map(|s| s.display().to_string());
                        (tree.expanded_set(), selected)
                    })
                };
                cx.simulate_click(window, button, none);
                frame(cx, window);
                assert_eq!(
                    rows_of(cx, &ws),
                    [
                        "docs",
                        "src",
                        "Cargo.toml",
                        "notes.txt",
                        "old.rs",
                        "README.md"
                    ],
                    "{n}: collapse all closes every folder"
                );
                let (memory, selected) = state(cx);
                assert!(memory.expanded.is_empty(), "{n}: none open: {memory:?}");
                assert!(!memory.root_collapsed, "{n}: the root stays open");
                assert_eq!(selected.as_deref(), Some("src"), "{n}: the selection");
                if fold {
                    cx.simulate_click(window, name, none);
                    frame(cx, window);
                    assert!(rows_of(cx, &ws).is_empty(), "{n}: the tree is hidden");
                    assert!(state(cx).0.root_collapsed, "{n}: folded away");
                    // A click again: back, its folders as they were (all closed).
                    cx.simulate_click(window, name, none);
                    frame(cx, window);
                    assert_eq!(rows_of(cx, &ws).len(), 6, "{n}: back");
                    cx.simulate_click(window, name, none);
                    frame(cx, window);
                    assert!(rows_of(cx, &ws).is_empty(), "{n}: and away again");
                }
                // The pointer away over the pane: no hover or tooltip in the shot.
                cx.simulate_mouse_move(window, point(px(500.0), px(300.0)), None, none);
                frame(cx, window);
                slot.borrow_mut().take();
            };
            let path = shoot_with(scene, slug, &theme, dims, build.clone(), act.clone());
            println!("ui-shots: {}", path.display());
            let shot = render_with(&theme, dims, build, act);
            let n = format!("{scene}-{slug}");
            let at = |x: f32, y: f32| pixel_at(&shot, dims, x, y);
            let has = |x0: f32, x1: f32, y0: f32, y1: f32, c, by| {
                let (w, h) = (((x1 - x0) * 2.0) as usize, ((y1 - y0) * 2.0) as usize);
                (0..h).any(|dy| {
                    (0..w).any(|dx| near(at(x0 + dx as f32 * 0.5, y0 + dy as f32 * 0.5), c, by))
                })
            };
            // One line, centred in the plain header row (the designer's redesign): the name in
            // the text colour on the 12 pt `EDGE` (its path is in its tooltip), Collapse all's
            // icon in a 26 pt button `HEADER_PAD_RIGHT` from the right.
            let line_top = header_top + (HEADER - 20.0) / 2.0;
            let (left, right) = (
                sidebar_left + EDGE,
                right_panel_right(window_right) - HEADER_PAD_RIGHT,
            );
            assert!(
                has(left, left + 140.0, line_top, line_top + 20.0, ui.text, 24),
                "{n}: the root's name"
            );
            assert!(
                !has(
                    left,
                    left + 200.0,
                    line_top + 21.0,
                    header_top + HEADER - 1.0,
                    ui.text_faint,
                    12
                ),
                "{n}: no path line under the name"
            );
            assert!(
                has(
                    right - 26.0,
                    right,
                    line_top,
                    line_top + 20.0,
                    ui.text_faint,
                    24
                ) || has(
                    right - 26.0,
                    right,
                    line_top,
                    line_top + 20.0,
                    ui.text_dim,
                    24
                ),
                "{n}: the collapse all button"
            );
            let filter_middle = header_top + HEADER + FILTER_BAND / 2.0;
            let filter_box = (0..548)
                .map(|i| sidebar_left + 6.0 + i as f32 * 0.5)
                .any(|x| !near(at(x, filter_middle), ui.side, 3));
            if fold {
                // Only the header: no filter box, no rows under it.
                assert!(!filter_box, "{n}: no filter box");
                let rows_top = header_top + HEADER;
                assert!(
                    !has(
                        sidebar_left + 2.0,
                        right,
                        rows_top,
                        rows_top + 120.0,
                        ui.text,
                        24
                    ),
                    "{n}: no rows"
                );
            } else {
                assert!(filter_box, "{n}: the filter box under the header");
            }
        }

        // Keys, a click, Esc (not shot).
        let slot: Slot = Rc::new(RefCell::new(None));
        let build = build_for(false, false, slot.clone());
        let root_for = root.clone();
        let act = move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
            let ws = slotted(&slot);
            let n = format!("files-keys-{slug}");
            let none = Modifiers::none();
            frame(cx, window);
            let list_top = card_top + TAB_BAR + HEADER + FILTER_BAND + LIST_TOP;
            let row_at = |i: usize| {
                point(
                    px(sidebar_left + 80.0),
                    px(list_top + (i as f32 + 0.5) * FILE_ROW),
                )
            };
            let selected = |cx: &mut VisualTestAppContext| {
                cx.read(|cx| {
                    let files = &ws.read(cx).panels.files;
                    let tree = files.tree.as_ref().expect("the tree");
                    tree.selected().map(|s| s.display().to_string())
                })
            };
            let panel_keys = |cx: &mut VisualTestAppContext| {
                cx.update_window(window, |_, window, cx| {
                    let focus = ws.read(cx).panels.files.focus.clone().expect("its focus");
                    (focus.is_focused(window), focus.contains_focused(window, cx))
                })
                .expect("read")
            };
            // A click below the rows (still inside the card, which ends before row 12 at the
            // 32 pt `FILE_ROW`): the panel takes the keyboard.
            cx.simulate_click(window, row_at(10), none);
            assert_eq!(
                panel_keys(cx),
                (true, true),
                "{n}: the tree has the keyboard"
            );
            assert_eq!(
                selected(cx).as_deref(),
                Some("src"),
                "{n}: the terminal's folder"
            );
            cx.simulate_keystrokes(window, "down");
            assert_eq!(selected(cx).as_deref(), Some("src/util"), "{n}: ↓");
            cx.simulate_keystrokes(window, "right");
            frame(cx, window);
            let rows = rows_of(cx, &ws);
            assert!(
                rows.contains(&"src/util/a.rs".to_string()),
                "{n}: → lists util: {rows:?}"
            );
            cx.simulate_keystrokes(window, "left");
            frame(cx, window);
            assert!(
                !rows_of(cx, &ws).contains(&"src/util/a.rs".to_string()),
                "{n}: ← closes it"
            );
            cx.simulate_keystrokes(window, "up enter");
            frame(cx, window);
            assert_eq!(selected(cx).as_deref(), Some("src"), "{n}: ↑");
            assert!(
                !rows_of(cx, &ws).contains(&"src/main.rs".to_string()),
                "{n}: Return closes src"
            );
            // A file made in src while it was closed (by an agent, say): Return opens src from
            // its kept listing and lists it again, so the file shows (Task 6 review).
            let made = root_for.join("src/zz.rs");
            std::fs::write(&made, "\n").expect("a file made while src was closed");
            cx.simulate_keystrokes(window, "enter");
            frame(cx, window);
            let mut with_made = tree_rows.to_vec();
            with_made.insert(5, "src/zz.rs");
            let rows = rows_of(cx, &ws);
            std::fs::remove_file(&made).ok();
            assert_eq!(rows, with_made, "{n}: and opens it, listed again");
            // A click on main.rs: its file tab, in the focused pane, with the keyboard.
            cx.simulate_click(window, row_at(3), none);
            frame(cx, window);
            let main_rs = root_for.join("src/main.rs");
            let (kind, tab_keys) = cx
                .update_window(window, |_, window, cx| {
                    let ws = ws.read(cx);
                    let pane = ws.model.focused_pane().expect("a pane");
                    let p = ws.model.pane(pane).expect("known");
                    let active = p.tabs.iter().find(|t| t.id == p.active).expect("its tab");
                    let view = ws.focused_file_tab().expect("the file tab's view");
                    (
                        active.data.clone(),
                        view.read(cx).focus_handle(cx).is_focused(window),
                    )
                })
                .expect("read");
            assert_eq!(
                &kind,
                &crate::file_tab::data::FileData::new(main_rs, FileMode::Plain).boxed(),
                "{n}: the click opens main.rs"
            );
            assert!(tab_keys, "{n}: the file tab has the keyboard");
            // M11t: that single click previews it; a single click on new.rs shows it in the same
            // tab (no new one), still a preview.
            let shown = |cx: &mut VisualTestAppContext| {
                cx.read(|cx| {
                    let ws = ws.read(cx);
                    let pane = ws.model.focused_pane().expect("a pane");
                    let p = ws.model.pane(pane).expect("known");
                    let active = p.tabs.iter().find(|t| t.id == p.active).expect("its tab");
                    (
                        active.id,
                        active.data.clone(),
                        ws.model.is_preview(active.id),
                        p.tabs.len(),
                    )
                })
            };
            let (first, _, preview, count) = shown(cx);
            assert!(preview, "{n}: a single click previews");
            cx.simulate_click(window, row_at(4), none);
            frame(cx, window);
            let (again, kind, preview, after) = shown(cx);
            assert_eq!(again, first, "{n}: the same preview tab");
            assert_eq!(
                &kind,
                &crate::file_tab::data::FileData::new(root_for.join("src/new.rs"), FileMode::Plain)
                    .boxed(),
                "{n}: now showing new.rs"
            );
            assert!(preview && after == count, "{n}: no new tab");
            // Back in the tree, Esc: the pane's tab takes the keyboard back.
            cx.simulate_click(window, row_at(10), none);
            assert_eq!(panel_keys(cx), (true, true), "{n}: the tree again");
            cx.simulate_keystrokes(window, "escape");
            let back = cx
                .update_window(window, |_, window, cx| {
                    let ws = ws.read(cx);
                    let view = ws.focused_file_tab().expect("the file tab's view");
                    view.read(cx).focus_handle(cx).is_focused(window)
                })
                .expect("read");
            assert!(back, "{n}: Esc gives the keyboard to the pane");
            assert_eq!(panel_keys(cx), (false, false), "{n}: not the tree's");
            slot.borrow_mut().take();
        };
        render_with(&theme, dims, build, act);
        println!("ui-shots: files-keys-{slug} ok");

        // The filter box focused, ⌥⌘\: the sidebar closes, the terminal takes the keyboard.
        let slot: Slot = Rc::new(RefCell::new(None));
        let build = build_for(false, false, slot.clone());
        let act = move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
            let ws = slotted(&slot);
            let n = format!("files-close-{slug}");
            frame(cx, window);
            let field = point(
                px(sidebar_left + 60.0),
                px(card_top + TAB_BAR + HEADER + FILTER_BAND / 2.0),
            );
            cx.simulate_click(window, field, Modifiers::none());
            let typing = cx
                .update_window(window, |_, window, cx| {
                    let input = ws.read(cx).panels.files.input.clone().expect("the box");
                    input.focus_handle(cx).is_focused(window)
                })
                .expect("read");
            assert!(typing, "{n}: the box has the keyboard");
            // ← → from the box don't touch the tree.
            let tree_state = |cx: &mut VisualTestAppContext| {
                cx.read(|cx| {
                    let tree = ws.read(cx).panels.files.tree.as_ref().map(|t| {
                        let selected = t.selected().map(|s| s.to_path_buf());
                        (t.expanded_set(), selected)
                    });
                    tree.expect("the tree")
                })
            };
            let before = tree_state(cx);
            cx.simulate_keystrokes(window, "right left left");
            assert_eq!(tree_state(cx), before, "{n}: ← → in the box change nothing");
            cx.simulate_keystrokes(window, "alt-cmd-\\");
            frame(cx, window);
            let (hidden, terminal_keys) = cx
                .update_window(window, |_, window, cx| {
                    let ws = ws.read(cx);
                    let s = ws.sessions.active().expect("the terminal");
                    (
                        ws.right_sidebar.hidden,
                        s.view.focus_handle(cx).is_focused(window),
                    )
                })
                .expect("read");
            assert!(hidden, "{n}: closed");
            assert!(terminal_keys, "{n}: the terminal has the keyboard");
            slot.borrow_mut().take();
        };
        render_with(&theme, dims, build, act);
        println!("ui-shots: files-close-{slug} ok");
    }
}

/// A workspace for the right sidebar's panel scenes (M11h): the Files panel's fixture beside a
/// terminal (`api`) in its src/, the right sidebar open `width` wide showing `panel`, the Files
/// tree made as in `files_scenes`; `ready` then sets up anything else.
pub(super) fn right_panel_workspace(
    theme: Theme,
    root: PathBuf,
    width: f32,
    panel: &'static str,
    slot: Slot,
    ready: impl Fn(&mut Workspace) + Clone + 'static,
) -> impl FnOnce(&mut Window, &mut App) -> AnyView + Clone + 'static {
    move |window: &mut Window, cx: &mut App| -> AnyView {
        install_shot(theme, cx);
        cx.bind_keys(crate::key_bindings());
        let ws = cx.new(|cx| {
            let mut ws = Workspace::for_shots(window, cx);
            ws.sidebar.hint_dismissed = true;
            ws.right_sidebar.hidden = false;
            ws.right_sidebar.width = width;
            ws.right_sidebar.panel = panel;
            let src = root.join("src");
            ws.open_shot_session("api", &src, SHELL_TEXT, None, window, cx);
            ws.panels.files.show_for_shots(files_tree(&root, false));
            ready(&mut ws);
            ws
        });
        *slot.borrow_mut() = Some(ws.clone());
        ws.into()
    }
}

/// The tabs of the panels `keys` in the strip, as last drawn.
fn panel_tabs<const N: usize>(
    cx: &mut VisualTestAppContext,
    ws: &gpui::Entity<Workspace>,
    keys: [&str; N],
) -> [Option<gpui::Bounds<Pixels>>; N] {
    cx.read(|cx| keys.map(|key| ws.read(cx).right_sidebar.panel_tab_bounds(key)))
}

/// The right sidebar's panel tabs (M11h Task 4) on the Files panel's fixture, in a 1100 × 560
/// window, in both themes:
/// - `right-panels`: Files shown: its segment of the switch filled `card_lift`, the Changes and
///   the hovered Activity segments unfilled (the track's `canvas` shows; M11al Task 9, §6.2);
///   the three segments side by side inside the track's padding, equal, `SWITCH_SEGMENT` tall
///   in the strip's middle, in Files · Changes · Activity order; the strip has no fill of its
///   own and the pane tab bars' `card_border` line along its bottom. Then (not shot) the
///   filter box focused and a click on Changes: Changes shown, saved as `changes`, the
///   terminal has the keyboard back (not the Files panel), and now the Changes segment is the
///   filled one.
/// - `right-panels-narrow`: the sidebar at its narrowest (220 pt): the three tabs fit,
///   left-aligned (the designer's redesign: no track).
fn right_panel_scenes() {
    use crate::files_panel::FILTER_BAND;
    use crate::right_sidebar::{SWITCH_GAP, SWITCH_SEGMENT, SWITCH_SIDE};
    use fuxx_ui::components::panel_kit::HEADER;
    use fuxx_ui::theme::tokens::size::{HAIRLINE, TAB_BAR};
    use gpui::{Bounds, Focusable, Modifiers};
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    let dims = size(px(1100.0), px(560.0));
    let window_right = 1100.0_f32;
    // The panel inside the one card (M11al §3.2): its right inside the card's 1 pt edge.
    let card_right = right_panel_right(window_right);
    let card_top = CARD_INSET + HAIRLINE;
    let root = files_fixture();
    // The segments' top and the strip's middle: `SWITCH_SEGMENT` tall in it (M11al §6.2).
    let (seg_top, tab_middle) = (
        card_top + (TAB_BAR - SWITCH_SEGMENT) / 2.0,
        card_top + TAB_BAR / 2.0,
    );
    type Tabs = Rc<Cell<[Option<Bounds<Pixels>>; 3]>>;
    let tabs_of = |cx: &mut VisualTestAppContext, ws: &gpui::Entity<Workspace>| {
        // Files, Changes, Activity (no agent tab here, so no Agents tab).
        let keys = [
            crate::files_panel::KEY,
            crate::changes_panel::KEY,
            crate::activity_panel::KEY,
        ];
        panel_tabs(cx, ws, keys).map(|b| b.expect("each tab laid out"))
    };
    let frame = |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
        cx.update_window(window, |_, window, _| window.refresh())
            .expect("refresh");
        cx.run_until_parked();
    };
    for &(slug, name) in shot_themes() {
        let theme = shot_theme(name);
        let ui = theme.ui();
        let near = |p: [u8; 3], c: alacritty_terminal::vte::ansi::Rgb| {
            p.iter()
                .zip([c.r, c.g, c.b])
                .all(|(a, b)| a.abs_diff(b) <= 3)
        };
        assert_ne!(ui.card_lift, ui.side, "{slug}: told apart");
        assert_ne!(ui.side_hover, ui.side, "{slug}: told apart");
        assert_ne!(ui.side_hover, ui.card_lift, "{slug}: told apart");

        for scene in ["right-panels", "right-panels-narrow"] {
            let narrow = scene == "right-panels-narrow";
            let width = if narrow { 220.0 } else { 300.0 };
            let sidebar_left = right_panel_left(window_right, width);
            let n = format!("{scene}-{slug}");
            let slot: Slot = Rc::new(RefCell::new(None));
            let build = right_panel_workspace(
                theme,
                root.clone(),
                width,
                crate::files_panel::KEY,
                slot.clone(),
                |_| (),
            );
            let seen: Tabs = Rc::default();
            let act = {
                let (n, seen) = (n.clone(), seen.clone());
                move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
                    let ws = slotted(&slot);
                    frame(cx, window);
                    let [files, changes, activity] = tabs_of(cx, &ws);
                    let (l, r, t, b) = (
                        |b: Bounds<Pixels>| f32::from(b.left()),
                        |b: Bounds<Pixels>| f32::from(b.right()),
                        |b: Bounds<Pixels>| f32::from(b.top()),
                        |b: Bounds<Pixels>| f32::from(b.bottom()),
                    );
                    let close = |a: f32, b: f32| (a - b).abs() < 0.5;
                    // The tabs (the designer's redesign): left-aligned `SWITCH_SIDE` in, square,
                    // `SWITCH_GAP` apart, no track.
                    assert!(
                        close(l(files), sidebar_left + SWITCH_SIDE),
                        "{n}: Files `SWITCH_SIDE` in: {files:?}"
                    );
                    assert!(
                        close(l(changes), r(files) + SWITCH_GAP),
                        "{n}: 2 apart: {changes:?}"
                    );
                    assert!(
                        close(l(activity), r(changes) + SWITCH_GAP),
                        "{n}: 2 apart: {activity:?}"
                    );
                    for tab in [files, changes, activity] {
                        assert!(close(t(tab), seg_top), "{n}: in the middle: {tab:?}");
                        assert!(
                            close(b(tab), seg_top + SWITCH_SEGMENT),
                            "{n}: `SWITCH_SEGMENT` tall: {tab:?}"
                        );
                        assert!(
                            close(f32::from(tab.size.width), SWITCH_SEGMENT),
                            "{n}: square: {tab:?}"
                        );
                    }
                    // Left-aligned: the rest of the strip is empty (it drags the window).
                    assert!(
                        r(activity) < card_right - 60.0,
                        "{n}: Activity ends at {}, the strip's rest empty",
                        r(activity)
                    );
                    seen.set([Some(files), Some(changes), Some(activity)]);
                    // The pointer on the Activity tab: its hover fill in the shot.
                    let on = point(px(l(activity) + 4.0), px(tab_middle));
                    cx.simulate_mouse_move(window, on, None, Modifiers::none());
                    frame(cx, window);
                    slot.borrow_mut().take();
                }
            };
            let path = shoot_with(scene, slug, &theme, dims, build.clone(), act.clone());
            println!("ui-shots: {}", path.display());
            let shot = render_with(&theme, dims, build, act);
            let at = |x: f32, y: f32| pixel_at(&shot, dims, x, y);
            let [files, changes, activity] = seen.get().map(|b| b.expect("seen"));
            // Inside each tab's left (no icon there), in its middle: the shown one's
            // `side_tab_selected`, Changes no fill (the panel's `side`), the hovered Activity
            // `side_tab_hover` (the designer's redesign: neutral, no track).
            let pad = |b: Bounds<Pixels>| at(f32::from(b.left()) + 4.0, tab_middle);
            for (what, b, want) in [
                ("Files is shown", files, ui.side_tab_selected),
                ("Changes isn't", changes, ui.side),
                ("Activity is hovered", activity, ui.side_tab_hover),
            ] {
                assert!(near(pad(b), want), "{n}: {what}: {:?}", pad(b));
            }
            // The strip: above the tabs and its empty part the panel's `side` (no fill of its
            // own); its last row the `card_border` line, beside the tabs and under them; the
            // panel's `side` right under it.
            // (The tabs are left-aligned since the designer's redesign: the strip's right part
            // is empty, up to its toggle at the right end since chore 2026-12-08.)
            let empty = card_right - 60.0;
            let x_files = f32::from(files.left()) + 4.0;
            for (what, x, y) in [
                ("above the tabs", x_files, card_top + 2.0),
                ("its empty part", empty, tab_middle),
            ] {
                let p = at(x, y);
                assert!(near_by(p, ui.side, 3), "{n}: the strip {what}: {p:?}");
            }
            for (what, x) in [("beside the tabs", empty), ("under Files", x_files)] {
                let p = at(x, card_top + TAB_BAR - 0.5);
                assert!(near_by(p, ui.card_border, 3), "{n}: the line {what}: {p:?}");
            }
            let p = at(empty, card_top + TAB_BAR + 0.5);
            assert!(
                near_by(p, ui.side, 3),
                "{n}: the panel's `side` right under it: {p:?}"
            );
        }

        // The filter box focused, a click on Changes (not shot).
        let n = format!("right-panels-click-{slug}");
        let sidebar_left = right_panel_left(window_right, 300.0);
        let slot: Slot = Rc::new(RefCell::new(None));
        let build = right_panel_workspace(
            theme,
            root.clone(),
            300.0,
            crate::files_panel::KEY,
            slot.clone(),
            |_| (),
        );
        let seen: Tabs = Rc::default();
        let act = {
            let (n, seen) = (n.clone(), seen.clone());
            move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
                let ws = slotted(&slot);
                frame(cx, window);
                let field = point(
                    px(sidebar_left + 60.0),
                    px(card_top + TAB_BAR + HEADER + FILTER_BAND / 2.0),
                );
                cx.simulate_click(window, field, Modifiers::none());
                let keys = |cx: &mut VisualTestAppContext| {
                    cx.update_window(window, |_, window, cx| {
                        let ws = ws.read(cx);
                        let files = ws.panels.files.focus.clone().expect("its focus");
                        let terminal = ws.sessions.active().expect("the terminal");
                        (
                            files.contains_focused(window, cx),
                            terminal.view.focus_handle(cx).is_focused(window),
                        )
                    })
                    .expect("read")
                };
                assert_eq!(
                    keys(cx),
                    (true, false),
                    "{n}: the filter box has the keyboard"
                );
                let [_, changes, _] = tabs_of(cx, &ws);
                cx.simulate_click(window, changes.center(), Modifiers::none());
                frame(cx, window);
                cx.read(|cx| {
                    let ws = ws.read(cx);
                    assert_eq!(
                        ws.right_sidebar.panel,
                        crate::changes_panel::KEY,
                        "{n}: shown"
                    );
                    assert_eq!(
                        ws.saved_state().right_sidebar_panel.as_deref(),
                        Some("changes"),
                        "{n}: saved"
                    );
                });
                assert_eq!(
                    keys(cx),
                    (false, true),
                    "{n}: the terminal has the keyboard back"
                );
                seen.set(tabs_of(cx, &ws).map(Some));
                slot.borrow_mut().take();
            }
        };
        let shot = render_with(&theme, dims, build, act);
        let [files, changes, _] = seen.get().map(|b| b.expect("seen"));
        let pad = |b: Bounds<Pixels>| pixel_at(&shot, dims, f32::from(b.left()) + 4.0, tab_middle);
        assert!(
            near(pad(changes), ui.side_tab_selected),
            "{n}: Changes is shown now"
        );
        assert!(near(pad(files), ui.side), "{n}: Files isn't");
        println!("ui-shots: {n} ok");
    }
}

/// The right panel's comfortable look (M11al Task 9, §6.2 to §6.4), in both themes, 1100 × 560:
/// - `right-panel-comfortable` on Files: the header `TAB_BAR` tall, its bottom `card_border`
///   line level with the pane tab bar's; (the designer's redesign) no track: square
///   `SWITCH_SEGMENT` tabs left-aligned `SWITCH_SIDE` in, `SWITCH_GAP` apart, the shown one on
///   `side_tab_selected` in the text colour, the hovered one on `side_tab_hover`, the others
///   unfilled in `text_dim`; a plain header row (no card: the panel's `side`) with the
///   folder's name in the text colour on the 12 pt edge.
/// - On Files: the filter field `FILTER` (30) tall in `side_field` with its placeholder in
///   `text_dim`. (The rows' hover, selection and guides are read in `files`,
///   `changes`; the footer's buttons in `changes-bar`.)
/// - The same on Changes: the repo card's meta (`N of M staged`) `text_faint`; the STAGED
///   heading's words in capitals (`text_faint`) and, at its right, the count's `card_lift` pill.
fn right_panel_comfortable_scenes() {
    use crate::right_sidebar::{SWITCH_GAP, SWITCH_SEGMENT, SWITCH_SIDE};
    use alacritty_terminal::vte::ansi::Rgb;
    use fuxx_git::status::{Change, ChangeList, Counts, Mark};
    use fuxx_ui::components::panel_kit::{EDGE, SECTION_SIDE};
    use fuxx_ui::theme::tokens::size::{HAIRLINE, TAB_BAR};
    use gpui::{Bounds, Modifiers};
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    let dims = size(px(1100.0), px(560.0));
    let window_right = 1100.0_f32;
    let sidebar_left = right_panel_left(window_right, 300.0);
    let card_right = right_panel_right(window_right);
    let card_top = CARD_INSET + HAIRLINE;
    let header_top = card_top + TAB_BAR;
    let root = files_fixture();
    // The tabs' row: left-aligned `SWITCH_SIDE` in, in the header's middle.
    let tabs_left = sidebar_left + SWITCH_SIDE;
    let middle = card_top + TAB_BAR / 2.0;
    let entry = |path: &str, mark, staged| Change {
        path: PathBuf::from(path),
        mark,
        counts: Counts::Lines {
            added: 3,
            removed: 1,
        },
        folder: false,
        staged,
        untracked: false,
    };
    let list = ChangeList {
        entries: vec![
            entry("docs/guide.md", Mark::Modified, true),
            entry("src/main.rs", Mark::Modified, false),
        ],
        more: 0,
        counts_failed: false,
    };
    type Tabs = Rc<Cell<[Option<Bounds<Pixels>>; 4]>>;
    for &(slug, name) in shot_themes() {
        let theme = shot_theme(name);
        let ui = theme.ui();
        let near = |p: [u8; 3], c: Rgb, by: u8| {
            p.iter()
                .zip([c.r, c.g, c.b])
                .all(|(a, b)| a.abs_diff(b) <= by)
        };
        for (panel, scene) in [
            (crate::files_panel::KEY, "files"),
            (crate::changes_panel::KEY, "changes"),
        ] {
            let n = format!("right-panel-comfortable-{scene}-{slug}");
            let slot: Slot = Rc::new(RefCell::new(None));
            let build = {
                let (root, list) = (root.clone(), list.clone());
                right_panel_workspace(theme, root.clone(), 300.0, panel, slot.clone(), move |ws| {
                    ws.panels
                        .changes
                        .show_for_shots(root.clone(), true, Some(list.clone()));
                })
            };
            let seen: Tabs = Rc::default();
            let act = {
                let seen = seen.clone();
                move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
                    let ws = slotted(&slot);
                    cx.update_window(window, |_, window, _| window.refresh())
                        .expect("refresh");
                    cx.run_until_parked();
                    let keys = [
                        crate::files_panel::KEY,
                        crate::changes_panel::KEY,
                        crate::worktrees_panel::KEY,
                        crate::activity_panel::KEY,
                    ];
                    let all = panel_tabs(cx, &ws, keys);
                    seen.set(all);
                    // The pointer on the Activity segment: its words `text_dim`.
                    let on = all[3].expect("laid out").center();
                    cx.simulate_mouse_move(window, on, None, Modifiers::none());
                    cx.update_window(window, |_, window, _| window.refresh())
                        .expect("refresh");
                    cx.run_until_parked();
                    slot.borrow_mut().take();
                }
            };
            let path = shoot_with(
                "right-panel-comfortable",
                &format!("{scene}-{slug}"),
                &theme,
                dims,
                build.clone(),
                act.clone(),
            );
            println!("ui-shots: {}", path.display());
            let shot = render_with(&theme, dims, build, act);
            let at = |x: f32, y: f32| pixel_at(&shot, dims, x, y);
            let has = |x0: f32, x1: f32, y0: f32, y1: f32, c: Rgb, by: u8| {
                let (w, h) = (((x1 - x0) * 2.0) as usize, ((y1 - y0) * 2.0) as usize);
                (0..h).any(|dy| {
                    (0..w).any(|dx| near(at(x0 + dx as f32 * 0.5, y0 + dy as f32 * 0.5), c, by))
                })
            };
            let close = |a: f32, b: f32| (a - b).abs() < 0.5;
            // Files, Changes, Worktrees, Activity (no agent tab here, so no Agents tab).
            let seg = seen.get().map(|b| b.expect("segments laid out"));

            // The header: `TAB_BAR` tall, its last row the pane bar's `card_border` line (one
            // line across the card).
            for (what, x) in [
                ("left of the track", sidebar_left + 4.0),
                ("right of it", card_right - 4.0),
            ] {
                let p = at(x, header_top - 0.5);
                assert!(near_by(p, ui.card_border, 3), "{n}: the line {what}: {p:?}");
            }
            // No track: the panel's `side` left of the tabs and right of them.
            for (what, x) in [
                ("left of the tabs", tabs_left - 3.0),
                // (Left of the toggle at the strip's right end, chore 2026-12-08.)
                ("right of them", card_right - 60.0),
            ] {
                let p = at(x, middle);
                assert!(near(p, ui.side, 3), "{n}: `side` {what}: {p:?}");
            }
            // Square tabs, `SWITCH_GAP` apart, centred in the strip.
            for (i, b) in seg.iter().enumerate() {
                let (l, t) = (f32::from(b.left()), f32::from(b.top()));
                let want = tabs_left + i as f32 * (SWITCH_SEGMENT + SWITCH_GAP);
                assert!(close(l, want), "{n}: tab {i} at {l}, wanted {want}");
                assert!(
                    close(f32::from(b.size.width), SWITCH_SEGMENT)
                        && close(f32::from(b.size.height), SWITCH_SEGMENT),
                    "{n}: tab {i}: {b:?}"
                );
                assert!(
                    close(t, middle - SWITCH_SEGMENT / 2.0),
                    "{n}: tab {i} centred"
                );
            }
            // The shown tab on `side_tab_selected` with the text colour; the hovered one
            // (Activity, the pointer on it) on `side_tab_hover`; the others unfilled, `text_dim`.
            let shown = usize::from(panel == crate::changes_panel::KEY);
            for (i, b) in seg.iter().enumerate() {
                let p = at(f32::from(b.left()) + 4.0, middle);
                let fill = match i {
                    _ if i == shown => ui.side_tab_selected,
                    3 => ui.side_tab_hover,
                    _ => ui.side,
                };
                assert!(near(p, fill, 3), "{n}: tab {i}'s fill: {p:?}");
                let (x0, x1) = (f32::from(b.left()), f32::from(b.right()));
                let ink = match i {
                    _ if i == shown || i == 3 => ui.text,
                    _ => ui.text_dim,
                };
                assert!(
                    has(x0 + 4.0, x1 - 4.0, middle - 8.0, middle + 8.0, ink, 24),
                    "{n}: tab {i}'s icon"
                );
            }

            // The filter field under the Files header is `FILTER` (30) tall in `side_field`, with
            // `text_dim` words; read down its right end, clear of the words.
            if panel == crate::files_panel::KEY {
                let band_top = header_top + fuxx_ui::components::panel_kit::HEADER;
                let x = card_right - fuxx_ui::components::panel_kit::EDGE - 20.0;
                let run = (0..(crate::files_panel::FILTER_BAND * 2.0) as usize)
                    .filter(|&i| near(at(x, band_top + i as f32 * 0.5), ui.side_field, 0))
                    .count() as f32
                    / 2.0;
                assert!(
                    (run - crate::files_panel::FILTER).abs() <= 1.0,
                    "{n}: the filter field is {run} pt tall"
                );
                assert!(
                    has(
                        sidebar_left + 30.0,
                        sidebar_left + 120.0,
                        band_top,
                        band_top + crate::files_panel::FILTER_BAND,
                        ui.text_dim,
                        24
                    ),
                    "{n}: the placeholder in `text_dim`"
                );
            }
            // A plain header row (the designer's redesign): no card, the panel's `side`; the
            // folder's name in `text` from the 12 pt edge.
            let top = header_top;
            let h = if panel == crate::files_panel::KEY {
                fuxx_ui::components::panel_kit::HEADER
            } else {
                crate::changes_panel::HEADER
            };
            let (cl, cr) = (sidebar_left + EDGE - 14.0, card_right - EDGE + 14.0);
            for (what, x, y) in [
                ("at its left", sidebar_left + 3.0, top + h / 2.0),
                ("at its right", card_right - 3.0, top + h / 2.0),
                ("at its top", sidebar_left + 150.0, top + 1.5),
            ] {
                let p = at(x, y);
                assert!(near(p, ui.side, 3), "{n}: the header row {what}: {p:?}");
            }
            assert!(
                has(cl + 14.0, cl + 120.0, top + 8.0, top + h - 8.0, ui.text, 24),
                "{n}: the repo's name in the text colour"
            );
            if panel == crate::changes_panel::KEY {
                assert!(
                    has(
                        cr - 120.0,
                        cr - 14.0,
                        top + 8.0,
                        top + 28.0,
                        ui.text_faint,
                        24
                    ),
                    "{n}: the meta in `text_faint`"
                );
                // STAGED's heading in the list's first row: capitals, the count's pill.
                let row_top = header_top + crate::changes_panel::HEADER;
                let row = (row_top, row_top + crate::changes_panel::GIT_ROW);
                let (l, r) = (sidebar_left, card_right);
                assert!(
                    has(l + SECTION_SIDE, l + 110.0, row.0, row.1, ui.text_faint, 24),
                    "{n}: the STAGED words, `text_faint`"
                );
                assert!(
                    has(
                        r - SECTION_SIDE - 40.0,
                        r - SECTION_SIDE,
                        row.0,
                        row.1,
                        ui.card_lift,
                        3
                    ),
                    "{n}: the count's `card_lift` pill"
                );
                assert!(
                    !has(r - SECTION_SIDE + 1.0, r, row.0, row.1, ui.card_lift, 3),
                    "{n}: the pill ends `SECTION_SIDE` from the panel's right"
                );
            }
        }
        println!("ui-shots: right-panel-comfortable {slug} ok");
    }
}

/// M11ac: the Files panel follows the focused pane's file tab, on `files_fixture` beside a
/// terminal in its src/ (util closed), 1100 × 560, in Mocha (both themes with `--all-themes`):
/// - `files-panel-follows-active-tab` (each follow run where the focused tab changed, none by
///   the frame's safety net): after opening src/util/a.rs (util opens, a.rs
///   selected), ⌃Tab to the terminal (kept), a file outside the folder (kept), docs/guide.md
///   (docs opens), README.md in Diff mode, ⌃⇧Tab back through them by keyboard (each one
///   selected in turn): docs/guide.md's file tab shown and its row selected.
fn files_follow_scenes() {
    use fuxx_text::row_map::FileMode;
    use std::cell::RefCell;
    use std::path::Path;
    use std::rc::Rc;

    let dims = size(px(1100.0), px(560.0));
    let root = files_fixture();
    let outside = fuxx_base::test_temp::dir("fuxx-ui-shots-outside.md");
    std::fs::write(&outside, "# elsewhere\n").expect("the outside file");
    for &(slug, name) in shot_themes() {
        let theme = shot_theme(name);
        let slot: Slot = Rc::new(RefCell::new(None));
        let build = {
            let root = root.clone();
            let slot = slot.clone();
            move |window: &mut Window, cx: &mut App| -> AnyView {
                install_shot(theme, cx);
                cx.bind_keys(crate::key_bindings());
                let ws = cx.new(|cx| {
                    let mut ws = Workspace::for_shots(window, cx);
                    ws.sidebar.hint_dismissed = true;
                    ws.right_sidebar.hidden = false;
                    ws.open_shot_session("api", &root.join("src"), SHELL_TEXT, None, window, cx);
                    ws.panels.files.show_for_shots(files_tree(&root, false));
                    ws
                });
                *slot.borrow_mut() = Some(ws.clone());
                ws.into()
            }
        };
        let act = {
            let root = root.clone();
            let outside = outside.clone();
            move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
                let n = format!("files-panel-follows-active-tab-{slug}");
                let ws = slotted(&slot);
                let frame = |cx: &mut VisualTestAppContext| {
                    for _ in 0..2 {
                        cx.update_window(window, |_, window, _| window.refresh())
                            .expect("refresh");
                        cx.run_until_parked();
                    }
                };
                let selected = |cx: &mut VisualTestAppContext| {
                    cx.read(|cx| {
                        let files = &ws.read(cx).panels.files;
                        files
                            .tree
                            .as_ref()
                            .and_then(|t| t.selected().map(Path::to_path_buf))
                    })
                };
                let shows = |cx: &mut VisualTestAppContext, rel: &str| {
                    cx.read(|cx| {
                        let files = &ws.read(cx).panels.files;
                        files.rows.iter().any(|r| r.rel == Path::new(rel))
                    })
                };
                let open = |cx: &mut VisualTestAppContext, path: PathBuf, mode| {
                    cx.update_window(window, |_, window, cx| {
                        ws.update(cx, |ws, cx| ws.open_file_tab(path, mode, window, cx))
                    })
                    .expect("open");
                };
                frame(cx);
                assert_eq!(
                    selected(cx),
                    Some(PathBuf::from("src")),
                    "{n}: the terminal's"
                );
                assert!(!shows(cx, "src/util/a.rs"), "{n}: util closed");
                open(cx, root.join("src/util/a.rs"), FileMode::Plain);
                frame(cx);
                assert_eq!(selected(cx), Some(PathBuf::from("src/util/a.rs")), "{n}");
                assert!(shows(cx, "src/util/a.rs"), "{n}: util opened and listed");
                cx.simulate_keystrokes(window, "ctrl-tab");
                frame(cx);
                assert!(
                    cx.read(|cx| ws.read(cx).focused_file_tab().is_none()),
                    "{n}"
                );
                assert_eq!(
                    selected(cx),
                    Some(PathBuf::from("src/util/a.rs")),
                    "{n}: kept"
                );
                open(cx, outside.clone(), FileMode::Plain);
                frame(cx);
                assert_eq!(
                    selected(cx),
                    Some(PathBuf::from("src/util/a.rs")),
                    "{n}: a file outside the folder changes nothing"
                );
                open(cx, root.join("docs/guide.md"), FileMode::Plain);
                frame(cx);
                assert_eq!(selected(cx), Some(PathBuf::from("docs/guide.md")), "{n}");
                assert!(shows(cx, "docs/guide.md"), "{n}: docs opened and listed");
                open(cx, root.join("README.md"), FileMode::Diff);
                frame(cx);
                assert_eq!(
                    selected(cx),
                    Some(PathBuf::from("README.md")),
                    "{n}: Diff too"
                );
                // By keyboard: README → guide → outside (kept) → a.rs.
                cx.simulate_keystrokes(window, "ctrl-shift-tab");
                frame(cx);
                assert_eq!(
                    selected(cx),
                    Some(PathBuf::from("docs/guide.md")),
                    "{n}: ⌃⇧Tab"
                );
                cx.simulate_keystrokes(window, "ctrl-shift-tab");
                frame(cx);
                assert_eq!(
                    selected(cx),
                    Some(PathBuf::from("docs/guide.md")),
                    "{n}: outside"
                );
                cx.simulate_keystrokes(window, "ctrl-shift-tab");
                frame(cx);
                assert_eq!(
                    selected(cx),
                    Some(PathBuf::from("src/util/a.rs")),
                    "{n}: a.rs"
                );
                cx.simulate_keystrokes(window, "ctrl-tab ctrl-tab");
                frame(cx);
                assert_eq!(
                    selected(cx),
                    Some(PathBuf::from("docs/guide.md")),
                    "{n}: back"
                );
                // Review fix: every follow ran where the focused tab changed, none from a frame.
                let late = cx.read(|cx| ws.read(cx).panels.files.late_follows.get());
                assert_eq!(late, 0, "{n}: follows started by the frame's safety net");
                slot.borrow_mut().take();
            }
        };
        let path = shoot_with(
            "files-panel-follows-active-tab",
            slug,
            &theme,
            dims,
            build,
            act,
        );
        println!("ui-shots: {}", path.display());
    }
}
