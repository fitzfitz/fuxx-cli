//! The scenes of the agent box's folder picker with Recent full (chore 2026-12-30): with room for all of it, and with
//! little.

use gpui::{Entity, VisualTestAppContext};

use super::agent_box::{
    FOLDER, click_folder_chip, folder, folder_scene_of, inside, menu_row, part,
};
use super::{Kind, Scene, Themes, frame_fresh};
use crate::agent_tab::AgentTab;

pub(super) const FILE: &str = file!();

pub(super) const SCENES: &[Scene] = &[
    Scene {
        name: "agent-box-folder-full",
        run: agent_box_folder_full,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: FOLDER,
    },
    Scene {
        name: "agent-box-folder-short",
        run: agent_box_folder_short,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: FOLDER,
    },
];

const EIGHT: [&str; 8] = [
    "my-app", "web-app", "api", "tools", "notes", "game", "sample", "scratch",
];
const ACTIONS: [&str; 3] = ["This Computer", "New Project", "No Project"];

/// Each of `rows` is drawn inside the open menu.
fn in_menu(n: &str, cx: &VisualTestAppContext, tab: &Entity<AgentTab>, rows: &[&str]) {
    let menu = part(cx, tab, n, "menu");
    for row in rows {
        let at = menu_row(n, cx, tab, row);
        assert!(
            inside(at, menu),
            "{n}: {row} is in sight: {at:?} in {menu:?}"
        );
    }
}

/// Recent's eight folders (your screenshot, 2026-12-30): all in sight, the three actions under them.
fn agent_box_folder_full() {
    folder_scene_of(
        "agent-box-folder-full",
        &EIGHT,
        900.0,
        |n, cx, window, tab, _| {
            click_folder_chip(n, cx, window, tab);
            for name in EIGHT {
                in_menu(n, cx, tab, &[&format!("~/code/{name}")]);
            }
            in_menu(n, cx, tab, &ACTIONS);
            let last = menu_row(n, cx, tab, "~/code/scratch");
            let first = menu_row(n, cx, tab, ACTIONS[0]);
            assert!(last.bottom() < first.top(), "{n}: the actions under them");
        },
    );
}

/// The search's caret blinks.
fn blink(cx: &mut VisualTestAppContext, tab: &Entity<AgentTab>) {
    cx.update(|cx| tab.update(cx, |tab, cx| tab.shot_picker_blink(cx)));
    cx.run_until_parked();
}

/// With little room only the folders scroll: the actions stay, ↓ brings the folder it lights into view, it stays lit
/// while the caret blinks, and ↵ opens it. Typing starts from the top.
fn agent_box_folder_short() {
    folder_scene_of(
        "agent-box-folder-short",
        &EIGHT,
        560.0,
        |n, cx, window, tab, moves| {
            click_folder_chip(n, cx, window, tab);
            in_menu(n, cx, tab, &ACTIONS);
            let (menu, chip) = (part(cx, tab, n, "menu"), part(cx, tab, n, "folder"));
            assert!(menu.bottom() <= chip.top(), "{n}: over the chip, not on it");
            let first = menu_row(n, cx, tab, ACTIONS[0]);
            let hidden = menu_row(n, cx, tab, "~/code/scratch");
            assert!(hidden.bottom() > first.top(), "{n}: more than fit");
            let down = |cx: &mut VisualTestAppContext| {
                for _ in EIGHT {
                    cx.simulate_keystrokes(window, "down");
                    cx.run_until_parked();
                }
                let _ = frame_fresh(cx, window);
                let _ = frame_fresh(cx, window);
            };
            let lit = |cx: &VisualTestAppContext| cx.read(|cx| tab.read(cx).shot_picker_selected());
            down(cx);
            in_menu(n, cx, tab, &["~/code/scratch"]);
            in_menu(n, cx, tab, &ACTIONS);
            let last = menu_row(n, cx, tab, "~/code/scratch");
            assert!(last.bottom() <= first.top(), "{n}: not under the actions");

            blink(cx, tab);
            assert_eq!(lit(cx), Some(EIGHT.len()), "{n}: still lit");
            // A letter, and it gone again: from the top.
            cx.simulate_keystrokes(window, "o");
            cx.run_until_parked();
            assert_eq!(lit(cx), None, "{n}: another search");
            cx.simulate_keystrokes(window, "backspace");
            cx.run_until_parked();
            let _ = frame_fresh(cx, window);
            let _ = frame_fresh(cx, window);
            in_menu(n, cx, tab, &["~/code/my-app"]);

            down(cx);
            blink(cx, tab);
            cx.simulate_keystrokes(window, "enter");
            cx.run_until_parked();
            let told = moves.borrow().last().map(|(folder, _)| folder.clone());
            assert_eq!(told, Some(folder("scratch")), "{n}: ↵ opens the lit one");
            // Open again for the picture, the last folder lit.
            click_folder_chip(n, cx, window, tab);
            down(cx);
        },
    );
}
