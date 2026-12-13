//! Chore 40: the landing page's payoff clip, as four frames of one story in one window. Three
//! workspaces (api, web, docs), each with Claude at work beside its terminal; web's Claude asks
//! for a permission; ⇧⌘U (Go to What Needs You) jumps to it; it's allowed and all three work on.
//! The landing crossfades the four shots (fuxx-landing's `Payoff` section).

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{AnyWindowHandle, Entity, VisualTestAppContext, px, size};

use super::agent::agent_workspace;
use super::chrome::settle_frames;
use super::{Kind, Scene, Themes, shoot_with, shot_theme, shot_themes};
use crate::agent_tab::AgentTab;
use crate::layout_model::TabId;
use crate::sidebar::SidebarRow;
use crate::workspace::Workspace;
use fuxx_agent::agent_conversation::Answer;
use fuxx_agent::providers::{Event, ToolDetail};
use fuxx_term::status::Status;

/// This file, as `file!()` gives it: `registry::AREAS` pairs it with `SCENES`.
pub(super) const FILE: &str = file!();

const SOURCES: &[&str] = &[
    "crates/fuxx/src/sidebar.rs",
    "crates/fuxx/src/switcher.rs",
    "crates/fuxx/src/workspace_agent.rs",
    "crates/fuxx/src/agent_tab/mod.rs",
    "crates/fuxx-agent/src/agent_conversation/mod.rs",
    "crates/fuxx/src/agent_tab/permission_card.rs",
];

const fn frame(name: &'static str, run: fn()) -> Scene {
    Scene {
        name,
        run,
        themes: Themes::One,
        serial: false,
        kind: Kind::Visual,
        sources: SOURCES,
    }
}

pub(super) const SCENES: &[Scene] = &[
    frame("payoff-1-working", payoff_1_working),
    frame("payoff-2-waiting", payoff_2_waiting),
    frame("payoff-3-jump", payoff_3_jump),
    frame("payoff-4-back", payoff_4_back),
];

/// The story's frames, in order.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Stage {
    Working,
    Waiting,
    Jumped,
    Back,
}

/// Each workspace's terminal: what you ran there before handing over to Claude.
const SHELLS: [&str; 3] = [
    "~/code/api $ git pull\r\nAlready up to date.\r\n~/code/api $ cargo build\r\n   Compiling api v0.4.2 (/Users/me/code/api)\r\n    Finished `dev` profile [unoptimized + debuginfo] target(s) in 4.02s\r\n~/code/api $ ",
    "~/code/web $ npm test -- checkout\r\n\r\n FAIL  src/checkout.test.ts\r\n  \u{2715} applies the coupon once (31 ms)\r\n\r\nTests: 1 failed, 23 passed, 24 total\r\n~/code/web $ ",
    "~/code/docs $ mdbook serve\r\n 2026-11-30 10:12:04 [INFO] Book building has started\r\n 2026-11-30 10:12:04 [INFO] Serving on: http://localhost:3000\r\n",
];

/// The three workspaces: their label, folder, what you asked, and the command Claude runs.
const WORK: [(&str, &str, &str, &str); 3] = [
    (
        "api",
        "/Users/me/code/api",
        "Add rate limiting to the login route",
        "cargo test",
    ),
    (
        "web",
        "/Users/me/code/web",
        "Fix the flaky checkout test",
        "npm test",
    ),
    (
        "docs",
        "/Users/me/code/docs",
        "Document the new auth flow",
        "mdbook build",
    ),
];

/// A tool call `id` running `cmd` (Bash), not finished.
fn running(id: &str, cmd: &str) -> Event {
    Event::ToolStarted {
        id: id.into(),
        name: "Bash".into(),
        summary: cmd.into(),
        parent: None,
        detail: Some(ToolDetail::Command(cmd.into())),
        writes: Vec::new(),
        texts: Vec::new(),
    }
}

/// The agent tab working in `folder`.
fn tab_in(
    cx: &VisualTestAppContext,
    ws: &Entity<Workspace>,
    folder: &str,
) -> (TabId, Entity<AgentTab>) {
    cx.read(|cx| {
        ws.read(cx)
            .agents
            .iter()
            .find(|(_, slot)| slot.view.read(cx).folder() == std::path::Path::new(folder))
            .map(|(tab, slot)| (*tab, slot.view.clone()))
            .unwrap_or_else(|| panic!("an agent in {folder}"))
    })
}

/// The sidebar's row for workspace `label`: its status.
fn status_of(cx: &VisualTestAppContext, ws: &Entity<Workspace>, label: &str) -> Status {
    cx.read(|cx| {
        ws.read(cx)
            .rows(Instant::now())
            .iter()
            .find_map(|r| match r {
                SidebarRow::Workspace(r) if r.label == label => Some(r.status),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{label}'s row"))
    })
}

/// The story up to `stage`, shot as `name` (Mocha, 1200 × 760, the landing's frame).
fn payoff(name: &'static str, stage: Stage) {
    for &(slug, theme_name) in shot_themes() {
        let theme = shot_theme(theme_name);
        let slot: Rc<RefCell<Option<Entity<Workspace>>>> = Rc::default();
        let build = agent_workspace(theme, slot.clone(), |ws, window, cx| {
            for ((label, folder, _, _), shell) in WORK.into_iter().zip(SHELLS) {
                let folder = std::path::Path::new(folder);
                ws.open_shot_session(label, folder, shell, None, window, cx);
                let at = ws.sessions.position(|s| s.label() == label).expect(label);
                let id = ws.sessions.items()[at].id;
                ws.agent_beside(id, "claude", window, cx);
            }
            let api = ws.sessions.position(|s| s.label() == "api").expect("api");
            ws.select(api, window, cx);
        });
        let n = format!("{name}-{slug}");
        let m = n.clone();
        let path = shoot_with(
            name,
            slug,
            &theme,
            size(px(1200.0), px(760.0)),
            build,
            move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
                let ws = slot.borrow_mut().take().expect("the workspace");
                settle_frames(cx, window);
                // All three at work: asked, a command running, a few minutes in.
                for (i, (_, folder, ask, cmd)) in WORK.iter().enumerate() {
                    let (tab, view) = tab_in(cx, &ws, folder);
                    cx.update(|cx| {
                        view.update(cx, |t, cx| {
                            t.send((*ask).into(), cx);
                            t.shot_feed(vec![running(&format!("run-{i}"), cmd)], cx);
                        })
                    });
                    let ago = Duration::from_secs(60 * (3 + i as u64) + 10);
                    cx.update(|cx| ws.update(cx, |ws, cx| ws.shot_agent_since(tab, ago, cx)));
                }
                settle_frames(cx, window);
                for (label, ..) in WORK {
                    assert_eq!(status_of(cx, &ws, label), Status::Working, "{n}: {label}");
                }
                if stage >= Stage::Waiting {
                    // web's Claude asks to run the tests.
                    let (tab, view) = tab_in(cx, &ws, WORK[1].1);
                    cx.update(|cx| {
                        view.update(cx, |t, cx| {
                            t.shot_feed(
                                vec![Event::Permission {
                                    id: "p1".into(),
                                    tool: "Bash".into(),
                                    what: "npm test -- --runInBand".into(),
                                    detail: "npm test -- --runInBand".into(),
                                    always: None,
                                    about: None,
                                    by: None,
                                    plan: None,
                                }],
                                cx,
                            )
                        })
                    });
                    let ago = Duration::from_secs(40);
                    cx.update(|cx| ws.update(cx, |ws, cx| ws.shot_agent_since(tab, ago, cx)));
                    settle_frames(cx, window);
                    assert_eq!(status_of(cx, &ws, "web"), Status::Waiting, "{n}: web waits");
                    let shown = cx.read(|cx| ws.read(cx).sessions.active().map(|s| s.label()));
                    assert_eq!(shown.as_deref(), Some("api"), "{n}: api still shown");
                }
                if stage >= Stage::Jumped {
                    cx.update_window(window, |_, window, cx| {
                        ws.update(cx, |ws, cx| ws.jump_to_needing_you(window, cx))
                    })
                    .expect("jump");
                    settle_frames(cx, window);
                    let web = tab_in(cx, &ws, WORK[1].1).0;
                    let focused = cx.read(|cx| ws.read(cx).focused_agent_tab().map(|(t, _)| t));
                    assert_eq!(focused, Some(web), "{n}: jumped to web's Claude");
                }
                if stage >= Stage::Back {
                    let (_, view) = tab_in(cx, &ws, WORK[1].1);
                    cx.update(|cx| {
                        view.update(cx, |t, cx| {
                            t.answer(Answer::Allowed, cx).expect("allowed");
                            t.shot_feed(vec![running("run-web-2", "npm test -- --runInBand")], cx);
                        })
                    });
                    settle_frames(cx, window);
                    for (label, ..) in WORK {
                        assert_eq!(
                            status_of(cx, &ws, label),
                            Status::Working,
                            "{n}: {label} back"
                        );
                    }
                }
            },
        );
        println!("ui-shots: {m}: {}", path.display());
    }
}

fn payoff_1_working() {
    payoff("payoff-1-working", Stage::Working);
}

fn payoff_2_waiting() {
    payoff("payoff-2-waiting", Stage::Waiting);
}

fn payoff_3_jump() {
    payoff("payoff-3-jump", Stage::Jumped);
}

fn payoff_4_back() {
    payoff("payoff-4-back", Stage::Back);
}
