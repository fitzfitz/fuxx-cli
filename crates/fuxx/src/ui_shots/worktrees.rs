//! The right sidebar's Worktrees panel (M11bm), on made-up projects (`worktrees_panel::shots`).

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::right_sidebar::{files_fixture, right_panel_workspace};
use super::*;
use crate::worktrees_panel::KEY;
use crate::worktrees_panel::shots::{Asked, Demo};
use fuxx_ui::components::fold_group::{GAP, HEAD};
use fuxx_ui::components::panel_kit::HEADER;
use fuxx_ui::theme::tokens::size::{HAIRLINE, TAB_BAR};
use gpui::Modifiers;

/// This file, as `file!()` gives it (repo-relative under cargo): `registry::AREAS` pairs it with
/// `SCENES`, so `--changed` runs these scenes when this file changes.
pub(super) const FILE: &str = file!();

pub(super) const SOURCES: &[&str] = &[
    "crates/fuxx/src/worktrees_panel/",
    "crates/fuxx/src/worktrees/",
    "crates/fuxx/src/right_sidebar/",
    "crates/fuxx-ui/src/components/fold_group.rs",
    "crates/fuxx-ui/src/components/panel_kit.rs",
    "crates/fuxx-ui/src/components/select.rs",
    "crates/fuxx-git/src/worktrees/",
];

pub(super) const fn scene(name: &'static str, run: fn(), themes: Themes, kind: Kind) -> Scene {
    Scene {
        name,
        run,
        themes,
        serial: false,
        kind,
        sources: SOURCES,
    }
}

/// This area's scenes (`registry.rs` runs them in its `ORDER`).
pub(super) const SCENES: &[Scene] = &[
    scene("worktrees", all, Themes::Both, Kind::Visual),
    scene("worktrees-open-row", open_row, Themes::Both, Kind::Visual),
    scene("worktrees-folded", folded, Themes::One, Kind::Visual),
    scene(
        "worktrees-unused-open",
        unused_open,
        Themes::One,
        Kind::Visual,
    ),
    scene("worktrees-none", none, Themes::Both, Kind::Visual),
    scene("worktrees-reading", reading, Themes::One, Kind::Visual),
    scene(
        "worktrees-long-names",
        long_names,
        Themes::One,
        Kind::Visual,
    ),
    scene("worktrees-pinned", pinned, Themes::One, Kind::Visual),
    scene("worktrees-not-git", not_git, Themes::One, Kind::Visual),
    scene("worktrees-delete", delete, Themes::Both, Kind::Visual),
    scene(
        "worktrees-delete-files",
        delete_files,
        Themes::Both,
        Kind::Visual,
    ),
    scene(
        "worktrees-delete-worked",
        delete_worked,
        Themes::Both,
        Kind::Visual,
    ),
    scene("worktrees-clean-up", clean_up, Themes::One, Kind::Visual),
    scene("worktrees-deleting", deleting, Themes::One, Kind::Visual),
    scene("worktrees-partly", partly, Themes::One, Kind::Visual),
    scene("worktrees-clicks", clicks, Themes::One, Kind::State),
];

pub(super) const WIDE: f32 = 1100.0;
pub(super) const TALL: f32 = 640.0;
pub(super) const PANEL: f32 = 320.0;
pub(super) const MAIN: &str = "/Users/me/fuxx-cli";
/// The first group's top: under the strip and the panel's header.
const GROUPS: f32 = CARD_INSET + HAIRLINE + TAB_BAR + HEADER + 2.0;

/// How a picture's panel stands.
#[derive(Clone, Copy)]
pub(super) struct Look {
    pub demo: Demo,
    pub open: Option<&'static str>,
    pub folded: [bool; 2],
    pub scrolled: f32,
    pub asked: Asked,
    pub width: f32,
}

pub(super) const ALL: Look = Look {
    demo: Demo::Busy,
    open: None,
    folded: [false; 2],
    scrolled: 0.0,
    asked: Asked::Nothing,
    width: PANEL,
};

pub(super) fn build(
    theme: Theme,
    slot: Slot,
    look: Look,
) -> impl FnOnce(&mut Window, &mut App) -> AnyView + Clone + 'static {
    right_panel_workspace(theme, files_fixture(), look.width, KEY, slot, move |ws| {
        let main = PathBuf::from(MAIN);
        ws.panels.changes.show_for_shots(main.clone(), true, None);
        let panel = &mut ws.panels.worktrees;
        panel.show_for_shots(&main, look.demo, look.open, look.folded);
        panel.scroll_for_shots(look.scrolled);
    })
}

pub(super) fn draw_again(cx: &mut VisualTestAppContext, window: AnyWindowHandle) {
    cx.update_window(window, |_, window, _| window.refresh())
        .expect("refresh");
    cx.run_until_parked();
}

pub(super) fn picture(name: &'static str, look: Look) {
    for &(slug, theme) in shot_themes() {
        let theme = shot_theme(theme);
        let slot: Slot = Rc::new(RefCell::new(None));
        let act = {
            let slot = slot.clone();
            move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
                draw_again(cx, window);
                let ws = slotted(&slot);
                cx.update_window(window, |_, window, cx| {
                    ws.read(cx).panels.worktrees.scroll_for_shots(look.scrolled);
                    ws.update(cx, |ws, cx| ws.ask_for_shots(look.asked, window, cx));
                })
                .expect("ask");
                draw_again(cx, window);
                slot.borrow_mut().take();
            }
        };
        let dims = size(px(WIDE), px(TALL));
        let path = shoot_with(name, slug, &theme, dims, build(theme, slot, look), act);
        println!("ui-shots: {}", path.display());
    }
}

/// Three in use (working, waiting, done), two not: one with work of its own, one with nothing to lose.
fn all() {
    picture("worktrees", ALL);
}

/// A row in use, open: its tab, its commits joined by a line, its files.
fn open_row() {
    let open = Some("fix-login-flash");
    picture("worktrees-open-row", Look { open, ..ALL });
}

/// In use folded: its agents' marks at the header's end.
fn folded() {
    let folded = [true, false];
    picture("worktrees-folded", Look { folded, ..ALL });
}

fn unused_open() {
    let look = Look {
        open: Some("usage-chart"),
        folded: [true, false],
        ..ALL
    };
    picture("worktrees-unused-open", look);
}

/// A project with only its main folder: what a worktree is, and the way to one.
fn none() {
    let demo = Demo::MainOnly;
    picture("worktrees-none", Look { demo, ..ALL });
}

/// Listed, and not read yet.
fn reading() {
    let demo = Demo::Reading;
    picture("worktrees-reading", Look { demo, ..ALL });
}

fn long_names() {
    let look = Look {
        demo: Demo::LongNames,
        open: Some("feature/a-very-long-branch-name-that-says-everything-it-does"),
        ..ALL
    };
    picture("worktrees-long-names", look);
}

/// Scrolled into In use: its header stays on top.
fn pinned() {
    let look = Look {
        open: Some("browser1-point-box-ask"),
        scrolled: 120.0,
        ..ALL
    };
    picture("worktrees-pinned", look);
}

/// In use folded, so what is asked about is seen.
pub(super) fn asked(name: &'static str, asked: Asked) {
    let folded = [true, false];
    let look = Look {
        folded,
        asked,
        ..ALL
    };
    picture(name, look);
}

/// Nothing to lose: the folder and the branch go.
fn delete() {
    asked("worktrees-delete", Asked::Delete("sleep-unused-chats"));
}

/// Files not committed: no Delete, but the way to them.
fn delete_files() {
    asked("worktrees-delete-files", Asked::Delete("usage-chart"));
}

/// An agent worked there and is done: Delete is offered, and the question says who.
fn delete_worked() {
    let done = "fix-login-flash";
    let look = Look {
        demo: Demo::Worked,
        open: Some(done),
        asked: Asked::Delete(done),
        ..ALL
    };
    picture("worktrees-delete-worked", look);
}

fn clean_up() {
    asked("worktrees-clean-up", Asked::CleanUp);
}

/// Dimmed, with nothing to click; and nothing left to clean up.
fn deleting() {
    asked("worktrees-deleting", Asked::Deleting("sleep-unused-chats"));
}

/// Half deleted: its row is gone, and the way to what is left.
fn partly() {
    asked("worktrees-partly", Asked::Partly("sleep-unused-chats"));
}

/// Chosen in a folder that isn't in a repository: its tab isn't there, and Files stands in.
fn not_git() {
    let theme = shot_theme(shot_themes()[0].1);
    let slot: Slot = Rc::new(RefCell::new(None));
    let root = files_fixture();
    let notes = root.clone();
    let build = right_panel_workspace(theme, root, PANEL, KEY, slot.clone(), move |ws| {
        ws.panels.changes.show_for_shots(notes.clone(), false, None);
    });
    let act = move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
        draw_again(cx, window);
        let ws = slotted(&slot);
        let tab = cx.read(|cx| ws.read(cx).right_sidebar.panel_tab_bounds(KEY));
        assert!(tab.is_none(), "worktrees-not-git: no tab");
        slot.borrow_mut().take();
    };
    let (slug, dims) = (shot_themes()[0].0, size(px(WIDE), px(TALL)));
    let path = shoot_with("worktrees-not-git", slug, &theme, dims, build, act);
    println!("ui-shots: {}", path.display());
}

/// A click on a row opens it and closes the other, one on a header folds the section with its row still open, and the
/// group under it comes up.
fn clicks() {
    let theme = shot_theme(shot_themes()[0].1);
    let slot: Slot = Rc::new(RefCell::new(None));
    let acting = slot.clone();
    let act = move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
        let ws = slotted(&acting);
        let x = px(right_panel_left(WIDE, PANEL) + 120.0);
        let mut click = |y: f32| {
            draw_again(cx, window);
            cx.simulate_click(window, point(x, px(y)), Modifiers::none());
            cx.run_until_parked();
            draw_again(cx, window);
            cx.read(|cx| {
                let (folded, open) = ws.read(cx).panels.worktrees.state_for_shots();
                (folded, open.map(Path::to_path_buf))
            })
        };
        // The second row of In use, then the first (which the second's detail doesn't push down).
        let row = |n: f32| GROUPS + 1.0 + HEAD + n * 49.0 + 24.0;
        let (_, open) = click(row(1.0));
        let design = Path::new("/Users/me/wt/worktrees-tab-design");
        assert_eq!(open.as_deref(), Some(design), "worktrees-clicks: row 2");
        let (_, open) = click(row(0.0));
        assert_eq!(open.as_deref(), Some(Path::new(MAIN)), "row 1 instead");
        let (folded, open) = click(GROUPS + 18.0);
        assert_eq!(folded, [true, false], "In use folded");
        assert_eq!(open.as_deref(), Some(Path::new(MAIN)), "still open");
        // Settled, Not in use's header is right under the folded one.
        std::thread::sleep(std::time::Duration::from_millis(150));
        let unused = GROUPS + HEAD + 2.0 + GAP + 18.0;
        let (folded, _) = click(unused);
        assert_eq!(folded, [true, true], "both folded");
        // Clean up… at that header's end asks, and leaves the section as it is.
        std::thread::sleep(std::time::Duration::from_millis(150));
        draw_again(cx, window);
        let end = point(px(right_panel_left(WIDE, PANEL) + PANEL - 50.0), px(unused));
        cx.simulate_click(window, end, Modifiers::none());
        cx.run_until_parked();
        let (asks, folded) = cx.read(|cx| {
            let panel = &ws.read(cx).panels.worktrees;
            (panel.asks_for_shots(), panel.state_for_shots().0)
        });
        assert!(asks, "Clean up… asks");
        assert_eq!(folded, [true, true], "and folds nothing");
        acting.borrow_mut().take();
    };
    let dims = size(px(WIDE), px(TALL));
    render_with(&theme, dims, build(theme, slot, ALL), act);
}
