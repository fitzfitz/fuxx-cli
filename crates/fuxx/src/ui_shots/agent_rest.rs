//! Restored agent tabs that rest until they are opened (chore, 2026-12-30): one opened beside two resting ones, and
//! (State) what opens one: 0.3 s on screen, `read_tab`, `ask_tab`, "Open in classic view".

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{Context, Entity, px, size};
use serde_json::json;

use super::agent::agent_workspace;
use super::agent_box::{feed, notices, said};
use super::chrome::settle_frames;
use super::tab_calls::{Stage, stage_with};
use super::{Kind, Scene, Themes, shoot_with, shot_theme, shot_themes};
use crate::agent_tab::opening::resting;
use crate::agent_tab::tab_item::AgentData;
use crate::workspace::Workspace;
use crate::workspace_agent::Holder;
use fuxx_agent::agent_process::ProcessEvent;
use fuxx_agent::providers::{Event, Past};
use fuxx_term::status::Status;

pub(super) const FILE: &str = file!();

const SOURCES: &[&str] = &[
    "crates/fuxx/src/agent_tab/opening/",
    "crates/fuxx/src/tab_calls/reads.rs",
    "crates/fuxx/src/agent_tab/mod.rs",
    "crates/fuxx/src/workspace_agent.rs",
];

const fn state(name: &'static str, run: fn()) -> Scene {
    Scene {
        name,
        run,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: SOURCES,
    }
}

pub(super) const SCENES: &[Scene] = &[
    Scene {
        name: "agent-rest",
        run: agent_rest,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: SOURCES,
    },
    state("agent-rest-shown", agent_rest_shown),
    state("agent-rest-read", agent_rest_read),
    state("agent-rest-called", agent_rest_called),
    state("agent-rest-classic", agent_rest_classic),
    state("agent-rest-refused", agent_rest_refused),
    state("agent-rest-failed", agent_rest_failed),
    state("agent-rest-later", agent_rest_later),
];

const WEB: &str = "/Users/me/code/web";
/// Past what a tab is on screen before it opens.
const STAYED: Duration = Duration::from_millis(350);

fn saved(title: &str) -> AgentData {
    AgentData {
        conversation: Some(title.replace(' ', "-")),
        title: Some(title.into()),
        worked: Some(Vec::new()),
        ..AgentData::new("claude+native", WEB.into())
    }
}

/// Three Claude tabs as a restart leaves them, the last one shown.
fn restored(ws: &mut Workspace, _: &mut gpui::Window, _: &mut Context<Workspace>) {
    let pane = ws.model.focused_pane().expect("a pane");
    for title in ["fix the login", "chart colours", "release notes"] {
        let added = ws.model.add_tab(pane, saved(title).boxed());
        added.expect("an agent tab");
    }
    ws.agents.rest(resting(&ws.model));
    ws.sync();
}

/// Its agent is there and tells the chat: you said `text`, it answered `answer`.
fn chat(text: &str, answer: &str) -> Vec<Event> {
    let answered = Event::MessageDone {
        message: "m-0".into(),
        text: answer.into(),
        parent: None,
    };
    let started = Event::Started {
        conversation: text.replace(' ', "-"),
        model: None,
    };
    vec![
        Event::History(vec![Past::you(text), Past::Event(answered)]),
        started,
    ]
}

impl Stage<'_> {
    /// Which of the tabs rest.
    fn rest(&self) -> Vec<bool> {
        let tabs = self.tabs.iter();
        self.cx.read(|cx| {
            tabs.map(|(tab, view)| {
                let rests = view.read(cx).rests_unopened();
                let slot = self.ws.read(cx).agents.known(*tab);
                assert_eq!(slot.asleep, rests, "the chrome's word");
                rests
            })
            .collect()
        })
    }

    fn show(&mut self, i: usize) {
        let (ws, tab) = (self.ws.clone(), self.tabs[i].0);
        self.cx
            .update_window(self.window, |_, window, cx| {
                ws.update(cx, |ws, cx| ws.select_tab(tab, window, cx))
            })
            .expect("the window");
        settle_frames(self.cx, self.window);
    }

    fn pass(&mut self, time: Duration) {
        self.cx.advance_clock(time);
        self.cx.run_until_parked();
    }

    fn comes(&mut self, i: usize, text: &str, answer: &str) {
        let view = self.view(i);
        feed(self.cx, &view, |t, cx| t.shot_booted(cx));
        self.events(i, chat(text, answer));
    }
}

/// Only the tab that stays on screen starts; one stepped past doesn't.
fn agent_rest_shown() {
    stage_with("agent-rest-shown", restored, true, |s| {
        assert_eq!(s.rest(), [true; 3], "none starts at once");
        s.pass(STAYED);
        assert_eq!(s.rest(), [true, true, false], "the shown one");
        s.show(1);
        s.pass(Duration::from_millis(100));
        s.show(0);
        s.pass(Duration::from_millis(250));
        assert_eq!(s.rest(), [true, true, false], "stepped past");
        s.pass(Duration::from_millis(100));
        assert_eq!(s.rest(), [false, true, false], "stayed");
        // What you write at once waits for the chat, then goes after it.
        let view = s.view(0);
        feed(s.cx, &view, |t, cx| t.send("and the logout".into(), cx));
        assert!(said(s.cx, &view).is_empty(), "held");
        s.comes(0, "fix the login", "Fixed.");
        assert_eq!(said(s.cx, &view), ["fix the login", "and the logout"]);
        println!("ui-shots: agent-rest-shown: only what stays on screen starts");
    });
}

/// A resting tab's chat read by another tab's tools: it starts, and the answer comes with the chat; with a limit.
fn agent_rest_read() {
    stage_with("agent-rest-read", restored, true, |s| {
        s.pass(STAYED);
        s.comes(2, "release notes", "Written.");
        let name = s.handle(0);
        let read = s.tool(2, "tab.read", json!({ "tab": name }));
        s.until("opened", |s| !s.rest()[0]);
        assert_eq!(s.rest(), [false, true, false], "that one alone");
        s.pass(Duration::from_secs(5));
        assert!(read.replies.try_recv().is_err(), "nothing to read yet");
        s.comes(0, "fix the login", "Fixed: the token had expired.");
        let heard = s.hears(&read);
        assert!(heard.contains("the token had expired"), "{heard}");

        let name = s.handle(1);
        let read = s.tool(2, "tab.read", json!({ "tab": name }));
        s.until("opened", |s| !s.rest()[1]);
        s.pass(Duration::from_secs(61));
        let heard = s.hears(&read);
        assert!(heard.contains("still starting"), "{heard}");
        println!("ui-shots: agent-rest-read: the answer comes with the chat");
    });
}

/// A call opens it: the message waits for the chat, and the chat read back is not its answer.
fn agent_rest_called() {
    stage_with("agent-rest-called", restored, true, |s| {
        s.pass(STAYED);
        s.comes(2, "release notes", "Written.");
        let name = s.handle(0);
        let call = json!({ "tab": name, "message": "is it fixed?", "wait": 600 });
        let asked = s.tool(2, "tab.ask", call);
        s.until("opened", |s| !s.rest()[0]);
        let view = s.view(0);
        assert!(said(s.cx, &view).is_empty(), "held");
        s.comes(0, "fix the login", "An old answer.");
        let last = said(s.cx, &view).pop().unwrap_or_default();
        assert!(last.ends_with("is it fixed?"), "{last}");
        assert!(asked.replies.try_recv().is_err(), "the old answer is none");
        s.answers(0, "Yes, it is.");
        let heard = s.hears(&asked);
        assert!(heard.contains("Yes, it is."), "{heard}");
        println!("ui-shots: agent-rest-called: the call waits for the chat");
    });
}

/// An agent that can't open the chat (not logged in) says so and tells no chat: what waited for it goes, to fail with
/// the agent's own words, and a reader hears what there is.
fn agent_rest_refused() {
    stage_with("agent-rest-refused", restored, true, |s| {
        s.pass(STAYED);
        s.comes(2, "release notes", "Written.");
        let name = s.handle(0);
        let read = s.tool(2, "tab.read", json!({ "tab": name }));
        s.until("opened", |s| !s.rest()[0]);
        let view = s.view(0);
        feed(s.cx, &view, |t, cx| t.shot_booted(cx));
        feed(s.cx, &view, |t, cx| t.send("and the logout".into(), cx));
        assert!(said(s.cx, &view).is_empty(), "held");
        s.events(0, vec![Event::Error("Log in first".into())]);
        assert_eq!(said(s.cx, &view), ["and the logout"], "not kept waiting");
        let heard = s.hears(&read);
        assert!(!heard.contains("still starting"), "{heard}");
        println!("ui-shots: agent-rest-refused: nothing waits for a chat that won't come");
    });
}

/// Its agent can't start: a call that waited for the chat fails, once, the next one gets its turn, and what you wrote is
/// back in the box.
fn agent_rest_failed() {
    let crashes: [fn() -> ProcessEvent; 2] = [
        || ProcessEvent::SpawnFailed("no such file".into()),
        || ProcessEvent::Exited {
            code: Some(1),
            stderr_tail: "no such file".into(),
        },
    ];
    for crash in crashes {
        stage_with("agent-rest-failed", restored, true, move |s| {
            s.pass(STAYED);
            s.comes(2, "release notes", "Written.");
            let (name, view) = (s.handle(0), s.view(0));
            let call = |message: &str| json!({ "tab": name, "message": message, "wait": 600 });
            let first = s.tool(2, "tab.ask", call("is it fixed?"));
            s.until("opened", |s| !s.rest()[0]);
            let second = s.tool(1, "tab.ask", call("is it out?"));
            s.until("in line", |s| s.waiting(0) == ["is it out?"]);
            feed(s.cx, &view, |t, cx| t.shot_booted(cx));
            feed(s.cx, &view, |t, cx| t.send("and the logout".into(), cx));
            feed(s.cx, &view, |t, cx| t.shot_process(crash(), cx));
            let heard = s.hears(&first);
            assert!(heard.contains("no such file"), "{heard}");
            let boxed = |s: &Stage| {
                s.cx.read(|cx| view.read(cx).shot_composer().read(cx).text().to_string())
            };
            assert_eq!(boxed(s), "and the logout", "yours is back");
            s.until("its turn", |s| {
                let last = said(s.cx, &view).pop().unwrap_or_default();
                last.ends_with("is it out?")
            });
            assert!(second.replies.try_recv().is_err(), "it goes on");
            s.answers(0, "Yes, it is.");
            let heard = s.hears(&second);
            assert!(heard.contains("Yes, it is."), "{heard}");
        });
    }
    println!("ui-shots: agent-rest-failed: one call fails, the next has its turn");
}

/// The chat that didn't come at the first start (its classic view had it, or nobody was logged in) comes at a later
/// one, and what is sent waits for it then too. Until it is there the tab stays awake.
fn agent_rest_later() {
    stage_with("agent-rest-later", restored, true, |s| {
        let starting = |s: &Stage, i: usize| {
            let view = s.view(i);
            s.cx.read(|cx| view.read(cx).busy().starting)
        };
        s.pass(STAYED);
        let shown = s.view(2);
        feed(s.cx, &shown, |t, cx| t.shot_booted(cx));
        assert!(starting(s, 2), "no sleep before the chat");
        s.events(2, chat("release notes", "Written."));
        assert!(!starting(s, 2), "its chat is in");

        s.show(0);
        s.pass(STAYED);
        let view = s.view(0);
        feed(s.cx, &view, |t, cx| {
            t.shot_history_held(Vec::new(), Holder::Held, cx);
            let text = Some("and the logout".into());
            t.resume_after_classic(text, Holder::Free, None, cx);
        });
        assert!(said(s.cx, &view).is_empty(), "held");
        s.events(0, chat("fix the login", "Fixed."));
        assert_eq!(said(s.cx, &view), ["fix the login", "and the logout"]);

        s.show(1);
        s.pass(STAYED);
        let view = s.view(1);
        feed(s.cx, &view, |t, cx| {
            t.shot_booted(cx);
            t.send("and a legend".into(), cx);
        });
        let hint = fuxx_agent::providers::acp::login_hint("claude").expect("its words");
        s.events(1, vec![Event::Error(hint.into())]);
        assert_eq!(said(s.cx, &view), ["and a legend"]);
        s.events(1, vec![Event::Error(hint.into())]);
        feed(s.cx, &view, |t, cx| t.retry_after_login(cx));
        let left = s.cx.read(|cx| view.read(cx).shot_items().len());
        assert_eq!(left, 0, "sent again after the chat, both errors gone");
        s.events(1, chat("chart colours", "Blue."));
        assert_eq!(said(s.cx, &view), ["chart colours", "and a legend"]);
        println!("ui-shots: agent-rest-later: a later start brings the chat too");
    });
}

/// Its classic view opens once its chat is in: the tab is never left without it.
fn agent_rest_classic() {
    stage_with("agent-rest-classic", restored, true, |s| {
        s.pass(STAYED);
        let (ws, tab, view) = (s.ws.clone(), s.tabs[0].0, s.view(0));
        s.cx.update_window(s.window, |_, window, cx| {
            ws.update(cx, |ws, cx| ws.open_classic(tab, window, cx))
        })
        .expect("the window");
        // Its conversation's id is none Claude has, so the ask is answered in the chat and opens nothing.
        let asked = |s: &Stage| !notices(s.cx, &view).is_empty();
        assert!(!s.rest()[0] && !asked(s), "it starts first");
        s.comes(0, "fix the login", "Fixed.");
        assert!(asked(s), "then its classic view");
        assert_eq!(said(s.cx, &view), ["fix the login"], "its chat is there");
        println!("ui-shots: agent-rest-classic: after its chat");
    });
}

/// One just opened, its chat on its way, beside a sidebar whose other agents rest: Idle, no age.
fn agent_rest() {
    use crate::sidebar::SidebarRow;
    let n = "agent-rest";
    for &(slug, theme_name) in shot_themes() {
        let theme = shot_theme(theme_name);
        let slot: Rc<RefCell<Option<Entity<Workspace>>>> = Rc::default();
        let build = agent_workspace(theme, slot.clone(), |ws, window, cx| {
            ws.open_shot_session("web", Path::new(WEB), super::SHELL_TEXT, None, window, cx);
            for title in ["fix the login", "chart colours", "release notes"] {
                let end = ws.model.workspaces().len();
                let opened = ws.model.new_workspace(end, saved(title).boxed());
                opened.expect("a workspace");
            }
            ws.agents.rest(resting(&ws.model));
            ws.sync();
        });
        let dims = size(px(960.0), px(600.0));
        let path = shoot_with(n, slug, &theme, dims, build, |cx, window| {
            let ws = slot.borrow_mut().take().expect("the workspace");
            settle_frames(cx, window);
            cx.advance_clock(STAYED);
            settle_frames(cx, window);
            cx.read(|cx| {
                let ws = ws.read(cx);
                let resting = (ws.agents.slots())
                    .filter(|(_, slot)| slot.view.read(cx).rests_unopened())
                    .count();
                assert_eq!(resting, 2, "{n}: all but the shown one");
                for row in ws.rows(Instant::now()).iter() {
                    if let SidebarRow::Workspace(row) = row {
                        assert_eq!(
                            (row.status, row.age.as_deref()),
                            (Status::Idle, None),
                            "{n}"
                        );
                    }
                }
            });
        });
        println!("ui-shots: {n}: {}", path.display());
    }
}
