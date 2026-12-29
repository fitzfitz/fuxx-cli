//! M11bf's scenes: agent tabs calling each other, over a real socket, as each tab's own tools would ask.

use std::cell::RefCell;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use gpui::{AnyWindowHandle, Context, Entity, VisualTestAppContext, Window, px, size};
use serde_json::{Value, json};

use super::agent::agent_workspace;
use super::agent_box::{feed, said, turn_done};
use super::chrome::settle_frames;
use super::{Kind, Scene, Themes, shoot_with, shot_theme};
use crate::agent_tab::tab_item::AgentData;
use crate::agent_tab::{AgentTab, AgentTabEvent};
use crate::shared_commands::Shared;
use crate::workspace::Workspace;
use fuxx_agent::agent_conversation::Item;
use fuxx_agent::agent_process::ProcessEvent;
use fuxx_agent::providers::Event;
use fuxx_term::status::Status;
use fuxx_workspace::model::TabId;

pub(super) const FILE: &str = file!();

const SOURCES: &[&str] = &[
    "crates/fuxx/src/tab_calls/",
    "crates/fuxx/src/agent_tab/called.rs",
    "crates/fuxx/src/agent_tab/pending.rs",
    "crates/fuxx/src/agent_tab/mod.rs",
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

pub(super) const SCENES: &[Scene] = &[
    scene("tab-calls-answer", tab_calls_answer),
    scene("tab-calls-queue", tab_calls_queue),
    scene("tab-calls-ends", tab_calls_ends),
    scene("tab-calls-limits", tab_calls_limits),
    scene("tab-calls-fresh", tab_calls_fresh),
    scene("tab-calls-take-back", tab_calls_take_back),
    scene("tab-calls-scripting-off", tab_calls_scripting_off),
];

/// A request sent as a tab's tools would, its reply still to come.
pub(super) struct Asked {
    pub(super) replies: Receiver<Value>,
    _conn: UnixStream,
}

/// A window with agent tabs of these agents side by side, served over a socket of its own.
pub(super) struct Stage<'a> {
    pub(super) cx: &'a mut VisualTestAppContext,
    pub(super) window: AnyWindowHandle,
    pub(super) ws: Entity<Workspace>,
    pub(super) tabs: Vec<(TabId, Entity<AgentTab>)>,
    socket: std::path::PathBuf,
}

impl Stage<'_> {
    pub(super) fn view(&self, i: usize) -> Entity<AgentTab> {
        self.tabs[i].1.clone()
    }

    pub(super) fn handle(&self, i: usize) -> String {
        let tab = self.tabs[i].0;
        self.cx
            .read(|cx| {
                self.ws
                    .read(cx)
                    .calls
                    .shot_names()
                    .of(tab)
                    .map(str::to_string)
            })
            .expect("a handle")
    }

    fn status(&self, i: usize) -> Status {
        self.cx.read(|cx| self.tabs[i].1.read(cx).status())
    }

    pub(super) fn waiting(&self, i: usize) -> Vec<String> {
        self.cx.read(|cx| {
            let calls = self.tabs[i].1.read(cx).waiting_calls();
            calls.iter().map(|c| c.message.clone()).collect()
        })
    }

    pub(super) fn events(&mut self, i: usize, events: Vec<Event>) {
        let view = self.view(i);
        feed(self.cx, &view, |t, cx| t.shot_feed(events, cx));
    }

    /// Tab `i` answers and its turn ends.
    pub(super) fn answers(&mut self, i: usize, text: &str) {
        self.events(i, vec![words(text), turn_done()]);
    }

    /// Runs what is due until `done` (5 s at most): the socket's threads are real ones.
    pub(super) fn until(&mut self, what: &str, mut done: impl FnMut(&mut Self) -> bool) {
        let end = Instant::now() + Duration::from_secs(5);
        loop {
            self.cx.run_until_parked();
            if done(self) {
                return;
            }
            assert!(Instant::now() < end, "never: {what}");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn send(&mut self, method: &str, params: Value) -> Asked {
        let mut conn = UnixStream::connect(&self.socket).expect("the socket");
        let line = json!({ "id": 7, "method": method, "params": params });
        writeln!(conn, "{line}").expect("sent");
        let (tell, replies) = channel();
        let read = conn.try_clone().expect("its other end");
        std::thread::spawn(move || {
            for line in BufReader::new(read).lines().map_while(Result::ok) {
                let _ = tell.send(serde_json::from_str(&line).expect("a JSON line"));
            }
        });
        Asked {
            replies,
            _conn: conn,
        }
    }

    /// Tab `i`'s tools send `method`.
    pub(super) fn tool(&mut self, i: usize, method: &str, mut params: Value) -> Asked {
        let tab = self.tabs[i].0;
        let secret = self.cx.read(|cx| self.ws.read(cx).calls.shot_secret(tab));
        params["secret"] = json!(secret.expect("its secret"));
        self.send(method, params)
    }

    /// Tab `i` calls the tab `name`, whose chat or waiting list then has `message`.
    pub(super) fn ask(&mut self, i: usize, name: &str, message: &str) -> Asked {
        self.ask_for(i, name, message, 600)
    }

    /// `ask`, for at most `wait` seconds.
    fn ask_for(&mut self, i: usize, name: &str, message: &str, wait: u64) -> Asked {
        let params = json!({ "tab": name, "message": message, "wait": wait });
        let asked = self.tool(i, "tab.ask", params);
        self.until(message, |s| {
            (0..s.tabs.len()).any(|t| {
                let said = said(s.cx, &s.tabs[t].1);
                s.waiting(t).iter().any(|m| m == message)
                    || said.iter().any(|m| m.ends_with(message))
            })
        });
        asked
    }

    pub(super) fn reply(&mut self, asked: &Asked) -> Value {
        let mut got = None;
        self.until("a reply", |_| {
            got = asked.replies.try_recv().ok();
            got.is_some()
        });
        got.expect("a reply")
    }

    /// The words tab `i`'s agent reads: the text, or the error's message.
    pub(super) fn hears(&mut self, asked: &Asked) -> String {
        let reply = self.reply(asked);
        let text = reply["result"]["text"].as_str();
        (text.or(reply["error"]["message"].as_str()))
            .unwrap_or_else(|| panic!("{reply}"))
            .to_string()
    }
}

fn words(text: &str) -> Event {
    Event::MessageDone {
        message: text.into(),
        text: text.into(),
        parent: None,
    }
}

pub(super) fn stage(
    name: &str,
    agents: &'static [&'static str],
    on: bool,
    act: impl Fn(&mut Stage) + 'static,
) {
    let fill = move |ws: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>| {
        let pane = ws.model.focused_pane().expect("a pane");
        for agent in agents {
            ws.new_agent_tab(pane, agent, window, cx);
        }
    };
    stage_with(name, fill, on, act);
}

/// The same with the tabs `fill` adds beside a shell.
pub(super) fn stage_with(
    name: &str,
    fill: impl Fn(&mut Workspace, &mut Window, &mut Context<Workspace>) + 'static,
    on: bool,
    act: impl Fn(&mut Stage) + 'static,
) {
    let theme = shot_theme("Catppuccin Mocha");
    let slot: Rc<RefCell<Option<Entity<Workspace>>>> = Rc::default();
    let dir = fuxx_base::test_temp::dir(name);
    std::fs::create_dir_all(&dir).expect("a folder");
    let socket = dir.join("s.sock");
    let (_guard, requests) = crate::api_server::start(&socket).expect("a socket");
    let path = socket.clone();
    let build = agent_workspace(theme, slot.clone(), move |ws, window, cx| {
        ws.serve_shots((path, requests), on, window, cx);
        let web = std::path::Path::new("/Users/me/code/web");
        ws.open_shot_session("web", web, super::SHELL_TEXT, None, window, cx);
        fill(ws, window, cx);
    });
    let dims = size(px(900.0), px(640.0));
    shoot_with(name, "mocha", &theme, dims, build, |cx, window| {
        let ws = slot.borrow_mut().take().expect("the workspace");
        settle_frames(cx, window);
        let tabs = cx.read(|cx| {
            let ws = ws.read(cx);
            let mut tabs: Vec<_> = (ws.agents.slots())
                .map(|(tab, slot)| (slot.id, tab, slot.view.clone()))
                .collect();
            tabs.sort_by_key(|(id, ..)| *id);
            tabs.into_iter().map(|(_, tab, view)| (tab, view)).collect()
        });
        act(&mut Stage {
            cx,
            window,
            ws,
            tabs,
            socket,
        });
    });
    let _ = std::fs::remove_dir_all(&dir);
}

/// Three tabs. The first calls the second: its message shows there with the caller's name, the reply is the called
/// tab's last words; the list and the chat read as they stand; a stranger is told nothing.
fn tab_calls_answer() {
    stage(
        "tab-calls-answer",
        &["claude", "codex", "claude"],
        true,
        |s| {
            let handles: Vec<_> = (0..3).map(|i| s.handle(i)).collect();
            assert_eq!(handles, ["claude-1", "codex-1", "claude-2"]);
            let caller = s.view(0);
            feed(s.cx, &caller, |t, cx| {
                t.send("fix the retry logic".into(), cx)
            });
            assert_eq!(s.handle(0), "fix-retry-logic");

            let list = s.tool(0, "tab.list", json!({}));
            let tabs = s.reply(&list)["result"]["tabs"].clone();
            assert_eq!(tabs[0]["handle"], "codex-1");
            assert_eq!(
                (&tabs[0]["agent"], &tabs[0]["status"]),
                (&json!("Codex"), &json!("idle"))
            );
            assert_eq!(tabs[0]["folder"], "~/code/web");
            assert_eq!(
                (&tabs[1]["handle"], &tabs[2]),
                (&json!("claude-2"), &Value::Null)
            );

            let asked = s.ask(0, "codex-1", "where is the parser?");
            assert_eq!(
                said(s.cx, &s.view(1)),
                [
                    "From the fuxx tab fix-retry-logic (Claude). Your final message is sent back to it as the answer; don't call its tab:\n\nwhere is the parser?"
                ]
            );
            assert_eq!(s.status(1), Status::Working);
            // Called, it can't call on; it may still read.
            let chain = s.tool(
                1,
                "tab.ask",
                json!({ "tab": "claude-2", "message": "hm", "wait": 600 }),
            );
            assert!(
                s.hears(&chain)
                    .contains("is answering a call from `fix-retry-logic`")
            );
            s.events(1, vec![words("Looking.")]);
            s.answers(1, "In parser.rs.");
            assert_eq!(s.hears(&asked), "In parser.rs.");
            // The call named the tab: by its message, not by its first line.
            assert_eq!(s.handle(1), "where-parser");
            let saved = s.cx.read(|cx| {
                let ws = s.ws.read(cx);
                let data = ws.model.data_of::<AgentData>(s.tabs[1].0);
                data.expect("its data").handle.clone()
            });
            assert_eq!(saved.as_deref(), Some("where-parser"));
            let title = |s: &Stage| {
                s.cx.read(|cx| s.ws.read(cx).agent_title(s.tabs[1].0).to_string())
            };
            assert_eq!(title(s), "where is the parser?");

            let old = s.tool(0, "tab.read", json!({ "tab": "codex-1" }));
            assert!(s.hears(&old).contains("renamed to `where-parser`"));
            let read = s.tool(2, "tab.read", json!({ "tab": "where-parser", "all": true }));
            let chat = s.hears(&read);
            assert!(
                chat.contains("where is the parser?") && chat.ends_with("Agent: In parser.rs."),
                "{chat}"
            );
            let nobody = s.tool(0, "tab.read", json!({ "tab": "nope" }));
            assert!(
                s.hears(&nobody)
                    .contains("open now: where-parser, claude-2")
            );

            for secret in [
                json!({}),
                json!({ "secret": "0123456789abcdef0123456789abcdef" }),
            ] {
                let stranger = s.send("tab.list", secret);
                let reply = s.reply(&stranger);
                assert_eq!(reply["error"]["code"], "refused");
                assert!(!reply.to_string().contains("parser"), "{reply}");
            }
        },
    );
}

/// A busy tab: two calls wait in line under its chat; × turns one down; the next goes when the turn ends; a note of
/// yours in the middle keeps the answer.
fn tab_calls_queue() {
    stage(
        "tab-calls-queue",
        &["claude", "codex", "claude"],
        true,
        |s| {
            let busy = s.view(1);
            feed(s.cx, &busy, |t, cx| t.send("write the docs".into(), cx));
            let first = s.ask(0, "write-docs", "first question");
            let second = s.ask(2, "write-docs", "second question");
            let third = s.ask(2, "write-docs", "third question");
            assert_eq!(
                s.waiting(1),
                ["first question", "second question", "third question"]
            );
            assert_eq!(said(s.cx, &busy).len(), 1, "nothing goes mid-turn");

            let id = s.cx.read(|cx| busy.read(cx).waiting_calls()[1].id);
            feed(s.cx, &busy, |_, cx| {
                cx.emit(AgentTabEvent::CallDismissed(id))
            });
            assert!(s.hears(&second).contains("turned the message down"));

            s.answers(1, "Docs written.");
            assert_eq!(s.waiting(1), ["third question"]);
            assert!(said(s.cx, &busy)[1].ends_with("first question"));
            s.events(1, vec![words("Hm.")]);
            feed(s.cx, &busy, |t, cx| t.send("look in src too".into(), cx));
            s.answers(1, "The first answer.");
            assert_eq!(s.hears(&first), "The first answer.");
            // Your note may still run a turn of its own: the last call waits for that.
            while s.status(1) == Status::Working
                && !said(s.cx, &busy)
                    .last()
                    .unwrap()
                    .ends_with("third question")
            {
                s.events(1, vec![turn_done()]);
            }
            s.answers(1, "The third answer.");
            assert_eq!(s.hears(&third), "The third answer.");
            assert!(s.waiting(1).is_empty());
        },
    );
}

/// Every way a call ends without an answer: its caller always hears it, and nothing of it is left behind.
fn tab_calls_ends() {
    stage(
        "tab-calls-ends",
        &["claude", "claude", "claude", "claude"],
        true,
        |s| {
            let (caller, called) = (s.view(0), s.view(1));
            feed(s.cx, &caller, |t, cx| t.send("ship it".into(), cx));
            // Its agent fails.
            let asked = s.ask(0, "claude-2", "one");
            let crash = ProcessEvent::SpawnFailed("no such file".into());
            feed(s.cx, &called, |t, cx| t.shot_process(crash, cx));
            let heard = s.hears(&asked);
            assert!(
                heard.contains("couldn't answer") && heard.contains("no such file"),
                "{heard}"
            );

            // You stop it there.
            let name = s.handle(2);
            let asked = s.ask(0, &name, "two");
            s.events(2, vec![words("So far.")]);
            let there = s.view(2);
            feed(s.cx, &there, |t, cx| t.stop(cx));
            s.events(
                2,
                vec![Event::TurnDone {
                    ok: false,
                    message: None,
                }],
            );
            assert!(s.hears(&asked).ends_with("So far."));

            // You stop the caller: what runs is stopped, what waits goes.
            let name = s.handle(2);
            let running = s.ask(0, &name, "three");
            feed(s.cx, &s.view(3), |t, cx| t.send("a long job".into(), cx));
            let waits = s.ask(0, "long-job", "four");
            feed(s.cx, &caller, |t, cx| t.stop(cx));
            assert!(s.waiting(3).is_empty());
            let stopping = s.cx.read(|cx| there.read(cx).shot_stop_label());
            assert_eq!(stopping, Some("Stopping\u{2026}"));
            assert!(s.hears(&running).contains("stopped") && s.hears(&waits).contains("stopped"));
            s.events(2, vec![turn_done()]);

            // The called tab closes; then the caller does.
            s.events(0, vec![turn_done()]);
            feed(s.cx, &caller, |t, cx| t.send("go on".into(), cx));
            let asked = s.ask(0, "long-job", "five");
            close(s, 3);
            assert!(s.hears(&asked).contains("was closed before it answered"));
            let name = s.handle(2);
            feed(s.cx, &there, |t, cx| t.send("busy again".into(), cx));
            let _asked = s.ask(0, &name, "six");
            drop((caller, called));
            close(s, 0);
            assert!(s.waiting(1).is_empty(), "nothing left in its line");
            assert_eq!(said(s.cx, &there).last().unwrap(), "busy again");
        },
    );
}

/// Closes tab `i` and forgets it (its view goes with the window's last hold on it).
pub(super) fn close(s: &mut Stage, i: usize) {
    let (tab, view) = s.tabs.remove(i);
    drop(view);
    let ws = s.ws.clone();
    s.cx.update_window(s.window, |_, window, cx| {
        ws.update(cx, |ws, cx| ws.close_agent_tab(tab, false, window, cx))
    })
    .expect("the window");
    settle_frames(s.cx, s.window);
}

/// A call past its wait is told to look later and goes on; a sleeping tab wakes for one; one open in its classic view
/// refuses, saying so.
fn tab_calls_limits() {
    stage(
        "tab-calls-limits",
        &["claude", "claude", "claude"],
        true,
        |s| {
            let asked = s.ask_for(0, "claude-2", "slow one", 3);
            s.cx.advance_clock(Duration::from_secs(4));
            assert!(s.hears(&asked).contains("still working on it"));
            let chain = s.tool(
                1,
                "tab.ask",
                json!({ "tab": "claude-3", "message": "hm", "wait": 600 }),
            );
            assert!(
                s.hears(&chain).contains("answering a call"),
                "it is a call still"
            );
            s.answers(1, "Late.");

            let sleeper = s.view(1);
            feed(s.cx, &sleeper, |t, cx| t.shot_sleep(cx));
            let name = s.handle(1);
            let asked = s.ask(0, &name, "wake up");
            s.until("it woke", |s| s.cx.read(|cx| !sleeper.read(cx).asleep()));
            s.answers(1, "Awake.");
            assert_eq!(s.hears(&asked), "Awake.");

            // Paused for its classic view, whose terminal holds the conversation.
            let paused = s.view(2);
            feed(s.cx, &paused, |t, cx| t.send("hello there".into(), cx));
            s.answers(2, "Hi.");
            feed(s.cx, &paused, |t, cx| t.pause_for_classic(cx));
            let tab = s.tabs[2].0;
            s.cx.update(|cx| s.ws.update(cx, |ws, _| ws.agents.start_classic(tab)));
            let name = s.handle(2);
            let params = json!({ "tab": name, "message": "anyone?", "wait": 600 });
            let asked = s.tool(0, "tab.ask", params);
            let heard = s.hears(&asked);
            assert!(heard.contains("open in classic view"), "{heard}");
            assert!(!said(s.cx, &paused).iter().any(|m| m.contains("anyone?")));
        },
    );
}

/// `/clear` in a busy tab with a call in line: the call waits for the fresh session and is answered by its own turn.
fn tab_calls_fresh() {
    stage("tab-calls-fresh", &["claude", "claude"], true, |s| {
        let busy = s.view(1);
        feed(s.cx, &busy, |t, cx| t.send("write the docs".into(), cx));
        let asked = s.ask(0, "write-docs", "where is it?");
        feed(s.cx, &busy, |t, cx| t.run_shared(Shared::Clear, cx));
        s.answers(1, "Docs written.");
        assert_eq!(s.waiting(1), ["where is it?"], "the session isn't here yet");
        s.events(1, vec![Event::Cleared]);
        assert!(s.waiting(1).is_empty(), "it goes to the fresh session");
        assert!(asked.replies.try_recv().is_err(), "nothing answered it yet");
        s.answers(1, "In src.");
        assert_eq!(s.hears(&asked), "In src.");
    });
}

/// What you take back and what ends quietly: your held message leaves the tab free for the call in line, an agent that
/// exits mid-call is told as a failure, an oversized call is refused, and a call copied or edited is its message alone.
fn tab_calls_take_back() {
    stage("tab-calls-take-back", &["claude", "claude"], true, |s| {
        let called = s.view(1);
        // Held as while its process starts.
        feed(s.cx, &called, |t, cx| {
            t.shot_boot();
            t.send("not yet".into(), cx);
        });
        let asked = s.ask(0, "claude-2", "where is it?");
        assert_eq!(s.waiting(1), ["where is it?"], "yours goes first");
        feed(s.cx, &called, |t, cx| t.cancel_held(0, cx));
        assert!(s.waiting(1).is_empty(), "yours is gone: the call goes");
        feed(s.cx, &called, |t, cx| t.shot_history(Vec::new(), cx));

        let ix = s.cx.read(|cx| {
            let items = called.read(cx).shot_items();
            (items.iter()).position(|i| matches!(i, Item::You { .. }))
        });
        let ix = ix.expect("the call");
        feed(s.cx, &called, |t, cx| t.copy_message(ix, cx));
        let copied = s.cx.read(|cx| cx.read_from_clipboard()?.text());
        assert_eq!(copied.as_deref(), Some("where is it?"));
        feed(s.cx, &called, |t, cx| t.edit_message(ix, cx));
        let edited = s.cx.read(|cx| {
            let composer = called.read(cx).shot_composer();
            composer.read(cx).text().to_string()
        });
        assert_eq!(edited, "where is it?");

        s.events(1, vec![words("Looking.")]);
        let exited = ProcessEvent::Ended { code: Some(0) };
        feed(s.cx, &called, |t, cx| t.shot_process(exited, cx));
        s.cx.advance_clock(Duration::from_secs(2));
        let heard = s.hears(&asked);
        assert!(
            heard.contains("couldn't answer: the agent exited"),
            "{heard}"
        );

        let long = "x".repeat(fuxx_calls::words::MAX_CHARS + 1);
        let params = json!({ "tab": s.handle(1), "message": long, "wait": 600 });
        let asked = s.tool(0, "tab.ask", params);
        let heard = s.hears(&asked);
        assert!(heard.contains("40000 characters"), "{heard}");
    });
}

/// With scripting off the tabs' tools still work, and nothing else does.
fn tab_calls_scripting_off() {
    stage(
        "tab-calls-scripting-off",
        &["claude", "codex"],
        false,
        |s| {
            let list = s.tool(0, "tab.list", json!({}));
            assert_eq!(s.reply(&list)["result"]["tabs"][0]["handle"], "codex-1");
            for method in ["session.list", "system.ping", "events.subscribe"] {
                let asked = s.send(method, json!({}));
                let reply = s.reply(&asked);
                assert_eq!(reply["error"]["code"], "refused", "{method}");
            }
            s.cx.read(|cx| {
                let ws = s.ws.read(cx);
                assert_eq!(
                    ws.scripting.socket(),
                    None,
                    "no FUXX_SOCKET for shells and agents"
                );
                assert!(ws.scripting.tab_socket().is_some());
            });
        },
    );
}
