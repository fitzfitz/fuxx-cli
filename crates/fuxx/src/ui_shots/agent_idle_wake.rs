//! The chore after M11ba's scenes (note 100): Enter twice on an asleep tab, `/compact` waiting for
//! the same check, `/new` starting with a held pick, and an asleep tab whose agent was removed.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{Entity, VisualTestAppContext, px, size};

use super::agent::agent_workspace;
use super::agent_box::{agy_text, feed, notices, run_scene, said, start, turn_done, written};
use super::agent_idle::SOURCES;
use super::chrome::settle_frames;
use super::{Kind, Scene, Themes, shoot_with, shot_theme};
use crate::agent_box::Change;
use crate::agent_tab::AgentTab;
use crate::layout_model::TabKind;
use crate::shared_commands::Shared;
use crate::workspace_agent::Holder;
use fuxx_agent::providers::Event;
use fuxx_agent::providers::agy::AGY;
use fuxx_agent::providers::claude::CLAUDE;
use fuxx_term::status::Status;

pub(super) const FILE: &str = file!();

pub(super) const SCENES: &[Scene] = &[
    Scene {
        name: "agent-idle-wake",
        run: agent_idle_wake,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: SOURCES,
    },
    Scene {
        name: "agent-idle-new",
        run: agent_idle_new,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: SOURCES,
    },
    Scene {
        name: "agent-idle-gone",
        run: agent_idle_gone,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: SOURCES,
    },
];

/// The box's text, as typed.
fn type_in(cx: &mut VisualTestAppContext, tab: &Entity<AgentTab>, text: &str) {
    let text = text.to_string();
    feed(cx, tab, move |t, cx| {
        t.shot_composer().update(cx, |c, cx| c.set_text(text, cx))
    });
}

fn box_text(cx: &VisualTestAppContext, tab: &Entity<AgentTab>) -> String {
    cx.read(|cx| tab.read(cx).shot_composer().read(cx).text().to_string())
}

/// The chore after M11ba (deferred minors 1 and 3): Enter on an asleep Claude tab, more typed and
/// Enter again while the check runs — the first message goes, then only what was added; asleep
/// again, `/compact` waits for the same check before anything starts, then goes.
fn agent_idle_wake() {
    run_scene(
        "agent-idle-wake",
        &CLAUDE,
        start(None, None),
        |n, cx, tab, _| {
            let waking = |cx: &VisualTestAppContext| cx.read(|cx| tab.read(cx).shot_waking());
            let asleep = |cx: &VisualTestAppContext| cx.read(|cx| tab.read(cx).asleep());
            feed(cx, tab, |t, cx| t.send("Fix the parser".into(), cx));
            feed(cx, tab, |t, cx| t.shot_feed(vec![turn_done()], cx));
            feed(cx, tab, |t, cx| t.shot_sleep(cx));
            let first = "Now the lexer";
            type_in(cx, tab, first);
            feed(cx, tab, |t, cx| t.send(first.into(), cx));
            assert!(waking(cx), "{n}: the check runs");
            let more = "Now the lexer and the tests";
            type_in(cx, tab, more);
            feed(cx, tab, |t, cx| t.send(more.into(), cx));
            feed(cx, tab, |t, cx| {
                t.resume_after_classic(first.into(), Holder::Free, None, cx)
            });
            assert_eq!(
                said(cx, tab),
                ["Fix the parser", "Now the lexer", "and the tests"],
                "{n}: the first, then only what was added"
            );
            assert_eq!(box_text(cx, tab), "", "{n}");

            // Asleep again: `/compact` starts nothing until the check says it's free.
            feed(cx, tab, |t, cx| {
                t.shot_feed(vec![turn_done(), turn_done()], cx)
            });
            assert_eq!(cx.read(|cx| tab.read(cx).status()), Status::Done, "{n}");
            feed(cx, tab, |t, cx| t.shot_sleep(cx));
            feed(cx, tab, |t, cx| t.run_shared(Shared::Compact, cx));
            assert!(asleep(cx) && waking(cx), "{n}: the check first");
            feed(cx, tab, |t, cx| {
                t.resume_after_classic(String::new(), Holder::Free, None, cx)
            });
            assert!(!asleep(cx), "{n}: started");
            let lines = written(cx, tab);
            let last = lines.last().expect("a line").to_string();
            assert!(last.contains("/compact"), "{n}: {last}");
            println!("ui-shots: {n}: one message each, /compact after the check");
        },
    );
}

/// The chore after M11ba (deferred minor 4): agy (its `/new` restarts it) mid-turn, a model picked,
/// then `/new`: at the turn's end the new conversation starts with the picked model, and nothing
/// stays held to restart it again.
fn agent_idle_new() {
    run_scene(
        "agent-idle-new",
        &AGY,
        start(Some("accept-edits"), None),
        |n, cx, tab, told| {
            feed(cx, tab, |t, cx| t.send("Say hello in one word".into(), cx));
            let mut events = agy_text();
            let done = (events.iter())
                .position(|e| matches!(e, Event::TurnDone { .. }))
                .expect("a turn end");
            let rest = events.split_off(done);
            feed(cx, tab, |t, cx| t.shot_feed(events, cx));
            let flash = Change::Model {
                id: "gemini-3.8-flash-low".into(),
                effort: None,
            };
            feed(cx, tab, |t, cx| t.choose(flash, cx));
            feed(cx, tab, |t, cx| t.run_shared(Shared::New, cx));
            feed(cx, tab, |t, cx| t.shot_feed(rest, cx));
            // A scene's tab has no process: its new start is what it tells it starts with.
            assert_eq!(
                told.borrow().last().cloned(),
                Some((
                    Some("gemini-3.8-flash-low".into()),
                    None,
                    Some("accept-edits".into())
                )),
                "{n}: the new conversation starts with the pick"
            );
            let held = cx.read(|cx| tab.read(cx).waiting_change().cloned());
            assert_eq!(held, None, "{n}: nothing left to restart it");
            println!("ui-shots: {n}: /new starts with the pick");
        },
    );
}

/// The chore after M11ba (deferred minor 2): an asleep tab whose agent is gone (an added agent
/// removed in Settings): your message gets an answer — a notice, the text kept — and Enter
/// again checks again, never silently nothing.
fn agent_idle_gone() {
    let n = "agent-idle-gone";
    let theme = shot_theme("Catppuccin Mocha");
    let slot: Rc<RefCell<Option<Entity<crate::workspace::Workspace>>>> = Rc::default();
    let build = agent_workspace(theme, slot.clone(), |ws, window, cx| {
        let web = std::path::Path::new("/Users/me/code/web");
        ws.open_shot_session("web", web, super::SHELL_TEXT, None, window, cx);
        let web = ws.sessions.position(|s| s.label() == "web").expect("web");
        let id = ws.sessions.items()[web].id;
        ws.agent_beside(id, "claude", window, cx);
    });
    shoot_with(
        n,
        "mocha",
        &theme,
        size(px(720.0), px(480.0)),
        build,
        |cx, window| {
            let ws = slot.borrow_mut().take().expect("the workspace");
            settle_frames(cx, window);
            let (tab, view) = cx.read(|cx| {
                let (tab, slot) = ws.read(cx).agents.iter().next().expect("the tab");
                (*tab, slot.view.clone())
            });
            feed(cx, &view, |t, cx| t.send("Fix the parser".into(), cx));
            feed(cx, &view, |t, cx| t.shot_feed(vec![turn_done()], cx));
            feed(cx, &view, |t, cx| t.shot_sleep(cx));
            cx.update(|cx| {
                ws.update(cx, |ws, _| {
                    let mut kind = ws.model.tab(tab).expect("the tab").kind.clone();
                    if let TabKind::Agent { provider, .. } = &mut kind {
                        *provider = "removed-agent".into();
                    }
                    ws.model.set_kind(tab, kind);
                })
            });
            let text = "Now the lexer";
            type_in(cx, &view, text);
            feed(cx, &view, |t, cx| t.send(text.into(), cx));
            settle_frames(cx, window);
            cx.read(|cx| {
                let t = view.read(cx);
                assert!(!t.shot_waking(), "{n}: answered, not stuck");
                assert!(t.asleep(), "{n}: nothing started");
            });
            assert_eq!(box_text(cx, &view), text, "{n}: your text kept");
            let notice = notices(cx, &view).last().cloned().unwrap_or_default();
            assert!(notice.starts_with("Couldn't check"), "{n}: {notice}");
            println!("ui-shots: {n}: a notice, the text kept");
        },
    );
}
