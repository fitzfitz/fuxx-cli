//! The fold motion chore (2026-12-08): a turn opened low in the chat comes into view.

use gpui::{AnyWindowHandle, Modifiers, VisualTestAppContext, point, px};

use super::agent::feed;
use super::agent_activity::{click, give, part, shoot};
use super::agent_turn_end::{scene, steps_turn};
use super::{Scene, frame_fresh};
use crate::providers::Event;

/// This file, as `file!()` gives it (`registry::AREAS` pairs it with `SCENES`).
pub(super) const FILE: &str = file!();

/// One wheel move over `at` (a gesture of one).
pub(super) fn wheel(
    cx: &mut VisualTestAppContext,
    window: AnyWindowHandle,
    at: gpui::Point<gpui::Pixels>,
    dy: f32,
) {
    gesture(cx, window, at, dy, 1);
}

/// One trackpad gesture over `at`: a touch, then `count - 1` more moves of `dy`, back to back (no frame between, so
/// a slow machine can't split it), then a frame.
pub(super) fn gesture(
    cx: &mut VisualTestAppContext,
    window: AnyWindowHandle,
    at: gpui::Point<gpui::Pixels>,
    dy: f32,
    count: usize,
) {
    cx.simulate_mouse_move(window, at, None, Modifiers::none());
    for i in 0..count {
        cx.simulate_event(
            window,
            gpui::ScrollWheelEvent {
                position: at,
                delta: gpui::ScrollDelta::Pixels(point(px(0.), px(dy))),
                modifiers: Modifiers::none(),
                touch_phase: if i == 0 {
                    gpui::TouchPhase::Started
                } else {
                    gpui::TouchPhase::Moved
                },
            },
        );
    }
    let _ = frame_fresh(cx, window);
}

pub(super) const SCENES: &[Scene] = &[scene("agent-turn-reveal", agent_turn_reveal)];

/// The fold motion chore: a turn whose line sits near the chat's bottom, with its reply below it (the chat not
/// at its end, so nothing else would scroll), opens into view: its box's bottom in the chat, its line still in it.
fn agent_turn_reveal() {
    shoot(
        "agent-turn-reveal",
        (1100.0, 560.0),
        |n, cx, window, tab, _| {
            // An earlier answer (no steps, so no line of its own) above, so the line can sit low.
            feed(cx, tab, |t, cx| t.send("Explain the parts".into(), cx));
            let before: Vec<String> = (1..=30).map(|i| format!("Part {i} explained.")).collect();
            give(
                cx,
                tab,
                vec![
                    Event::MessageDone {
                        message: "m-explain".into(),
                        text: before.join("\n\n"),
                        parent: None,
                    },
                    Event::TurnDone {
                        ok: true,
                        message: None,
                    },
                ],
            );
            feed(cx, tab, |t, cx| t.send("Build the parts".into(), cx));
            let mut events = steps_turn("a", 12);
            let reply: Vec<String> = (1..=30)
                .map(|i| format!("Line {i} of the summary."))
                .collect();
            events.push(Event::MessageDone {
                message: "m-sum".into(),
                text: reply.join("\n\n"),
                parent: None,
            });
            events.push(Event::TurnDone {
                ok: true,
                message: None,
            });
            give(cx, tab, events);
            let _ = frame_fresh(cx, window);
            // From the chat's top, its line put 40 pt above the chat's bottom.
            let list = cx.read(|cx| tab.read(cx).shot_list());
            let row = cx
                .read(|cx| tab.read(cx).shot_turn_row())
                .unwrap_or_else(|| panic!("{n}: a turn"));
            list.scroll_to(gpui::ListOffset {
                item_ix: row,
                offset_in_item: px(0.),
            });
            for _ in 0..2 {
                let _ = frame_fresh(cx, window);
            }
            // Drawn at the top now (its height and those above measured): put it 40 pt above the bottom.
            let view = list.viewport_bounds();
            let top = part(cx, tab, n, "turn-folded").top();
            list.scroll_by(top - (view.bottom() - px(64.)));
            for _ in 0..2 {
                let _ = frame_fresh(cx, window);
            }
            let line = part(cx, tab, n, "turn-folded");
            assert!(
                line.bottom() <= view.bottom() && line.top() > view.bottom() - px(80.),
                "{n}: the line near the chat's bottom ({line:?} in {view:?})"
            );
            let before = -f32::from(list.scroll_px_offset_for_scrollbar().y);
            click(cx, window, line);
            super::prof::sleep(std::time::Duration::from_millis(
                crate::agent_unfold::OPEN_MS + 120,
            ));
            for _ in 0..3 {
                let _ = frame_fresh(cx, window);
            }
            let b = part(cx, tab, n, "turn-box");
            let after = -f32::from(list.scroll_px_offset_for_scrollbar().y);
            assert!(after > before, "{n}: the chat moved ({before} → {after})");
            assert!(
                b.bottom() <= view.bottom() + px(1.),
                "{n}: the opened box in view ({b:?} in {view:?})"
            );
            let line = part(cx, tab, n, "turn-head");
            assert!(
                line.top() >= view.top() - px(1.),
                "{n}: its line still in view ({line:?} in {view:?})"
            );
        },
    );
}
