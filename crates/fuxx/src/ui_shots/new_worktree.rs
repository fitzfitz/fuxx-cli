//! The new worktree form (M11bn), over the Worktrees panel's made-up project (`worktrees`).

use std::cell::RefCell;
use std::rc::Rc;

use super::worktrees::{ALL, Look, PANEL, TALL, WIDE, asked, build, draw_again, picture, scene};
use super::*;
use crate::worktrees_panel::new_shots::Stage;
use crate::worktrees_panel::shots::Asked;
use fuxx_ui::components::panel_kit::HEADER;
use fuxx_ui::theme::tokens::size::{HAIRLINE, TAB_BAR};
use gpui::Modifiers;

/// This file, as `file!()` gives it (repo-relative under cargo): `registry::AREAS` pairs it with
/// `SCENES`, so `--changed` runs these scenes when this file changes.
pub(super) const FILE: &str = file!();

/// This area's scenes (`registry.rs` runs them in its `ORDER`).
pub(super) const SCENES: &[Scene] = &[
    scene("worktrees-new", new, Themes::Both, Kind::Visual),
    scene("worktrees-new-taken", new_taken, Themes::One, Kind::Visual),
    scene(
        "worktrees-new-from-open",
        new_from,
        Themes::One,
        Kind::Visual,
    ),
    scene(
        "worktrees-new-creating",
        new_creating,
        Themes::One,
        Kind::Visual,
    ),
    scene(
        "worktrees-new-failed",
        new_failed,
        Themes::One,
        Kind::Visual,
    ),
    scene(
        "worktrees-new-narrow",
        new_narrow,
        Themes::One,
        Kind::Visual,
    ),
    scene("worktrees-new-clicks", new_clicks, Themes::One, Kind::State),
];

/// The form over the list.
fn new() {
    asked("worktrees-new", Asked::New(Stage::Named));
}

fn new_taken() {
    asked("worktrees-new-taken", Asked::New(Stage::Taken));
}

fn new_from() {
    asked("worktrees-new-from-open", Asked::New(Stage::From));
}

/// git is at it: nothing to change or to click.
fn new_creating() {
    asked("worktrees-new-creating", Asked::New(Stage::Creating));
}

/// Not all of it could be taken back: what is left, and the way there.
fn new_failed() {
    asked("worktrees-new-failed", Asked::New(Stage::Failed));
}

fn new_narrow() {
    let look = Look {
        asked: Asked::New(Stage::Failed),
        width: 240.0,
        ..ALL
    };
    picture("worktrees-new-narrow", look);
}

/// The + opens the form with the keyboard in Name; leaving the box keeps it, Escape closes an open list, then the form.
fn new_clicks() {
    let theme = shot_theme(shot_themes()[0].1);
    let slot: Slot = Rc::new(RefCell::new(None));
    let acting = slot.clone();
    let act = move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
        let ws = slotted(&acting);
        let left = right_panel_left(WIDE, PANEL);
        let top = CARD_INSET + HAIRLINE + TAB_BAR;
        let form = |cx: &mut VisualTestAppContext| {
            cx.run_until_parked();
            draw_again(cx, window);
            cx.read(|cx| ws.read(cx).form_for_shots())
        };
        let click = |cx: &mut VisualTestAppContext, x: f32, y: f32| {
            draw_again(cx, window);
            cx.simulate_click(window, point(px(left + x), px(y)), Modifiers::none());
        };
        let plus = |cx: &mut VisualTestAppContext| click(cx, PANEL - 20.0, top + HEADER / 2.0);
        let named = |open: bool| Some(("fix".to_string(), open));
        plus(cx);
        cx.simulate_input(window, "fix");
        assert_eq!(form(cx), named(false), "worktrees-new-clicks: typed");
        // From's field: the second line under the form's edge.
        let from = top + HEADER + 4.0 + 12.0 + 28.0 + 10.0 + 14.0;
        click(cx, 200.0, from);
        assert_eq!(form(cx), named(true), "From unfolds");
        cx.simulate_keystrokes(window, "escape");
        assert_eq!(form(cx), named(false), "Escape folds it");
        click(cx, 200.0, from);
        click(cx, 200.0, from);
        assert_eq!(form(cx), named(false), "a second click folds it too");
        cx.update_window(window, |_, window, cx| {
            ws.update(cx, |ws, cx| ws.focus_active(window, cx))
        })
        .expect("focus");
        assert_eq!(form(cx), named(false), "leaving the box keeps the form");
        // Back in Name, Escape closes it.
        click(cx, 200.0, from - 38.0);
        cx.simulate_keystrokes(window, "escape");
        assert_eq!(form(cx), None, "Escape closes it");
        plus(cx);
        assert_eq!(form(cx), Some((String::new(), false)), "empty again");
        plus(cx);
        assert_eq!(form(cx), None, "the + closes it");
        acting.borrow_mut().take();
    };
    let dims = size(px(WIDE), px(TALL));
    render_with(&theme, dims, build(theme, slot, ALL), act);
}
