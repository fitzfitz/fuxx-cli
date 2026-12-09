//! The turn box and the Done card at their edges (the review of the chore after M11ba,
//! 2026-12-08): a short turn whose messages wrap, a turn that ends on folded calls.

use gpui::px;

use super::agent::feed;
use super::agent_activity::{DIMS, click, give, part, shoot};
use super::agent_turn_end::{scene, steps_turn};
use super::{Scene, frame_fresh};
use crate::providers::Event;

pub(super) const FILE: &str = file!();

pub(super) const SCENES: &[Scene] = &[
    scene("agent-turn-box-short", agent_turn_box_short),
    scene("agent-done-card-run", agent_done_card_run),
];

/// The review's finding 1: a short turn whose messages wrap: its box as tall as its rows (none
/// scroll), well under 320 pt.
fn agent_turn_box_short() {
    shoot(
        "agent-turn-box-short",
        (700.0, 900.0),
        |n, cx, window, tab, _| {
            feed(cx, tab, |t, cx| t.send("Explain the parser".into(), cx));
            let long = "The parser reads the dates first, then the times, and only then the zone \
                    names, so a date with no zone still parses; the comparison after it works \
                    on the parsed values, never on the text, which is why the old test failed.";
            let mut events = steps_turn("s", 2);
            for e in &mut events {
                if let Event::MessageDone { text, .. } = e {
                    *text = long.into();
                }
            }
            events.push(Event::MessageDone {
                message: "s-last".into(),
                text: "That is the whole parser.".into(),
                parent: None,
            });
            events.push(Event::TurnDone {
                ok: true,
                message: None,
            });
            give(cx, tab, events);
            let _ = frame_fresh(cx, window);
            click(cx, window, part(cx, tab, n, "turn-folded"));
            for _ in 0..4 {
                let _ = frame_fresh(cx, window);
            }
            let b = part(cx, tab, n, "turn-box");
            let room = cx.read(|cx| {
                tab.read(cx)
                    .shot_turn_box()
                    .map(|b| f32::from(b.max_offset_for_scrollbar().y))
            });
            assert_eq!(room, Some(0.0), "{n}: nothing to scroll ({b:?})");
            assert!(b.size.height < px(320.), "{n}: under 320 ({b:?})");
        },
    );
}

/// The review's finding 2: a turn that ends on a run of calls (no last message): the run folds
/// to one line once done, and the Done card still shows under it.
fn agent_done_card_run() {
    shoot("agent-done-card-run", DIMS, |n, cx, window, tab, _| {
        feed(cx, tab, |t, cx| t.send("Run the checks".into(), cx));
        let mut events = steps_turn("r", 1);
        events.pop();
        for i in 1..3 {
            let cmd = format!("cargo test --bin fuxx more_{i}");
            events.push(Event::ToolStarted {
                id: format!("r-more{i}"),
                name: "Bash".into(),
                summary: cmd.clone(),
                parent: None,
                detail: Some(crate::providers::ToolDetail::Command(cmd)),
                writes: Vec::new(),
                texts: Vec::new(),
            });
            events.push(Event::ToolFinished {
                id: format!("r-more{i}"),
                ok: true,
                summary: "ok".into(),
                output: Some("ok".into()),
            });
        }
        events.push(Event::TurnDone {
            ok: true,
            message: None,
        });
        give(cx, tab, events);
        for _ in 0..2 {
            let _ = frame_fresh(cx, window);
        }
        assert!(
            cx.read(|cx| tab.read(cx).shot_part_now("done-card")),
            "{n}: the card under the folded run"
        );
    });
}
