//! The end of a turn (chore after M11ba, 2026-12-08): a finished turn's Done card at the
//! chat's end, in place of the Done line pinned over the box, and an opened turn's steps in a
//! box of their own (at most 320 pt, scrolling inside the chat).

use std::path::PathBuf;

use gpui::{AnyWindowHandle, Entity, Modifiers, VisualTestAppContext, point, px};

use super::agent::feed;
use super::agent_activity::{CWD, DIMS, click, give, ledger_turn, part, shoot};
use super::{Kind, Scene, Themes, frame_fresh};
use crate::agent_tab::AgentTab;
use crate::providers::Event;

pub(super) const FILE: &str = file!();

const SOURCES: &[&str] = &[
    "src/agent_done_card.rs",
    "src/agent_turn_fold.rs",
    "src/agent_turns.rs",
    "src/agent_rows.rs",
    "src/agent_status_view.rs",
    "src/agent_ledger.rs",
    "src/changed_files.rs",
];

pub(super) const fn scene(name: &'static str, run: fn()) -> Scene {
    Scene {
        name,
        run,
        themes: Themes::Both,
        serial: false,
        kind: Kind::State,
        sources: SOURCES,
    }
}

pub(super) const SCENES: &[Scene] = &[
    scene("agent-done-card", agent_done_card),
    scene("agent-turn-box", agent_turn_box),
];

/// Your picture's card: the turn done, no Done line over the box; at the chat's end "Done · …
/// · 4 files changed" with a row per file (a click asks for its diff) and Review (the right
/// sidebar's Changes). Your next message: the card stays where it was, the live line is back.
fn agent_done_card() {
    shoot("agent-done-card", DIMS, |n, cx, window, tab, told| {
        feed(cx, tab, |t, cx| t.send("Fix the client".into(), cx));
        let mut events = ledger_turn(false).events();
        events.push(Event::MessageDone {
            message: "m-end".into(),
            text: "The client is fixed and the checks pass.".into(),
            parent: None,
        });
        events.push(Event::TurnDone {
            ok: true,
            message: None,
        });
        give(cx, tab, events);
        let parts = ["status-line", "done-card", "done-review", "status"];
        let drawn = |cx: &mut gpui::VisualTestAppContext, name: &str| {
            cx.read(|cx| tab.read(cx).shot_forget(&parts));
            let _ = frame_fresh(cx, window);
            cx.read(|cx| tab.read(cx).shot_part_now(name))
        };
        assert!(!drawn(cx, "status-line"), "{n}: no Done line over the box");
        assert!(drawn(cx, "done-card"), "{n}: the card at the chat's end");
        assert!(
            !drawn(cx, "status"),
            "{n}: no Done mark in the folder tab while the card says it"
        );
        let words = cx
            .read(|cx| tab.read(cx).shot_done_card())
            .unwrap_or_else(|| panic!("{n}: a card"));
        assert!(
            words.starts_with("Done") && words.contains("4 files changed"),
            "{n}: {words:?}"
        );
        let row = cx
            .read(|cx| tab.read(cx).shot_menu_row("done-file:src/api.rs"))
            .unwrap_or_else(|| panic!("{n}: src/api.rs on the card"));
        click(cx, window, row);
        assert_eq!(
            told.files.borrow().as_slice(),
            [PathBuf::from(CWD).join("src/api.rs")],
            "{n}: its diff tab asked for"
        );
        click(cx, window, part(cx, tab, n, "done-review"));
        assert_eq!(told.changes.get(), 1, "{n}: Review asks for Changes");
        // Your next message: the card stays in the chat, the live line comes back.
        feed(cx, tab, |t, cx| t.send("And the docs".into(), cx));
        assert!(drawn(cx, "status-line"), "{n}: the live line back");
        assert!(drawn(cx, "done-card"), "{n}: the card stays");
        // The review's finding 3: /clear, then a new turn at work: no old card under it.
        give(
            cx,
            tab,
            vec![
                Event::TurnDone {
                    ok: true,
                    message: None,
                },
                Event::Cleared,
            ],
        );
        feed(cx, tab, |t, cx| t.send("Start over".into(), cx));
        give(cx, tab, steps_turn("z", 1));
        assert!(!drawn(cx, "done-card"), "{n}: no card from before /clear");
        // The picture: the finished turn with its card.
        let _ = frame_fresh(cx, window);
    });
}

/// `steps` steps (a message, then a call), then a last message; ids start with `tag`.
pub(super) fn steps_turn(tag: &str, steps: usize) -> Vec<Event> {
    let mut out = Vec::new();
    for i in 0..steps {
        out.push(Event::MessageDone {
            message: format!("{tag}m{i}"),
            text: format!("Step {i}: the next part."),
            parent: None,
        });
        let cmd = format!("cargo test --bin fuxx part_{i}");
        out.push(Event::ToolStarted {
            id: format!("{tag}t{i}"),
            name: "Bash".into(),
            summary: cmd.clone(),
            parent: None,
            detail: Some(crate::providers::ToolDetail::Command(cmd)),
            writes: Vec::new(),
            texts: Vec::new(),
        });
        out.push(Event::ToolFinished {
            id: format!("{tag}t{i}"),
            ok: true,
            summary: "ok".into(),
            output: Some("ok".into()),
        });
    }
    out.push(Event::MessageDone {
        message: format!("{tag}m-end"),
        text: "All parts pass.".into(),
        parent: None,
    });
    out
}

/// The wheel over `at`, `dy` points (negative: down the page).
pub(super) fn wheel(
    cx: &mut VisualTestAppContext,
    window: AnyWindowHandle,
    at: gpui::Point<gpui::Pixels>,
    dy: f32,
) {
    cx.simulate_mouse_move(window, at, None, Modifiers::none());
    cx.simulate_event(
        window,
        gpui::ScrollWheelEvent {
            position: at,
            delta: gpui::ScrollDelta::Pixels(point(px(0.), px(dy))),
            modifiers: Modifiers::none(),
            touch_phase: gpui::TouchPhase::Moved,
        },
    );
    let _ = frame_fresh(cx, window);
}

/// How far the chat and the box are scrolled.
fn scrolled(cx: &VisualTestAppContext, tab: &Entity<AgentTab>) -> (f32, f32) {
    cx.read(|cx| {
        let t = tab.read(cx);
        let chat = -f32::from(t.shot_list().scroll_px_offset_for_scrollbar().y);
        let boxed = t.shot_turn_box().map_or(f32::NAN, |b| {
            -f32::from(b.scroll_px_offset_for_scrollbar().y)
        });
        (chat, boxed)
    })
}

/// Your picture's turn, opened (12 steps): its steps in a box at most 320 pt tall; the wheel
/// over it scrolls the box, not the chat, until the box's end, then the chat. A short turn's
/// box is as tall as its steps.
fn agent_turn_box() {
    shoot(
        "agent-turn-box",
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
            for _ in 0..3 {
                let _ = frame_fresh(cx, window);
            }
            let b = part(cx, tab, n, "turn-box");
            assert!(
                (f32::from(b.size.height) - 320.0).abs() < 1.0,
                "{n}: the box at 320 pt ({b:?})"
            );
            let at = b.center();
            let (chat, boxed) = scrolled(cx, tab);
            assert_eq!(boxed, 0.0, "{n}: the box at its top");
            wheel(cx, window, at, -120.0);
            let (chat_2, boxed_2) = scrolled(cx, tab);
            assert!(boxed_2 > 0.0, "{n}: the box scrolled ({boxed_2})");
            assert_eq!(chat_2, chat, "{n}: the chat stayed");
            // To the box's end; back up, the box first, then (at its top) the chat.
            for _ in 0..20 {
                wheel(cx, window, at, -400.0);
            }
            let (chat_3, end) = scrolled(cx, tab);
            assert!(end > boxed_2, "{n}: the box at its end ({end})");
            wheel(cx, window, at, 120.0);
            let (chat_4, boxed_4) = scrolled(cx, tab);
            assert!(boxed_4 < end && chat_4 == chat_3, "{n}: up, the box first");
            for _ in 0..20 {
                wheel(cx, window, at, 400.0);
            }
            let (chat_5, boxed_5) = scrolled(cx, tab);
            assert!(
                boxed_5 == 0.0 && chat_5 < chat_3,
                "{n}: at the box's top the chat scrolls ({chat_5} vs {chat_3})"
            );
            // A turn opened while it works: a step more shows in its box (the picture).
            click(cx, window, part(cx, tab, n, "turn-head"));
            feed(cx, tab, |t, cx| t.send("And two more".into(), cx));
            give(cx, tab, steps_turn("b", 3));
            let _ = frame_fresh(cx, window);
            click(cx, window, part(cx, tab, n, "turn-folded"));
            let _ = frame_fresh(cx, window);
            let rows = |cx: &VisualTestAppContext| {
                cx.read(|cx| tab.read(cx).shot_turn_box().map(|b| b.item_count()))
            };
            let before = rows(cx).unwrap_or_else(|| panic!("{n}: the working turn's box"));
            give(cx, tab, steps_turn("c", 1));
            let _ = frame_fresh(cx, window);
            assert!(
                rows(cx).is_some_and(|after| after > before),
                "{n}: the new step in the box ({before} before)"
            );
        },
    );
}
