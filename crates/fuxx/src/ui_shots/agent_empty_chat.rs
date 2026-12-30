//! A chat with nothing said in it is never gone back to: Claude keeps none, so going on with it could only say
//! "Couldn't resume that conversation". What the Workspace saves with the tab, and what its next start asks for. No
//! agent runs: the tab is fed events.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{Entity, VisualTestAppContext, px, size};

use super::agent::{agent_workspace, feed};
use super::agent_rewind::notices;
use super::chrome::settle_frames;
use super::{Kind, Scene, Themes, shoot_with, shot_theme};
use crate::agent_tab::tab_item::AgentData;
use crate::agent_tab::{AgentTab, BAD_RESUME_NOTICE};
use crate::workspace::Workspace;
use fuxx_agent::providers::Event;
use fuxx_workspace::model::TabId;

pub(super) const FILE: &str = file!();

const NAME: &str = "agent-empty-chat";

pub(super) const SCENES: &[Scene] = &[Scene {
    name: "agent-empty-chat",
    run: agent_empty_chat,
    themes: Themes::One,
    serial: false,
    kind: Kind::State,
    sources: &[
        "crates/fuxx/src/agent_tab/mod.rs",
        "crates/fuxx/src/agent_tab/resume.rs",
        "crates/fuxx/src/agent_tab/tab_item.rs",
        "crates/fuxx/src/agent_tab/idle/",
        "crates/fuxx/src/workspace_agent.rs",
    ],
}];

type Act = fn(&mut VisualTestAppContext, &Entity<Workspace>, TabId, &Entity<AgentTab>);

pub(super) fn agent_empty_chat() {
    shoot(None, nothing_said);
    shoot(Some("gone"), gone);
}

/// `act` on a Native Claude tab: a new one, or one restored on conversation `saved`.
fn shoot(saved: Option<&'static str>, act: Act) {
    let theme = shot_theme("Catppuccin Mocha");
    let slot: Rc<RefCell<Option<Entity<Workspace>>>> = Rc::default();
    let build = agent_workspace(theme, slot.clone(), move |ws, window, cx| {
        let my_app = std::path::Path::new("/Users/me/code/my-app");
        let id = ws.open_unnamed_shot_session(Some(my_app), super::SHELL_TEXT, window, cx);
        ws.agent_beside(id, "claude+native", window, cx);
        let tab = ws.model.focused_tab().expect("the agent tab");
        let data = ws.model.data_of_mut::<AgentData>(tab);
        data.expect("an agent tab").conversation = saved.map(String::from);
    });
    let path = shoot_with(
        NAME,
        "mocha",
        &theme,
        size(px(1100.0), px(640.0)),
        build,
        move |cx, window| {
            let ws = slot.borrow_mut().take().expect("the workspace");
            settle_frames(cx, window);
            let (tab, view) = cx
                .read(|cx| ws.read(cx).focused_agent_tab())
                .expect("the agent tab");
            act(cx, &ws, tab, &view);
        },
    );
    println!("ui-shots: {NAME}: {}", path.display());
}

fn begin(cx: &mut VisualTestAppContext, view: &Entity<AgentTab>, session: &str) {
    let started = Event::Started {
        conversation: session.into(),
        model: None,
    };
    feed(cx, view, |t, cx| t.shot_feed(vec![started], cx));
}

/// The conversation saved with the tab.
fn saved(cx: &VisualTestAppContext, ws: &Entity<Workspace>, tab: TabId) -> Option<String> {
    cx.read(|cx| {
        let data = ws.read(cx).model.data_of::<AgentData>(tab);
        data.expect("an agent tab").conversation.clone()
    })
}

/// The conversation its agent resumes when it starts again.
fn resumes(cx: &mut VisualTestAppContext, view: &Entity<AgentTab>) -> Option<String> {
    feed(cx, view, |t, cx| t.shot_respawn(cx));
    cx.read(|cx| view.read(cx).shot_opened().0)
}

/// A conversation the agent doesn't have any more: said once, then forgotten.
fn gone(
    cx: &mut VisualTestAppContext,
    ws: &Entity<Workspace>,
    tab: TabId,
    view: &Entity<AgentTab>,
) {
    feed(cx, view, |t, cx| t.shot_history(Vec::new(), cx));
    assert_eq!(saved(cx, ws, tab).as_deref(), Some("gone"));
    assert_eq!(resumes(cx, view).as_deref(), Some("gone"));
    begin(cx, view, "s-1");
    assert_eq!(notices(cx, view), [BAD_RESUME_NOTICE]);
    assert_eq!(saved(cx, ws, tab), None, "or it would say so at each start");
    assert_eq!(resumes(cx, view), None);
}

/// A chat is worth going back to from its first message on, and again none after `/new`.
fn nothing_said(
    cx: &mut VisualTestAppContext,
    ws: &Entity<Workspace>,
    tab: TabId,
    view: &Entity<AgentTab>,
) {
    let is = |id: &str| Some(id.to_string());
    feed(cx, view, |t, cx| t.shot_history(Vec::new(), cx));
    begin(cx, view, "s-1");
    assert_eq!(saved(cx, ws, tab), None, "nothing said yet");
    assert_eq!(resumes(cx, view), None, "its agent ended: a new chat");
    begin(cx, view, "s-2");
    feed(cx, view, |t, cx| t.send("Hello".into(), cx));
    assert_eq!(saved(cx, ws, tab), is("s-2"), "from the first message on");
    assert_eq!(resumes(cx, view), is("s-2"));
    begin(cx, view, "s-2");
    // `/new`: the old chat is over, the new one has nothing in it.
    feed(cx, view, |t, cx| t.shot_feed(vec![Event::Cleared], cx));
    begin(cx, view, "s-3");
    assert_eq!(
        saved(cx, ws, tab),
        None,
        "after /new, neither the old nor the empty"
    );
    assert_eq!(resumes(cx, view), None);
    begin(cx, view, "s-4");
    feed(cx, view, |t, cx| t.send("Again".into(), cx));
    assert_eq!(saved(cx, ws, tab), is("s-4"));
}
