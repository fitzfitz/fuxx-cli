//! The end of a turn (chore after M11ba, 2026-12-08): a finished turn's Done card at the
//! chat's end, in place of the Done line pinned over the box, and an opened turn's steps in a
//! box of their own (at most 320 pt, scrolling inside the chat).

use std::path::PathBuf;

use gpui::{Entity, VisualTestAppContext, px};

use super::agent::feed;
use super::agent_activity::{CWD, DIMS, click, give, ledger_turn, part, shoot};
use super::agent_turn_motion::{gesture, wheel};
use super::{Kind, Scene, Themes, frame_fresh};
use crate::agent_tab::AgentTab;
use fuxx_agent::providers::Event;

pub(super) const FILE: &str = file!();

const SOURCES: &[&str] = &[
    "crates/fuxx/src/agent_tab/done_card/mod.rs",
    "crates/fuxx/src/agent_tab/turn_fold.rs",
    "crates/fuxx/src/agent_turns.rs",
    "crates/fuxx/src/agent_tab/rows.rs",
    "crates/fuxx/src/agent_tab/status_view.rs",
    "crates/fuxx/src/agent_ledger.rs",
    "crates/fuxx/src/changed_files.rs",
    "crates/fuxx/src/agent_unfold.rs",
    "crates/fuxx/src/agent_tab/unfolds.rs",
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
    scene("agent-done-card-waits", agent_done_card_waits),
];

/// Your question (2026-12-11, "only appears when everything is done"): Main's turn ends while a
/// background subagent still runs ("Orchestrating…"), so no card yet; once it ends, the card.
fn agent_done_card_waits() {
    shoot("agent-done-card-waits", DIMS, |n, cx, window, tab, _| {
        feed(cx, tab, |t, cx| t.send("Fix the client".into(), cx));
        let mut events = ledger_turn(false).events();
        events.push(Event::SubagentStarted {
            id: "bg".into(),
            parent: None,
            label: "Review".into(),
            kind: "general-purpose".into(),
            task: "Review".into(),
            model: None,
            controls: fuxx_agent::providers::LaneControls {
                stop: true,
                message: true,
                woken_by_steps: false,
                without_call: false,
            },
        });
        let done = Event::TurnDone {
            ok: true,
            message: None,
        };
        give(cx, tab, events.into_iter().chain([done]).collect());
        let card = |cx: &mut gpui::VisualTestAppContext| {
            cx.read(|cx| tab.read(cx).shot_forget(&["done-card"]));
            let _ = frame_fresh(cx, window);
            cx.read(|cx| tab.read(cx).shot_part_now("done-card"))
        };
        assert!(!card(cx), "{n}: no card while the subagent runs");
        let end = fuxx_agent::providers::LaneEnd::Done;
        give(
            cx,
            tab,
            vec![Event::SubagentEnded {
                id: "bg".into(),
                end,
            }],
        );
        assert!(card(cx), "{n}: the card once everything is done");
    });
}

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
        // The fold motion chore: folded at first, the header alone; Review asks for Changes and leaves it folded.
        let file_row = |cx: &mut gpui::VisualTestAppContext| {
            cx.read(|cx| tab.read(cx).shot_menu_row("done-file:src/api.rs"))
        };
        assert!(file_row(cx).is_none(), "{n}: folded, no files");
        assert!(!drawn(cx, "done-hairline"), "{n}: folded, no hairline");
        click(cx, window, part(cx, tab, n, "done-review"));
        assert_eq!(told.changes.get(), 1, "{n}: Review asks for Changes");
        assert!(!drawn(cx, "done-hairline"), "{n}: Review doesn't open it");
        // The header opens it (its motion over): the hairline, then the files.
        click(cx, window, part(cx, tab, n, "done-head"));
        super::prof::sleep(std::time::Duration::from_millis(
            crate::agent_unfold::OPEN_MS + 120,
        ));
        for _ in 0..3 {
            let _ = frame_fresh(cx, window);
        }
        assert!(drawn(cx, "done-hairline"), "{n}: opened, the hairline");
        let row = file_row(cx).unwrap_or_else(|| panic!("{n}: src/api.rs on the opened card"));
        click(cx, window, row);
        assert_eq!(
            told.files.borrow().as_slice(),
            [PathBuf::from(CWD).join("src/api.rs")],
            "{n}: its diff tab asked for"
        );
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
            detail: Some(fuxx_agent::providers::ToolDetail::Command(cmd)),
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
            // Its motion over (the fold motion chore), then a few frames.
            super::prof::sleep(std::time::Duration::from_millis(
                crate::agent_unfold::OPEN_MS + 120,
            ));
            for _ in 0..3 {
                let _ = frame_fresh(cx, window);
            }
            let b = part(cx, tab, n, "turn-box");
            assert!(
                (f32::from(b.size.height) - 320.0).abs() < 1.0,
                "{n}: the box at 320 pt ({b:?})"
            );
            // Opened at the chat's end, it came into view: its bottom in the chat, its line still in it.
            let view = cx.read(|cx| tab.read(cx).shot_list().viewport_bounds());
            assert!(
                b.bottom() <= view.bottom() + px(1.),
                "{n}: the opened box in view ({b:?} in {view:?})"
            );
            let line = part(cx, tab, n, "turn-head");
            assert!(
                line.top() >= view.top() - px(1.),
                "{n}: its line still in view ({line:?} in {view:?})"
            );
            let at = b.center();
            let (chat, boxed) = scrolled(cx, tab);
            assert_eq!(boxed, 0.0, "{n}: the box at its top");
            wheel(cx, window, at, -120.0);
            let (chat_2, boxed_2) = scrolled(cx, tab);
            assert!(boxed_2 > 0.0, "{n}: the box scrolled ({boxed_2})");
            assert_eq!(chat_2, chat, "{n}: the chat stayed");
            // One long swipe down: the box to its end, and the rest of the swipe stops there (the fold motion
            // chore: a gesture stays where it started), the chat unmoved.
            gesture(cx, window, at, -400.0, 20);
            let (chat_3, end) = scrolled(cx, tab);
            assert!(end > boxed_2, "{n}: the box at its end ({end})");
            assert_eq!(chat_3, chat, "{n}: the swipe stopped at the box's end");
            // Back up, the box first; one long swipe up stops at its top too.
            wheel(cx, window, at, 120.0);
            let (chat_4, boxed_4) = scrolled(cx, tab);
            assert!(boxed_4 < end && chat_4 == chat_3, "{n}: up, the box first");
            gesture(cx, window, at, 400.0, 20);
            let (chat_5, boxed_5) = scrolled(cx, tab);
            assert!(
                boxed_5 == 0.0 && chat_5 == chat_3,
                "{n}: the swipe stopped at the box's top ({chat_5} vs {chat_3})"
            );
            // A new swipe at its top: the chat scrolls.
            gesture(cx, window, at, 400.0, 3);
            let (chat_6, _) = scrolled(cx, tab);
            assert!(
                chat_6 < chat_3,
                "{n}: a new swipe at the box's top scrolls the chat ({chat_6} vs {chat_3})"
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
