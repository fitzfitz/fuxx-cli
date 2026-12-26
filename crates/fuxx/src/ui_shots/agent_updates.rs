//! M11bk's scenes: Settings → Agents → Updates with a row in each state, and while the first look runs; a tab while its
//! program is updated; and (State) what waits for the update in an awake, an asleep, a paused and a starting tab, and when
//! an update may start. Every row
//! is set: no program or network is asked.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{AnyView, AnyWindowHandle, App, Entity, VisualTestAppContext, Window, px, size};

use super::agent::agent_workspace;
use super::agent_box::{feed, notices, run_scene, said, start, turn_done, written};
use super::chrome::settle_frames;
use super::overlays::{open_preferences_on, scroll_preferences};
use super::{
    Kind, Scene, Slot, Themes, palette_build, render_with, save_shot, shoot_with, shot_theme,
    shot_themes, slotted,
};
use crate::agent_catalog::Catalogs;
use crate::agent_tab::{AgentTab, Attachment};
use crate::agent_updates::{AgentRow, AgentUpdates, Doing};
use crate::preferences::Section;
use crate::shared_commands::Shared;
use crate::workspace_agent::Holder;
use fuxx_agent::providers::Provider;
use fuxx_agent::providers::claude::CLAUDE;
use fuxx_agent::updates::{Done, Offer, Owner};
use fuxx_base::version::Version;
use fuxx_term::procs::Proc;

/// This file, as `registry::AREAS` pairs it with `SCENES`.
pub(super) const FILE: &str = file!();

const SOURCES: &[&str] = &[
    "crates/fuxx/src/agent_updates/view.rs",
    "crates/fuxx/src/agent_updates/model.rs",
];

const HOLD: &[&str] = &[
    "crates/fuxx/src/agent_tab/update_hold.rs",
    "crates/fuxx/src/agent_tab/mod.rs",
    "crates/fuxx/src/agent_tab/shared/mod.rs",
    "crates/fuxx/src/agent_updates/runner.rs",
];

pub(super) const SCENES: &[Scene] = &[
    Scene {
        name: "prefs-agents-updates",
        run: prefs_agents_updates,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: SOURCES,
    },
    Scene {
        name: "prefs-agents-updates-first",
        run: prefs_agents_updates_first,
        themes: Themes::One,
        serial: false,
        kind: Kind::Visual,
        sources: SOURCES,
    },
    Scene {
        name: "agent-updating",
        run: agent_updating,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: HOLD,
    },
    Scene {
        name: "agent-update-held",
        run: agent_update_held,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: HOLD,
    },
    Scene {
        name: "agent-update-turn",
        run: agent_update_turn,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: HOLD,
    },
];

const OLD: Version = Version(0, 174, 0);
const NEW: Version = Version(0, 180, 0);

/// A row per agent fuxx updates, each `(what it offers, what happens to it, how its last update ended)`.
fn rows(states: [(Offer, Doing, Option<Done>); 4]) -> Vec<AgentRow> {
    let agents = fuxx_agent::providers::acp::updatable();
    let states = agents.into_iter().zip(states);
    let row = states.map(|((agent, provider), (offer, doing, ended))| AgentRow {
        agent,
        updates: provider.updates().expect("its updates"),
        now: Some(OLD),
        owner: Owner::Itself,
        offer,
        offline: false,
        doing,
        ended,
    });
    row.collect()
}

/// Settings → Agents over `updates`, saved as `name`.
fn page(
    name: &'static str,
    themes: &[(&'static str, &'static str)],
    updates: fn() -> AgentUpdates,
) {
    for &(slug, theme) in themes {
        let theme = shot_theme(theme);
        let slot: Slot = Rc::new(RefCell::new(None));
        let inner = palette_build(theme, slot.clone());
        let build = move |window: &mut Window, cx: &mut App| -> AnyView {
            cx.set_global(updates());
            inner(window, cx)
        };
        let act = move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
            let ws = slotted(&slot);
            open_preferences_on(cx, window, &ws, Section::Agents, true);
            // Past the Agent tabs group.
            scroll_preferences(cx, window, &ws, 270.0);
            slot.borrow_mut().take();
        };
        let shot = render_with(&theme, size(px(1400.0), px(900.0)), build, act);
        save_shot(name, slug, &shot);
    }
}

/// One waits, one offers a version, one failed, one updates itself.
fn prefs_agents_updates() {
    page("prefs-agents-updates", shot_themes(), || {
        let newer = Offer::Newer {
            to: NEW,
            by_itself: true,
        };
        let failed = Done::PutBack {
            bad: NEW,
            back: OLD,
        };
        AgentUpdates::fixed(rows([
            (newer, Doing::Waiting(2), None),
            (newer, Doing::Nothing, None),
            (newer, Doing::Nothing, Some(failed)),
            (Offer::UpdatesItself, Doing::Nothing, None),
        ]))
    });
}

/// Before the first look is done: no row yet.
fn prefs_agents_updates_first() {
    page("prefs-agents-updates-first", &shot_themes()[..1], || {
        AgentUpdates::fixed(Vec::new())
    });
}

/// Claude's program starts being updated.
fn hold(cx: &mut App) {
    let mut updates = AgentUpdates::fixed(Vec::new());
    updates.shot_hold(Some("claude"));
    cx.set_global(updates);
}

/// The update lets go of `tab`.
fn let_go(cx: &mut VisualTestAppContext, tab: &Entity<AgentTab>) {
    cx.update(|cx| cx.global_mut::<AgentUpdates>().shot_hold(None));
    feed(cx, tab, |t, cx| t.update_released(cx));
}

/// A Claude tab whose program is being updated: what you sent waits under the conversation and says for what.
fn agent_updating() {
    let n = "agent-updating";
    for &(slug, theme) in shot_themes() {
        let theme = shot_theme(theme);
        let slot: Slot = Rc::default();
        let build = agent_workspace(theme, slot.clone(), |ws, window, cx| {
            let web = std::path::Path::new("/Users/me/code/web");
            ws.open_shot_session("web", web, super::SHELL_TEXT, None, window, cx);
            let web = ws.sessions.position(|s| s.label() == "web").expect("web");
            let id = ws.sessions.items()[web].id;
            ws.agent_beside(id, "claude", window, cx);
        });
        shoot_with(
            n,
            slug,
            &theme,
            size(px(960.0), px(600.0)),
            build,
            |cx, window| {
                let ws = slot.borrow_mut().take().expect("the workspace");
                settle_frames(cx, window);
                let view = cx.read(|cx| {
                    let views: Vec<_> = ws.read(cx).agent_views().cloned().collect();
                    views.into_iter().next().expect("the tab")
                });
                feed(cx, &view, |t, cx| t.send("Fix the parser".into(), cx));
                feed(cx, &view, |t, cx| t.shot_feed(vec![turn_done()], cx));
                feed(cx, &view, |t, cx| t.shot_sleep(cx));
                cx.update(hold);
                feed(cx, &view, |t, cx| t.send("Now the lexer".into(), cx));
                settle_frames(cx, window);
            },
        );
    }
}

/// What is sent while Claude's program is updated goes once, after it: in an awake tab, an asleep one (after the check), a
/// paused one (back into the box when the classic view still holds the conversation) and one that starts meanwhile.
fn agent_update_held() {
    run_scene(
        "agent-update-held",
        &CLAUDE,
        start(None, None),
        |n, cx, tab, _| {
            let told = |cx: &VisualTestAppContext, text: &str| {
                let lines = written(cx, tab);
                lines
                    .iter()
                    .filter(|l| l.to_string().contains(text))
                    .count()
            };
            let send = |cx: &mut VisualTestAppContext, text: &'static str| {
                feed(cx, tab, |t, cx| t.send(text.into(), cx));
            };
            let done = |cx: &mut VisualTestAppContext| {
                feed(cx, tab, |t, cx| t.shot_feed(vec![turn_done()], cx));
            };
            let free = |cx: &mut VisualTestAppContext| {
                feed(cx, tab, |t, cx| {
                    t.resume_after_classic(None, Holder::Free, None, cx)
                });
            };
            // Nothing asks the program a short question meanwhile (a folder that isn't there: nothing would start).
            let gone = std::path::PathBuf::from("/nowhere/m11bk");
            cx.update(|cx| {
                hold(cx);
                crate::agent_updates::listen(cx);
                crate::agent_catalog::load_catalog(&CLAUDE, &[], gone.clone(), cx);
                crate::agent_catalog::load_usage(&CLAUDE, gone.clone(), cx);
                let asked = cx.global::<Catalogs>();
                let list = asked.catalog(&CLAUDE.catalog_key(), &gone);
                assert_eq!(list, None, "{n}: no list is read");
                assert_eq!(asked.usage_read_at("claude"), None, "{n}: nor the usage");
            });
            // Awake: another tab was at work, so its own process is still there.
            cx.update(hold);
            send(cx, "to the awake one");
            assert_eq!(told(cx, "to the awake one"), 0, "{n}: it waits");
            let_go(cx, tab);
            assert_eq!(told(cx, "to the awake one"), 1, "{n}: it goes once");
            done(cx);

            // Asleep: checked first, then it starts and goes.
            feed(cx, tab, |t, cx| t.shot_sleep(cx));
            cx.update(hold);
            send(cx, "to the asleep one");
            assert!(
                !cx.read(|cx| tab.read(cx).shot_waking()),
                "{n}: no check yet"
            );
            let_go(cx, tab);
            assert!(cx.read(|cx| tab.read(cx).shot_waking()), "{n}: the check");
            assert_eq!(told(cx, "to the asleep one"), 0, "{n}: not before it");
            free(cx);
            assert_eq!(told(cx, "to the asleep one"), 1, "{n}");
            assert!(!cx.read(|cx| tab.read(cx).asleep()), "{n}: awake");
            done(cx);

            // What you put in its box meanwhile stays there: only you send it.
            feed(cx, tab, |t, cx| t.shot_sleep(cx));
            cx.update(hold);
            let note = "a note for later";
            feed(cx, tab, |t, cx| t.attach(Attachment::Text(note.into()), cx));
            let kept = said(cx, tab).len();
            feed(cx, tab, |t, cx| t.run_shared(Shared::Compact, cx));
            let_go(cx, tab);
            free(cx);
            assert_eq!(said(cx, tab).len(), kept, "{n}: nothing of yours goes");
            assert_eq!(told(cx, note), 0, "{n}: {:?}", written(cx, tab));
            let chips = cx.read(|cx| tab.read(cx).shot_attachments().len());
            assert_eq!(chips, 1, "{n}: the chip waits for you");
            done(cx);
            send(cx, "with the note");
            assert_eq!(told(cx, note), 1, "{n}: it goes with your message");
            done(cx);

            // Its start asked for during the update waits too, with what is said meanwhile.
            feed(cx, tab, |t, cx| t.shot_sleep(cx));
            send(cx, "the check runs");
            cx.update(hold);
            let before = notices(cx, tab).len();
            feed(cx, tab, |t, cx| {
                t.resume_after_classic(Some("the check runs".into()), Holder::Free, None, cx)
            });
            assert_eq!(told(cx, "the check runs"), 0, "{n}: nothing starts");
            let_go(cx, tab);
            free(cx);
            assert_eq!(told(cx, "the check runs"), 1, "{n}: it starts after");
            assert_eq!(notices(cx, tab).len(), before, "{n}: without a word");
            done(cx);

            // Paused for the classic view, still open after the update: back into the box.
            feed(cx, tab, |t, cx| t.pause_for_classic(cx));
            cx.update(hold);
            send(cx, "to the paused one");
            let_go(cx, tab);
            feed(cx, tab, |t, cx| {
                t.resume_after_classic(None, Holder::Held, None, cx)
            });
            assert_eq!(
                told(cx, "to the paused one"),
                0,
                "{n}: never a second writer"
            );
            let text = cx.read(|cx| tab.read(cx).shot_composer().read(cx).text().to_string());
            assert_eq!(text, "to the paused one", "{n}: yours to send again");
            assert_eq!(said(cx, tab).len(), 4, "{n}: {:?}", said(cx, tab));
            println!("ui-shots: {n}: each message once, after the update");
        },
    );
}

/// Codex's update meets two Codex tabs: while one works, neither sleeps and nothing is held; once both rest, both sleep,
/// with a message sent while the process list was read kept for after it.
fn agent_update_turn() {
    let n = "agent-update-turn";
    let theme = shot_theme(shot_themes()[0].1);
    let slot: Slot = Rc::default();
    let build = agent_workspace(theme, slot.clone(), |ws, window, cx| {
        for name in ["web", "api"] {
            let folder = std::path::Path::new("/Users/me/code").join(name);
            ws.open_shot_session(name, &folder, super::SHELL_TEXT, None, window, cx);
            let at = ws.sessions.position(|s| s.label() == name).expect(name);
            let id = ws.sessions.items()[at].id;
            ws.agent_beside(id, "codex", window, cx);
        }
    });
    let act = move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
        let ws = slot.borrow_mut().take().expect("the workspace");
        settle_frames(cx, window);
        let tabs: Vec<Entity<AgentTab>> =
            cx.read(|cx| ws.read(cx).agent_views().cloned().collect());
        let [one, two] = &tabs[..] else {
            panic!("{n}: {} tabs", tabs.len());
        };
        let table: Vec<Proc> = [(5001, one), (5002, two)]
            .map(|(pid, tab)| {
                feed(cx, tab, |t, _| t.shot_runs(pid));
                Proc {
                    pid,
                    ppid: 1,
                    pgid: pid,
                    tpgid: 0,
                    stat: "S".into(),
                    args: "codex app-server".into(),
                }
            })
            .into();
        cx.update(|cx| {
            let newer = Offer::Newer {
                to: NEW,
                by_itself: true,
            };
            let nothing = || (newer, Doing::Nothing, None);
            let rows = rows([nothing(), nothing(), nothing(), nothing()]);
            cx.set_global(AgentUpdates::fixed(rows));
        });
        let asleep =
            |cx: &VisualTestAppContext| cx.read(|cx| [one, two].map(|tab| tab.read(cx).asleep()));
        let turn = |cx: &mut VisualTestAppContext, table: &[Proc]| {
            cx.update(|cx| crate::agent_updates::all_rest("codex", &tabs, Some(table), cx))
        };
        let begin = |cx: &mut VisualTestAppContext| {
            cx.update(|cx| crate::agent_updates::shot_begin("codex", cx))
        };
        let held =
            |cx: &VisualTestAppContext| cx.read(|cx| crate::agent_updates::held("codex", cx));
        let doing = |cx: &VisualTestAppContext| {
            cx.read(|cx| {
                let rows = cx.global::<AgentUpdates>().rows();
                let row = rows.iter().find(|r| r.agent == "codex");
                row.expect("its row").doing.clone()
            })
        };

        feed(cx, one, |t, cx| t.send("Fix the parser".into(), cx));
        assert!(begin(cx) && held(cx), "{n}: its turn");
        assert!(!turn(cx, &table), "{n}: one works");
        assert_eq!(asleep(cx), [false, false], "{n}: so none sleeps");
        assert_eq!(doing(cx), Doing::Waiting(1), "{n}");
        assert!(!held(cx), "{n}: and it lets go");

        feed(cx, one, |t, cx| t.shot_feed(vec![turn_done()], cx));
        assert!(begin(cx), "{n}: its turn again");
        // A message lands while the process list is read.
        feed(cx, two, |t, cx| t.send("Now the lexer".into(), cx));
        // Something a tab started still runs.
        let mut server = table.clone();
        server.push(Proc {
            pid: 5003,
            ppid: 5001,
            pgid: 5003,
            args: "node server.js".into(),
            ..table[0].clone()
        });
        assert!(!turn(cx, &server), "{n}: a server runs");
        assert_eq!(asleep(cx), [false, false], "{n}");
        assert!(begin(cx), "{n}");
        feed(cx, two, |t, cx| t.shot_feed(vec![turn_done()], cx));
        feed(cx, two, |t, cx| t.send("And the tests".into(), cx));
        assert!(turn(cx, &table), "{n}: both rest");
        assert_eq!(asleep(cx), [true, true], "{n}: both sleep");
        assert_eq!(doing(cx), Doing::Updating, "{n}");
        assert!(held(cx), "{n}: until it ends");
        let waits = cx.read(|cx| [one, two].map(|tab| tab.read(cx).shot_pending()));
        assert_eq!(waits, [0, 1], "{n}: the message waits");
        cx.update(|cx| crate::agent_updates::release(&tabs, cx));
        let waking = cx.read(|cx| [one, two].map(|tab| tab.read(cx).shot_waking()));
        assert_eq!(waking, [false, true], "{n}: only its tab starts again");
        println!("ui-shots: {n}: all sleep, or none");
    };
    render_with(&theme, size(px(960.0), px(600.0)), build, act);
}
