//! A page kept for the agent that uses it (Browser 2), in a whole workspace: by the status of its tab, whatever the agent
//! works on.

use std::time::Instant;

use super::agent_box::{feed, turn_done};
use super::tab_calls::{Stage, stage};
use super::{Kind, Scene, Themes};
use crate::browser_host::provider_agent;
use fuxx_agent::providers::{Event, LaneControls, LaneEnd};
use fuxx_browser::drive::{Driver, Hold};
use fuxx_browser_ui::tab::BrowserTab;
use fuxx_term::status::Status;
use fuxx_terminal_ui::layout::TerminalLayout;
use fuxx_workspace::model::TabId;
use gpui::Entity;

/// This file, as `file!()` gives it (`registry::AREAS`).
pub(super) const FILE: &str = file!();

/// What tells a page what its agent does besides its steps.
const SOURCES: &[&str] = &[
    "crates/fuxx/src/browser_host/commands/",
    "crates/fuxx/src/tab_calls/deliver.rs",
    "crates/fuxx/src/agent_tab/mod.rs",
    "crates/fuxx/src/status_change/mod.rs",
    "crates/fuxx/src/workspace.rs",
    "crates/fuxx-browser/src/drive/driver.rs",
    "crates/fuxx-browser/src/drive/driver/holding.rs",
];

/// This area's scenes (`registry.rs` runs them in its `ORDER`).
pub(super) const SCENES: &[Scene] = &[
    scene("agent-browser-kept", kept_for_an_agent_tab),
    scene("terminal-browser-kept", kept_for_a_terminal),
];

const fn scene(name: &'static str, run: fn()) -> Scene {
    Scene {
        name,
        run,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: SOURCES,
    }
}

/// A browser tab beside the stage's agent tab.
fn page(s: &mut Stage) -> Entity<BrowserTab> {
    let (tab, ws) = (s.tabs[0].0, s.ws.clone());
    let page = s.cx.update_window(s.window, |_, window, cx| {
        ws.update(cx, |ws, cx| {
            let (at, pane) = ws.model.locate(tab)?;
            let page = ws.another_browser_tab(at, pane, Some("localhost:3000"), window, cx)?;
            ws.browser_tab(page).cloned()
        })
    });
    page.expect("the window").expect("a browser tab")
}

fn driver<R>(s: &mut Stage, page: &Entity<BrowserTab>, f: impl FnOnce(&mut Driver) -> R) -> R {
    s.cx.update(|cx| page.update(cx, |page, cx| page.driver(f, cx)))
}

fn hold(s: &mut Stage, page: &Entity<BrowserTab>) -> &'static str {
    driver(s, page, |d| match d.hold(Instant::now()) {
        Hold::Free => "free",
        Hold::Away => "away",
        Hold::Rests(_) => "rests",
        Hold::Acts(_) => "acts",
        Hold::Works(_) => "works",
    })
}

/// The agent in `tab` does a step on `page`.
fn step(s: &mut Stage, page: &Entity<BrowserTab>, tab: TabId, told: bool) {
    let agent = provider_agent(tab.0, "agy", told);
    let who = agent.who.clone();
    s.cx.update(|cx| page.update(cx, |page, _| page.meet_agent(agent)));
    driver(s, page, |d| d.step(who, Instant::now()));
    assert_eq!(hold(s, page), "acts");
}

fn answered(s: &mut Stage, page: &Entity<BrowserTab>, tab: TabId) {
    driver(s, page, |d| d.answered(tab.0, Instant::now()));
}

fn runs(id: &str, name: &str) -> Event {
    Event::ToolStarted {
        id: id.into(),
        name: name.into(),
        summary: "what it does".into(),
        parent: None,
        detail: None,
        writes: Vec::new(),
        texts: Vec::new(),
    }
}

fn done(id: &str) -> Event {
    Event::ToolFinished {
        id: id.into(),
        ok: true,
        summary: String::new(),
        output: None,
    }
}

/// Antigravity starts a server that goes on running, then uses the page: the page is its own until its work is over, a
/// subagent's too, but while it waits for you.
fn kept_for_an_agent_tab() {
    stage("agent-browser-kept", &["agy"], false, |s| {
        let agent = s.view(0);
        feed(s.cx, &agent, |t, cx| t.send("check the page".into(), cx));
        let (tab, page) = (s.tabs[0].0, page(s));
        s.events(0, vec![runs("server", "execute"), runs("click", "Browser")]);
        step(s, &page, tab, true);
        answered(s, &page, tab);
        s.events(0, vec![done("click")]);
        assert_eq!(hold(s, &page), "works", "the server still runs");
        s.events(0, vec![runs("edit", "edit"), done("edit")]);
        assert_eq!(hold(s, &page), "works", "on a file");
        s.events(
            0,
            vec![Event::Permission {
                id: "ask".into(),
                tool: "execute".into(),
                what: "rm -rf build".into(),
                detail: String::new(),
                always: None,
                about: None,
                by: None,
                plan: None,
            }],
        );
        assert_eq!(hold(s, &page), "rests", "it waits for you");
        s.events(0, vec![Event::AskWithdrawn { id: "ask".into() }]);
        assert_eq!(hold(s, &page), "works", "and goes on");
        s.events(
            0,
            vec![
                Event::SubagentStarted {
                    id: "lane".into(),
                    parent: None,
                    label: "Tester".into(),
                    kind: "tester".into(),
                    task: "test it".into(),
                    model: None,
                    controls: LaneControls::default(),
                },
                turn_done(),
            ],
        );
        assert_eq!(hold(s, &page), "works", "its subagent still does");
        s.events(
            0,
            vec![Event::SubagentEnded {
                id: "lane".into(),
                end: LaneEnd::Done,
            }],
        );
        assert_eq!(hold(s, &page), "free");
    });
}

/// An agent in a terminal: its page goes free as the terminal is done, or closed while it works.
fn kept_for_a_terminal() {
    stage("terminal-browser-kept", &["agy"], false, |s| {
        let (ws, page) = (s.ws.clone(), page(s));
        let opened = s.cx.update_window(s.window, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                let home = std::path::Path::new(super::API);
                ws.open_shot_session("codex", home, "", None, window, cx);
                let index = ws.sessions.items().len() - 1;
                let tab = ws.model.terminal_tab(ws.sessions.items()[index].id);
                (index, tab.expect("its tab"))
            })
        });
        let (index, tab) = opened.expect("the window");
        let turns = |s: &mut Stage, status: Status| {
            s.cx.update(|cx| ws.update(cx, |ws, cx| ws.set_status(index, status, false, cx)));
        };
        for closes in [false, true] {
            step(s, &page, tab, false);
            turns(s, Status::Working);
            answered(s, &page, tab);
            assert_eq!(hold(s, &page), "works");
            turns(s, Status::Waiting);
            assert_eq!(hold(s, &page), "rests");
            turns(s, Status::Working);
            if closes {
                let closed = s.cx.update_window(s.window, |_, window, cx| {
                    ws.update(cx, |ws, cx| ws.close_at(index, window, cx));
                });
                closed.expect("the window");
            } else {
                turns(s, Status::Done);
            }
            assert_eq!(hold(s, &page), "free", "closed: {closes}");
        }
    });
}
