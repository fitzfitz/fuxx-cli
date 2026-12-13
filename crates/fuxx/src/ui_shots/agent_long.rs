//! A long chat (the agent tab's perf chore, 2026-11-24): about 3,000 rows of turns, tool runs,
//! lanes and markdown, then a live reply streaming. It draws, scrolls to the top and back, and
//! logs each frame's time (indicative: the machine and the run vary).

use std::time::{Duration, Instant};

use gpui::{AnyWindowHandle, Entity, ListOffset, VisualTestAppContext, px};

use super::agent::{feed, scene_sized};
use super::{Kind, Scene, Themes, frame_fresh};
use crate::agent_long_chat::{delta, history};
use crate::agent_tab::AgentTab;

pub(super) const FILE: &str = file!();

const SOURCES: &[&str] = &[
    "crates/fuxx/src/agent_tab/mod.rs",
    "crates/fuxx/src/agent_tab/rows.rs",
    "crates/fuxx/src/agent_chat.rs",
    "crates/fuxx/src/agent_view_cache.rs",
    "crates/fuxx-agent/src/agent_items.rs",
    "crates/fuxx-agent/src/agent_conversation/mod.rs",
    "crates/fuxx/src/agent_long_chat.rs",
];

pub(super) const SCENES: &[Scene] = &[
    Scene {
        name: "agent-long-chat",
        run: agent_long_chat,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: SOURCES,
    },
    Scene {
        name: "agent-scroll-streaming",
        run: agent_scroll_streaming,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: SOURCES,
    },
];

/// Chore 47 (your words: "when the agent [is] generating text … I scroll fast, it scrolls
/// infinitely and jumpy, it cannot touch the bottom unless I stop"): a reply streams while a
/// trackpad flick runs: up first (the chat stops following), then a decaying flick down to the
/// end, a piece of the reply each frame. Once the flick reaches the end, the chat must sit at
/// the end and follow, every frame after.
pub(super) fn agent_scroll_streaming() {
    scene_sized(
        "agent-scroll-streaming",
        (1100.0, 900.0),
        |n, cx, window, tab| {
            use gpui::{Modifiers, ScrollDelta, ScrollWheelEvent, TouchPhase, point};
            feed(cx, tab, |t, cx| t.shot_history(history(120), cx));
            feed(cx, tab, |t, cx| t.send("Keep going".into(), cx));
            let _ = frame_fresh(cx, window);
            let list = cx.read(|cx| tab.read(cx).shot_list());
            let at = point(px(600.), px(400.));
            let wheel = |cx: &mut VisualTestAppContext, dy: f32| {
                cx.simulate_event(
                    window,
                    ScrollWheelEvent {
                        position: at,
                        delta: ScrollDelta::Pixels(point(px(0.), px(dy))),
                        modifiers: Modifiers::none(),
                        touch_phase: TouchPhase::Moved,
                    },
                );
            };
            // At the end: the last row's bottom at the visible area's bottom (within a point).
            let at_end = |list: &gpui::ListState| {
                let n = list.item_count();
                let view = list.viewport_bounds();
                n > 0
                    && list
                        .bounds_for_item(n - 1)
                        .is_some_and(|b| (b.bottom() - view.bottom()).abs() <= px(1.))
            };
            let mut piece = 0;
            let mut stream = |cx: &mut VisualTestAppContext| {
                piece += 1;
                feed(cx, tab, |t, cx| {
                    t.shot_feed(
                        vec![delta(
                            "live",
                            &format!("piece {piece} of the reply, a line or so of words. "),
                        )],
                        cx,
                    )
                });
            };
            // Up: the chat stops following.
            for _ in 0..6 {
                wheel(cx, 120.);
                stream(cx);
                let _ = frame_fresh(cx, window);
            }
            assert!(!list.is_following_tail(), "{n}: scrolled up, not following");
            // A flick down, decaying, a piece streaming each frame.
            let mut log = Vec::new();
            let mut reached = None;
            for (k, dy) in [
                140., 130., 120., 110., 100., 90., 80., 70., 60., 50., 40., 30., 24., 18., 12., 8.,
                5., 3., 2., 1.,
            ]
            .into_iter()
            .enumerate()
            {
                wheel(cx, -dy);
                stream(cx);
                let _ = frame_fresh(cx, window);
                let end = at_end(&list);
                let following = list.is_following_tail();
                log.push((k, end, following));
                if end && reached.is_none() {
                    reached = Some(k);
                }
            }
            // Then the flick is over: a few more pieces.
            for _ in 0..5 {
                stream(cx);
                let _ = frame_fresh(cx, window);
                log.push((99, at_end(&list), list.is_following_tail()));
            }
            let k =
                reached.unwrap_or_else(|| panic!("{n}: the flick never reached the end: {log:?}"));
            assert!(
                log.iter()
                    .filter(|(f, ..)| *f >= k)
                    .all(|(_, end, following)| *end && *following),
                "{n}: once at the end it stays there, following: {log:?}"
            );
        },
    );
}

const ROWS: usize = 3_000;

pub(super) fn agent_long_chat() {
    scene_sized("agent-long-chat", (1100.0, 900.0), check);
}

/// One frame drawn, timed.
fn timed(cx: &mut VisualTestAppContext, window: AnyWindowHandle) -> Duration {
    let t = Instant::now();
    let _ = frame_fresh(cx, window);
    t.elapsed()
}

fn check(n: &str, cx: &mut VisualTestAppContext, window: AnyWindowHandle, tab: &Entity<AgentTab>) {
    // An empty tab's frame first: what drawing and reading a frame back costs here at all.
    let empty = timed(cx, window);
    // The long-chat milestone's measure: a real transcript when FUXX_BENCH_TRANSCRIPT names
    // one (it stays where it is), else the made-up history.
    let real = std::env::var_os("FUXX_BENCH_TRANSCRIPT")
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|text| fuxx_agent::providers::claude::transcript_events(&text));
    let is_real = real.is_some();
    feed(cx, tab, |t, cx| {
        t.shot_history(real.unwrap_or_else(|| history(ROWS)), cx)
    });
    let rows = cx.read(|cx| tab.read(cx).shot_items().len());
    assert!(is_real || rows >= ROWS, "{n}: {rows} items restored");
    let first = timed(cx, window);
    feed(cx, tab, |t, cx| t.send("Keep going".into(), cx));
    // A reply streaming: a frame after each piece.
    let mut streaming = Vec::new();
    for i in 0..10 {
        feed(cx, tab, |t, cx| {
            t.shot_feed(
                vec![delta("live", &format!("piece {i} of the reply. "))],
                cx,
            )
        });
        streaming.push(timed(cx, window));
    }
    let list = cx.read(|cx| tab.read(cx).shot_list());
    let end = list.item_count();
    assert!(is_real || end > ROWS / 2, "{n}: {end} rows in the list");
    // To the top and back.
    list.scroll_to(ListOffset {
        item_ix: 0,
        offset_in_item: px(0.),
    });
    let top = timed(cx, window);
    assert_eq!(list.logical_scroll_top().item_ix, 0, "{n}: at the top");
    list.scroll_to(ListOffset {
        item_ix: end - 1,
        offset_in_item: px(0.),
    });
    let back = timed(cx, window);
    assert!(
        list.logical_scroll_top().item_ix > end / 2,
        "{n}: back at the end"
    );
    let worst = streaming.iter().max().copied().unwrap_or_default();
    eprintln!(
        "{n}: {rows} items, {end} rows; empty tab's frame {empty:?}, first frame {first:?}, \
         streaming frames worst {worst:?} (all {streaming:?}), top {top:?}, back {back:?}"
    );
}
