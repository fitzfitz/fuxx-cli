//! M11ba's scenes (note 100): a Claude tab asleep after 10 quiet minutes — its pill and its sidebar row read Idle, the
//! box shows the model and effort held for your next message — and (State) agy with a model picked and a message
//! typed mid-turn: at the turn's end the change goes first (a restart on the same conversation), then the message.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use gpui::{Entity, px, size};

use super::agent::agent_workspace;
use super::agent_box::{
    agy_conversation, agy_text, argv, feed, flag, model_catalog, notices, run_scene, said, start,
    turn_done, written,
};
use super::chrome::settle_frames;
use super::{Kind, Scene, Themes, shoot_with, shot_theme, shot_themes};
use crate::agent_box::Change;
use fuxx_agent::providers::Event;
use fuxx_agent::providers::agy::AGY;
use fuxx_term::status::Status;

pub(super) const FILE: &str = file!();

pub(super) const SOURCES: &[&str] = &[
    "crates/fuxx/src/agent_tab/idle/mod.rs",
    "crates/fuxx/src/agent_box/mod.rs",
    "crates/fuxx/src/agent_tab/mod.rs",
    "crates/fuxx/src/sidebar.rs",
];

pub(super) const SCENES: &[Scene] = &[
    Scene {
        name: "agent-idle",
        run: agent_idle,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: SOURCES,
    },
    Scene {
        name: "agent-idle-held",
        run: agent_idle_held,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: SOURCES,
    },
];

/// A Claude tab beside web's shell: a turn done, then Example 4 · Low picked (held: nothing sent), then asleep. Its pill
/// and web's sidebar row read Idle; the status underneath stays Done.
fn agent_idle() {
    use crate::sidebar::SidebarRow;
    let n = "agent-idle";
    for &(slug, theme_name) in shot_themes() {
        let theme = shot_theme(theme_name);
        let slot: Rc<RefCell<Option<Entity<crate::workspace::Workspace>>>> = Rc::default();
        let build = agent_workspace(theme, slot.clone(), |ws, window, cx| {
            let web = std::path::Path::new("/Users/me/code/web");
            ws.open_shot_session("web", web, super::SHELL_TEXT, None, window, cx);
            let web = ws.sessions.position(|s| s.label() == "web").expect("web");
            let id = ws.sessions.items()[web].id;
            ws.agent_beside(id, "claude", window, cx);
        });
        let path = shoot_with(
            n,
            slug,
            &theme,
            size(px(960.0), px(600.0)),
            build,
            |cx, window| {
                let ws = slot.borrow_mut().take().expect("the workspace");
                settle_frames(cx, window);
                let (tab, view) = cx.read(|cx| {
                    let ws = ws.read(cx);
                    let (tab, slot) = ws.agents.slots().next().expect("web's Claude tab");
                    (tab, slot.view.clone())
                });
                cx.update(|cx| {
                    view.update(cx, |t, cx| {
                        t.send("Fix the failing test in auth.rs".into(), cx);
                        t.shot_feed(
                            vec![
                                Event::MessageDone {
                                    message: "m-1".into(),
                                    text: "Fixed: the token check compared seconds with \
                                           milliseconds. The tests pass."
                                        .into(),
                                    parent: None,
                                },
                                turn_done(),
                            ],
                            cx,
                        );
                    })
                });
                let sent = cx.read(|cx| view.read(cx).shot_written().len());
                let list = crate::agent_catalog::Lookup::Ready(model_catalog());
                cx.update(|cx| view.update(cx, |t, cx| t.shot_catalog(list, cx)));
                let pick = Change::Model {
                    id: "example-4".into(),
                    effort: Some("low".into()),
                };
                let chosen = pick.clone();
                cx.update(|cx| view.update(cx, |t, cx| t.choose(chosen, cx)));
                cx.update(|cx| view.update(cx, |t, cx| t.shot_sleep(cx)));
                settle_frames(cx, window);
                cx.read(|cx| {
                    let t = view.read(cx);
                    assert_eq!(
                        t.shot_written().len(),
                        sent,
                        "{n}: nothing sent for the pick"
                    );
                    assert_eq!(
                        t.waiting_change(),
                        Some(&pick),
                        "{n}: held for your message"
                    );
                    assert_eq!(
                        t.shot_box(cx).model,
                        "Claude Example 4  Low",
                        "{n}: the chip"
                    );
                    assert!(t.asleep(), "{n}");
                    assert_eq!(t.worded_status(), Status::Idle, "{n}: the pill");
                    assert_eq!(t.status(), Status::Done, "{n}: underneath");
                });
                let row = cx.read(|cx| {
                    let ws = ws.read(cx);
                    let (w, _) = ws.model.locate(tab).expect("placed");
                    ws.rows(Instant::now())
                        .iter()
                        .find_map(|r| match r {
                            SidebarRow::Workspace(r) if r.workspace == w => Some(r.clone()),
                            _ => None,
                        })
                        .expect("web's row")
                });
                assert_eq!((row.agent, row.status), (Some(tab), Status::Idle), "{n}");
                assert_eq!(row.age, None, "{n}: no age while Idle");
            },
        );
        println!("ui-shots: {n}: {}", path.display());
    }
}

/// Review focus 3: agy (its changes restart it) mid-turn — a model picked, then a message typed: the message waits.
/// At the turn's end the change goes first (a restart on the same conversation, "Switched to …"), then the message
/// to the agent as it now is. A pick after that turn is held: nothing restarts until the next message.
fn agent_idle_held() {
    run_scene(
        "agent-idle-held",
        &AGY,
        start(Some("accept-edits"), None),
        |n, cx, tab, _| {
            let id = agy_conversation();
            feed(cx, tab, |t, cx| t.send("Say hello in one word".into(), cx));
            let mut events = agy_text();
            let done = (events.iter())
                .position(|e| matches!(e, Event::TurnDone { .. }))
                .expect("a turn end");
            let rest = events.split_off(done);
            feed(cx, tab, |t, cx| t.shot_feed(events, cx));
            assert_eq!(cx.read(|cx| tab.read(cx).status()), Status::Working, "{n}");
            let flash = Change::Model {
                id: "gemini-3.8-flash-low".into(),
                effort: None,
            };
            let a = argv(cx, tab);
            feed(cx, tab, |t, cx| t.choose(flash, cx));
            feed(cx, tab, |t, cx| t.send("Now fix notes.txt".into(), cx));
            assert_eq!(argv(cx, tab), a, "{n}: no restart mid-turn");
            assert_eq!(cx.read(|cx| tab.read(cx).shot_pending()), 1, "{n}: held");
            feed(cx, tab, |t, cx| t.shot_feed(rest, cx));
            let a = argv(cx, tab);
            assert_eq!(flag(&a, "--conversation"), Some(id.clone()), "{n}: {a:?}");
            assert_eq!(
                flag(&a, "--model").as_deref(),
                Some("gemini-3.8-flash-low"),
                "{n}: {a:?}"
            );
            assert_eq!(
                notices(cx, tab).last().map(String::as_str),
                Some("Switched to gemini-3.8-flash-low"),
                "{n}"
            );
            assert_eq!(cx.read(|cx| tab.read(cx).shot_pending()), 0, "{n}");
            let lines = written(cx, tab);
            let last = lines.last().expect("a line");
            assert_eq!(
                last["message"]["content"], "Now fix notes.txt",
                "{n}: {last}"
            );
            assert_eq!(
                said(cx, tab),
                ["Say hello in one word", "Now fix notes.txt"]
            );

            // That turn ends; a mode picked now is held: no restart until the next message.
            feed(cx, tab, |t, cx| t.shot_feed(vec![turn_done()], cx));
            let a = argv(cx, tab);
            feed(cx, tab, |t, cx| t.choose(Change::Mode("plan".into()), cx));
            assert_eq!(argv(cx, tab), a, "{n}: held, no restart");
            feed(cx, tab, |t, cx| t.send("Then plan the rest".into(), cx));
            let a = argv(cx, tab);
            assert_eq!(flag(&a, "--mode").as_deref(), Some("plan"), "{n}: {a:?}");
            assert_eq!(flag(&a, "--conversation"), Some(id), "{n}: {a:?}");
            let lines = written(cx, tab);
            let last = lines.last().expect("a line");
            assert_eq!(
                last["message"]["content"], "Then plan the rest",
                "{n}: {last}"
            );
            println!("ui-shots: {n}: change first, then the message; a pick after waits");
        },
    );
}
