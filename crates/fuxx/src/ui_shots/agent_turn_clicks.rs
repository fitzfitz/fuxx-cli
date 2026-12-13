//! Presses at the Done cards' and the turn box's edges (the small issues after the chore after
//! M11ba, 2026-12-08): two cards' rows are each their own; what the box cuts off can't be pressed.

use std::path::PathBuf;

use gpui::{Modifiers, MouseButton, px};
use serde_json::json;

use super::agent::{decode, feed};
use super::agent_activity::{CWD, click, give, part, shoot};
use super::agent_turn_end::{scene, steps_turn};
use super::agent_turn_motion::wheel;
use super::{Scene, frame_fresh};
use fuxx_agent::providers::Event;

pub(super) const FILE: &str = file!();

pub(super) const SCENES: &[Scene] = &[
    scene("agent-done-card-pair", agent_done_card_pair),
    scene("agent-turn-box-clip", agent_turn_box_clip),
];

/// A turn that edits `path` (its ids start with `tag`), says so, and ends.
fn edit_turn(tag: &str, path: &str) -> Vec<Event> {
    let id = format!("toolu_{tag}");
    let lines = [
        json!({"type": "assistant", "message": {"id": format!("msg_{tag}1"), "role": "assistant",
            "content": [{"type": "tool_use", "id": id, "name": "Edit",
                "input": {"file_path": format!("{CWD}/{path}"), "old_string": "a", "new_string": "b"}}]}}),
        json!({"type": "user", "message": {"role": "user", "content": [{"type": "tool_result",
            "content": "The file has been updated successfully.", "is_error": false,
            "tool_use_id": id}]}}),
        json!({"type": "assistant", "message": {"id": format!("msg_{tag}2"), "role": "assistant",
            "content": [{"type": "text", "text": "Done editing."}]}}),
    ];
    let text: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
    let mut events = decode(&text.join("\n"));
    events.push(Event::TurnDone {
        ok: true,
        message: None,
    });
    events
}

/// Two finished turns, both cards in sight: a press on one card's file and a release on the
/// other's opens nothing (each card's rows are its own: the review's minor 5).
fn agent_done_card_pair() {
    shoot(
        "agent-done-card-pair",
        (1100.0, 900.0),
        |n, cx, window, tab, told| {
            feed(cx, tab, |t, cx| t.send("Fix the client".into(), cx));
            give(cx, tab, edit_turn("a", "src/api.rs"));
            feed(cx, tab, |t, cx| t.send("And the command line".into(), cx));
            give(cx, tab, edit_turn("b", "src/cli.rs"));
            // Both cards opened (they start folded: the fold motion chore).
            cx.update(|cx| tab.update(cx, |t, _| t.shot_open_done_cards()));
            let _ = frame_fresh(cx, window);
            let row = |cx: &mut gpui::VisualTestAppContext, label: &str| {
                cx.read(|cx| tab.read(cx).shot_menu_row(label))
                    .unwrap_or_else(|| panic!("{n}: {label} on a card"))
            };
            let (a, b) = (
                row(cx, "done-file:src/api.rs"),
                row(cx, "done-file:src/cli.rs"),
            );
            cx.simulate_mouse_down(window, a.center(), MouseButton::Left, Modifiers::none());
            cx.simulate_mouse_up(window, b.center(), MouseButton::Left, Modifiers::none());
            cx.run_until_parked();
            assert!(
                told.files.borrow().is_empty(),
                "{n}: nothing opened ({:?})",
                told.files.borrow()
            );
            click(cx, window, b);
            assert_eq!(
                told.files.borrow().as_slice(),
                [PathBuf::from(CWD).join("src/cli.rs")],
                "{n}: a click on one opens it"
            );
        },
    );
}

/// The review's minor 3: a press just under the box, on a row the box cuts off, and a drag into
/// the box: nothing selected (what the box hides can't be pressed).
fn agent_turn_box_clip() {
    shoot(
        "agent-turn-box-clip",
        (1100.0, 560.0),
        |n, cx, window, tab, _| {
            feed(cx, tab, |t, cx| t.send("Build the parts".into(), cx));
            let mut events = steps_turn("a", 12);
            events.push(Event::TurnDone {
                ok: true,
                message: None,
            });
            give(cx, tab, events);
            let _ = frame_fresh(cx, window);
            click(cx, window, part(cx, tab, n, "turn-folded"));
            let _ = frame_fresh(cx, window);
            let b = part(cx, tab, n, "turn-box");
            // A piece of text the box's bottom edge cuts (scrolled a little until one is).
            let mut cut = None;
            for _ in 0..40 {
                let _ = frame_fresh(cx, window);
                let boxes = cx.read(|cx| tab.read(cx).shot_text_boxes());
                cut = boxes
                    .into_iter()
                    .map(|(_, r)| r)
                    .find(|r| r.top() < b.bottom() - px(1.) && r.bottom() > b.bottom() + px(4.));
                if cut.is_some() {
                    break;
                }
                wheel(cx, window, b.center(), -6.0);
            }
            let cut = cut.unwrap_or_else(|| panic!("{n}: a row cut by the box's edge"));
            let below = gpui::point(cut.center().x, b.bottom() + px(2.));
            let none = Modifiers::none();
            cx.simulate_mouse_down(window, below, MouseButton::Left, none);
            cx.simulate_mouse_move(window, b.center(), Some(MouseButton::Left), none);
            cx.simulate_mouse_up(window, b.center(), MouseButton::Left, none);
            let _ = frame_fresh(cx, window);
            let washed = cx.read(|cx| tab.read(cx).shot_washed());
            assert!(washed.is_empty(), "{n}: nothing selected ({washed:?})");
        },
    );
}
