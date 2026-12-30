//! Rewind and Fork in a Native Claude tab: the agent names your messages (`Event::MessageNamed`), no file is read or
//! undone, and a branch the agent refuses never becomes a new conversation. No agent runs: the tab is fed events.

use std::rc::Rc;

use gpui::{AnyWindowHandle, Entity, VisualTestAppContext, px, size};

use super::agent::{Slot, build_with, feed, start, tab_of};
use super::agent_rewind::{
    DIMS, box_text, click, ids, index_of, notices, reply, turn_done, type_in,
};
use super::chrome::settle_frames;
use super::{Kind, Scene, Themes, shoot_with, shot_theme};
use crate::agent_tab::AgentTab;
use crate::agent_tab::{ForkSeed, idle::quiet};
use crate::workspace_agent::Holder;
use fuxx_agent::agent_conversation::{Conversation, Item};
use fuxx_agent::agent_process::ProcessEvent;
use fuxx_agent::providers::{Branch, Event, by_name};

pub(super) const FILE: &str = file!();

pub(super) const SCENES: &[Scene] = &[Scene {
    name: "agent-rewind-native",
    run: agent_rewind_native,
    themes: Themes::One,
    serial: false,
    kind: Kind::State,
    sources: &[
        "crates/fuxx/src/agent_tab/rewind.rs",
        "crates/fuxx/src/agent_tab/rewind/",
        "crates/fuxx/src/agent_tab/mod.rs",
        "crates/fuxx/src/agent_tab/rows.rs",
        "crates/fuxx/src/ui_shots/agent_rewind.rs",
        "crates/fuxx-agent/src/agent_conversation/",
        "crates/fuxx-agent/src/providers/mod.rs",
        "crates/fuxx-agent/src/providers/event.rs",
        "crates/fuxx-agent/src/providers/acp/",
    ],
}];

const NAME: &str = "agent-rewind-native";
const ONE: &str = "Fix the failing parser test";
const TWO: &str = "Now refactor the parser into modules";
const THREE: &str = "Add a changelog entry";
const COMMAND: &str = "/context";

type Act = fn(&mut VisualTestAppContext, AnyWindowHandle, &Entity<AgentTab>);

pub(super) fn agent_rewind_native() {
    let acts: [Act; 8] = [
        rewinds,
        refused,
        refused_fork,
        first_then_sleep,
        stopped_before_it_started,
        never_spawned,
        rewound_twice,
        fresh_after_refused,
    ];
    for act in acts {
        shoot(act);
    }
}

fn shoot(act: Act) {
    let theme = shot_theme("Catppuccin Mocha");
    let slot: Slot = Rc::default();
    let keep = slot.clone();
    let claude = by_name("claude+native").expect("Claude's Native provider");
    let path = shoot_with(
        NAME,
        "mocha",
        &theme,
        size(px(DIMS.0), px(DIMS.1)),
        build_with(claude, theme, slot, start()),
        move |cx, window| {
            let tab = tab_of(&keep);
            // No home: a Native tab reads no transcript, but the flow asks for one.
            feed(cx, &tab, |t, _| t.rw.shot_home = Some("/nowhere".into()));
            act(cx, window, &tab);
            keep.borrow_mut().take();
        },
    );
    println!("ui-shots: {NAME}: {}", path.display());
}

fn begin(cx: &mut VisualTestAppContext, tab: &Entity<AgentTab>, session: &str) {
    let started = Event::Started {
        conversation: session.into(),
        model: None,
    };
    feed(cx, tab, |t, cx| t.shot_feed(vec![started], cx));
}

/// Say `text`, named `id` by the agent (none: a command), answered.
fn say(cx: &mut VisualTestAppContext, tab: &Entity<AgentTab>, text: &str, id: Option<&str>) {
    feed(cx, tab, |t, cx| t.send(text.into(), cx));
    let message = ids(cx, tab).last().cloned().expect("fuxx's own name");
    let mut events: Vec<Event> = id
        .map(|id| Event::MessageNamed {
            message,
            id: id.into(),
        })
        .into_iter()
        .collect();
    events.extend(reply(&format!("Done: {text}")));
    events.push(turn_done(true));
    feed(cx, tab, |t, cx| t.shot_feed(events, cx));
}

/// Three messages and a command, in conversation `s-1`.
fn talk(cx: &mut VisualTestAppContext, tab: &Entity<AgentTab>) {
    feed(cx, tab, |t, cx| t.shot_history(Vec::new(), cx));
    begin(cx, tab, "s-1");
    say(cx, tab, ONE, Some("s-1/"));
    say(cx, tab, TWO, Some("s-1/before:u2"));
    say(cx, tab, THREE, Some("s-1/before:u3"));
    say(cx, tab, COMMAND, None);
}

fn offered(cx: &VisualTestAppContext, tab: &Entity<AgentTab>, text: &str) -> Vec<String> {
    let end = format!(":{}", index_of(cx, tab, text));
    let mut names: Vec<String> = cx.read(|cx| {
        let laid = tab.read(cx).rw.shot_buttons.borrow();
        laid.keys()
            .filter_map(|k| k.strip_suffix(&end).map(String::from))
            .collect()
    });
    names.sort();
    names
}

fn branch(cx: &VisualTestAppContext, tab: &Entity<AgentTab>) -> Option<Branch> {
    cx.read(|cx| tab.read(cx).shot_opened().1)
}

fn of(from: &str, at: Option<&str>) -> Option<Branch> {
    Some(Branch {
        from: from.into(),
        at: at.map(String::from),
    })
}

fn conversation(cx: &VisualTestAppContext, tab: &Entity<AgentTab>) -> Option<String> {
    cx.read(|cx| tab.read(cx).resume_id())
}

/// Rewind, rewind again to an older message, then to the first.
fn rewinds(cx: &mut VisualTestAppContext, window: AnyWindowHandle, tab: &Entity<AgentTab>) {
    talk(cx, tab);
    settle_frames(cx, window);
    assert_eq!(offered(cx, tab, THREE), ["copy", "fork", "rewind"]);
    assert_eq!(
        offered(cx, tab, COMMAND),
        ["copy"],
        "a command has no place to cut"
    );
    // One click: files are not this agent's to undo, so nothing is asked.
    let three = index_of(cx, tab, THREE);
    click(cx, window, tab, &format!("rewind:{three}"));
    cx.read(|cx| assert!(tab.read(cx).rw.shot_asked.is_none(), "no sheet"));
    assert_eq!(branch(cx, tab), of("s-1", Some("before:u3")));
    assert_eq!(box_text(cx, tab), THREE);
    // The branch goes on under its own id; the message kept from before still names `s-1`.
    begin(cx, tab, "s-2");
    say(cx, tab, "Another way", Some("s-2/before:v3"));
    let two = index_of(cx, tab, TWO);
    click(cx, window, tab, &format!("rewind:{two}"));
    assert_eq!(
        branch(cx, tab),
        of("s-1", Some("before:u2")),
        "from the conversation it is in: `s-2` doesn't know its place"
    );
    // Undo goes back to the conversation the tab was on.
    let rewound = cx.read(|cx| tab.read(cx).shot_items().len()) - 1;
    click(cx, window, tab, &format!("rewound-undo:{rewound}"));
    assert_eq!(conversation(cx, tab).as_deref(), Some("s-2"));
    assert_eq!(branch(cx, tab), None);
    index_of(cx, tab, "Another way");
    // The first message: nothing before it.
    let one = index_of(cx, tab, ONE);
    click(cx, window, tab, &format!("rewind:{one}"));
    assert_eq!(branch(cx, tab), of("s-1", None));
    assert_eq!(box_text(cx, tab), ONE);
}

/// The agent refuses a rewind's branch while a message waits for it: all is as it was, the message back in the box.
fn refused(cx: &mut VisualTestAppContext, window: AnyWindowHandle, tab: &Entity<AgentTab>) {
    talk(cx, tab);
    settle_frames(cx, window);
    let whole = cx.read(|cx| tab.read(cx).shot_items().to_vec());
    let two = index_of(cx, tab, TWO);
    click(cx, window, tab, &format!("rewind:{two}"));
    feed(cx, tab, |t, cx| t.send("Try again".into(), cx));
    type_in(cx, tab, "and be brief");
    let why = "Invalid params: no such cursor";
    feed(cx, tab, |t, cx| {
        t.shot_feed(vec![Event::BranchRefused(why.into())], cx)
    });
    let items = cx.read(|cx| tab.read(cx).shot_items().to_vec());
    assert_eq!(items[..whole.len()], whole[..]);
    assert_eq!(items.len(), whole.len() + 1, "and why: {items:?}");
    assert_eq!(
        notices(cx, tab).last().cloned(),
        Some(format!("Couldn't rewind: {why}"))
    );
    assert_eq!(conversation(cx, tab).as_deref(), Some("s-1"));
    assert_eq!(branch(cx, tab), None, "the old conversation, resumed");
    assert_eq!(
        box_text(cx, tab),
        "Try again\n\nand be brief",
        "what was sent, before what was typed since"
    );
}

/// A fork's tab, its branch not open yet: the branch asked for.
fn fork(cx: &mut VisualTestAppContext, tab: &Entity<AgentTab>) -> Option<Branch> {
    let mut chat = Conversation::new();
    chat.you_as(ONE.into(), Vec::new(), Some("s-1/".into()));
    chat.apply(turn_done(true));
    let asked = of("s-1", Some("before:u2"));
    let seed = ForkSeed {
        conversation: chat,
        branch: asked.clone().expect("a branch"),
        text: TWO.into(),
        attachments: Vec::new(),
        images: Default::default(),
        pasted: 0,
    };
    feed(cx, tab, |t, cx| t.seed_fork(seed, "Source".into(), cx));
    feed(cx, tab, |t, cx| t.shot_history(Vec::new(), cx));
    assert_eq!(branch(cx, tab), asked);
    asked
}

/// The agent refuses a fork's branch: the tab says so, and its next start makes the same branch, not a new conversation.
fn refused_fork(cx: &mut VisualTestAppContext, window: AnyWindowHandle, tab: &Entity<AgentTab>) {
    let asked = fork(cx, tab);
    feed(cx, tab, |t, cx| t.send(TWO.into(), cx));
    type_in(cx, tab, "and test it");
    feed(cx, tab, |t, cx| {
        t.shot_feed(vec![Event::BranchRefused("gone".into())], cx)
    });
    settle_frames(cx, window);
    let last = cx.read(|cx| tab.read(cx).shot_items().last().cloned());
    assert_eq!(last, Some(Item::Error("Couldn't fork: gone".into())));
    assert_eq!(
        box_text(cx, tab),
        format!("{TWO}\n\nand test it"),
        "what was sent, back in the box, before what was typed since"
    );
    let rests = cx.read(|cx| quiet(&tab.read(cx).busy()));
    assert!(rests, "nothing runs: an update of its agent can go on");
    respawn(cx, tab);
    assert_eq!(branch(cx, tab), asked, "the same branch again");
}

fn respawn(cx: &mut VisualTestAppContext, tab: &Entity<AgentTab>) {
    feed(cx, tab, |t, cx| t.shot_respawn(cx));
}

fn has(cx: &VisualTestAppContext, tab: &Entity<AgentTab>, text: &str) -> bool {
    cx.read(|cx| {
        let items = tab.read(cx).shot_items();
        (items.iter()).any(|i| matches!(i, Item::You { text: t, .. } if t == text))
    })
}

/// The first message rewound in a tab that goes on with `s-1` (an Undo put it back), then asleep: it wakes on the new
/// conversation, not on the whole old one under an empty chat.
fn first_then_sleep(
    cx: &mut VisualTestAppContext,
    window: AnyWindowHandle,
    tab: &Entity<AgentTab>,
) {
    feed(cx, tab, |t, cx| t.shot_history(Vec::new(), cx));
    begin(cx, tab, "s-1");
    say(cx, tab, ONE, Some("s-1/"));
    let one = index_of(cx, tab, ONE);
    click(cx, window, tab, &format!("rewind:{one}"));
    feed(cx, tab, |t, cx| t.undo_rewind(cx));
    begin(cx, tab, "s-1");
    click(cx, window, tab, &format!("rewind:{one}"));
    assert_eq!(branch(cx, tab), of("s-1", None));
    begin(cx, tab, "s-2");
    feed(cx, tab, |t, cx| t.shot_sleep(cx));
    feed(cx, tab, |t, cx| {
        t.resume_after_classic(Some("Start over".into()), Holder::Free, None, cx)
    });
    let opened = cx.read(|cx| tab.read(cx).shot_opened());
    assert_eq!(opened, (None, None), "nothing of `s-1`");
}

/// Stopped by force, or started again for another folder, before the branch opened: the branch again.
fn stopped_before_it_started(
    cx: &mut VisualTestAppContext,
    window: AnyWindowHandle,
    tab: &Entity<AgentTab>,
) {
    talk(cx, tab);
    let two = index_of(cx, tab, TWO);
    click(cx, window, tab, &format!("rewind:{two}"));
    let asked = of("s-1", Some("before:u2"));
    feed(cx, tab, |t, cx| t.send("Try again".into(), cx));
    feed(cx, tab, |t, cx| t.shot_force_stop(cx));
    assert_eq!(branch(cx, tab), asked);
    respawn(cx, tab);
    assert_eq!(branch(cx, tab), asked);
    // Open: from now on it is the conversation itself.
    begin(cx, tab, "s-2");
    respawn(cx, tab);
    let opened = cx.read(|cx| tab.read(cx).shot_opened());
    assert_eq!(opened, (Some("s-2".into()), None));
}

/// Its agent couldn't even start: a rewind goes back, a fork keeps its branch for the next try.
fn never_spawned(cx: &mut VisualTestAppContext, window: AnyWindowHandle, tab: &Entity<AgentTab>) {
    let fail = |cx: &mut VisualTestAppContext| {
        feed(cx, tab, |t, cx| {
            t.shot_process(ProcessEvent::SpawnFailed("no such file".into()), cx)
        })
    };
    let asked = fork(cx, tab);
    fail(cx);
    respawn(cx, tab);
    assert_eq!(branch(cx, tab), asked);
    begin(cx, tab, "s-1");
    say(cx, tab, THREE, Some("s-1/before:u3"));
    let whole = cx.read(|cx| tab.read(cx).shot_items().to_vec());
    let three = index_of(cx, tab, THREE);
    click(cx, window, tab, &format!("rewind:{three}"));
    fail(cx);
    let items = cx.read(|cx| tab.read(cx).shot_items().to_vec());
    assert_eq!(items[..whole.len()], whole[..]);
    let opened = cx.read(|cx| tab.read(cx).shot_opened());
    assert_eq!(opened, (Some("s-1".into()), None));
}

/// Rewound again before the first branch opened: each step back is the one before it, chat and agent alike.
fn rewound_twice(cx: &mut VisualTestAppContext, window: AnyWindowHandle, tab: &Entity<AgentTab>) {
    talk(cx, tab);
    let whole = cx.read(|cx| tab.read(cx).shot_items().to_vec());
    for refuse in [false, true] {
        for text in [THREE, TWO] {
            let ix = index_of(cx, tab, text);
            click(cx, window, tab, &format!("rewind:{ix}"));
        }
        assert_eq!(branch(cx, tab), of("s-1", Some("before:u2")));
        let back = |cx: &mut VisualTestAppContext| {
            feed(cx, tab, |t, cx| match refuse {
                true => t.shot_feed(vec![Event::BranchRefused("gone".into())], cx),
                false => t.undo_rewind(cx),
            })
        };
        back(cx);
        assert_eq!(branch(cx, tab), of("s-1", Some("before:u3")), "{refuse}");
        assert!(has(cx, tab, TWO) && !has(cx, tab, THREE), "{refuse}");
        back(cx);
        let opened = cx.read(|cx| tab.read(cx).shot_opened());
        assert_eq!(opened, (Some("s-1".into()), None), "{refuse}");
        let items = cx.read(|cx| tab.read(cx).shot_items().to_vec());
        assert_eq!(items[..whole.len()], whole[..], "{refuse}");
    }
}

/// `/new` in a fork whose branch was refused: a new conversation, the branch forgotten.
fn fresh_after_refused(cx: &mut VisualTestAppContext, _: AnyWindowHandle, tab: &Entity<AgentTab>) {
    fork(cx, tab);
    feed(cx, tab, |t, cx| {
        t.shot_feed(vec![Event::BranchRefused("gone".into())], cx)
    });
    feed(cx, tab, |t, cx| t.restart_fresh(cx));
    respawn(cx, tab);
    assert_eq!(branch(cx, tab), None);
}
