//! M11aw's scenes (note 97): Settings → Agents with each agent's accounts and Remove's question, the usage popover's
//! account switcher, the Welcome card's login lines (not installed / not logged in / logged in), and an agent tab's
//! Log in on a login error — then, after the sign-in, the message sent again. Every status is set: no probe runs.

use fuxx_ui::theme::ActiveTheme;
use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AnyView, AnyWindowHandle, App, AppContext, Entity, VisualTestAppContext, Window, px, size,
};

use super::agent::{feed, scene_with, start};
use super::overlays::{open_preferences_on, scroll_preferences};
use super::status_bar::{FUXX, bar_workspace, usage_catalogs};
use super::welcome::{open_welcome_on, welcome_build, welcome_found, welcome_state};
use super::{
    Kind, Scene, Slot, Themes, install_shot, palette_build, render_with, save_shot, shot_theme,
    shot_themes, sidebar_appearance, slotted,
};
use crate::accounts::{AccountId, How, Status, Store};
use crate::agent_tab::{AgentTab, AgentTabEvent};
use crate::workspace_agent::Holder;
use fuxx_agent::agent_conversation::Item;
use fuxx_agent::providers::{Event, by_name};

pub(super) const FILE: &str = file!();

const SOURCES: &[&str] = &[
    "crates/fuxx/src/accounts/views/agents_page.rs",
    "crates/fuxx/src/accounts/views/popover_row.rs",
    "crates/fuxx/src/accounts/views/welcome_rows.rs",
    "crates/fuxx/src/accounts/model/rows.rs",
];

pub(super) const SCENES: &[Scene] = &[
    shot("prefs-agents-accounts", prefs_agents_accounts),
    shot("usage-popover-accounts", usage_popover_accounts),
    shot("welcome-logins", welcome_first_run),
    shot("agent-tab-log-in", agent_tab_log_in),
    Scene {
        name: "agent-tab-log-in-retry",
        run: agent_tab_log_in_retry,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: &[
            "crates/fuxx/src/agent_tab/login.rs",
            "crates/fuxx/src/agent_tab/rows.rs",
        ],
    },
];

const fn shot(name: &'static str, run: fn()) -> Scene {
    Scene {
        name,
        run,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: SOURCES,
    }
}

/// The scenes' accounts: Claude's System logged in, its "Work" (active) logged out; Codex's System and "Personal"
/// (an API key); opencode logged in, Gemini with an API key, agy unknown. Kept in the scene's own folder.
fn shot_store(scene: &str) -> Store {
    let config = fuxx_base::test_temp::dir(scene);
    let _ = std::fs::remove_dir_all(&config);
    let mut store = Store::at(&config);
    let work = store.change(|a| a.add("claude", "Work")).expect("saved");
    store
        .change(|a| a.set_active("claude", &work.id))
        .expect("saved");
    let personal = store.change(|a| a.add("codex", "Personal")).expect("saved");
    let me = |who: &str| Status::LoggedIn {
        who: Some(who.into()),
        how: How::Subscription,
    };
    let key = Status::LoggedIn {
        who: None,
        how: How::ApiKey,
    };
    let system = AccountId::system();
    store.shot_status("claude", &system, me("me@example.com"));
    store.shot_status("claude", &work.id, Status::LoggedOut);
    store.shot_status("agy", &system, Status::Unknown);
    store.shot_status("codex", &system, me("me@example.com"));
    store.shot_status("codex", &personal.id, key.clone());
    store.shot_status("opencode", &system, me("Anthropic"));
    store.shot_status("gemini", &system, key);
    store
}

/// Settings → Agents: the five agents, Claude's Work row active and logged out (Log in), Codex's Personal with
/// Remove's question open, agy's one-login line.
fn prefs_agents_accounts() {
    use crate::preferences::Section;
    let dims = size(px(1400.0), px(900.0));
    for &(slug, name) in shot_themes() {
        let theme = shot_theme(name);
        let slot: Slot = Rc::new(RefCell::new(None));
        let inner = palette_build(theme, slot.clone());
        let build = move |window: &mut Window, cx: &mut App| -> AnyView {
            cx.set_global(shot_store("prefs-agents-accounts"));
            inner(window, cx)
        };
        let n = format!("prefs-agents-accounts-{slug}");
        let act = move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
            let ws = slotted(&slot);
            open_preferences_on(cx, window, &ws, Section::Agents, true);
            let page = cx.read(|cx| {
                let panel = ws
                    .read(cx)
                    .preferences_panel()
                    .cloned()
                    .expect("Preferences open");
                assert_eq!(panel.read(cx).section(), Section::Agents, "{n}");
                panel.read(cx).agents_page()
            });
            let personal = cx.read(|cx| {
                let store = cx.global::<Store>();
                let rows = crate::accounts::rows(store.accounts(), "claude", |id| {
                    store.shown("claude", id)
                });
                let words: Vec<(&str, &str, bool)> = rows
                    .iter()
                    .map(|r| (r.label.as_str(), r.status.as_str(), r.active))
                    .collect();
                assert_eq!(
                    words,
                    [
                        (
                            "System",
                            "Logged in as me@example.com · subscription",
                            false
                        ),
                        ("Work", "Not logged in", true),
                    ],
                    "{n}"
                );
                store
                    .accounts()
                    .of("codex")
                    .next()
                    .expect("Personal")
                    .id
                    .clone()
            });
            cx.update(|cx| {
                page.update(cx, |p, cx| {
                    p.shot_ask_remove("codex", &personal);
                    cx.notify();
                })
            });
            super::settle(cx, window);
            // Past the Agent tabs group (~270 pt) and the Updates one (~220 pt, M11bk), so the page shows what it
            // showed before them.
            scroll_preferences(cx, window, &ws, 490.0);
            slot.borrow_mut().take();
        };
        let shot = render_with(&theme, dims, build, act);
        save_shot("prefs-agents-accounts", slug, &shot);
    }
}

/// The usage popover open on Claude: its limits under an Account switcher (System, Work — active).
fn usage_popover_accounts() {
    use fuxx_ui::theme::tokens::size::SIDEBAR_DEFAULT_WIDTH;
    let dims = size(px(1000.0), px(760.0));
    for &(slug, name) in shot_themes() {
        let theme = shot_theme(name);
        let slot: Slot = Rc::new(RefCell::new(None));
        let keep = slot.clone();
        let build = move |window: &mut Window, cx: &mut App| -> AnyView {
            install_shot(theme, sidebar_appearance(cx), cx);
            cx.set_global(usage_catalogs());
            cx.set_global(shot_store("usage-popover-accounts"));
            let ws = cx.new(|cx| {
                let mut ws = bar_workspace(
                    0,
                    SIDEBAR_DEFAULT_WIDTH,
                    (FUXX, "main"),
                    &[3000],
                    window,
                    cx,
                );
                ws.usage_hover.open_now();
                ws.usage_detail = Some("claude");
                ws
            });
            *keep.borrow_mut() = Some(ws.clone());
            ws.into()
        };
        let n = format!("usage-popover-accounts-{slug}");
        let act = move |cx: &mut VisualTestAppContext, _: AnyWindowHandle| {
            cx.read(|cx| {
                let ui = cx.theme().ui();
                assert!(
                    crate::accounts::popover_row("claude", &ui, cx).is_some(),
                    "{n}: Claude has accounts to switch"
                );
                assert!(
                    crate::accounts::popover_row("agy", &ui, cx).is_none(),
                    "{n}: agy has only System"
                );
            });
            slot.borrow_mut().take();
        };
        let shot = render_with(&theme, dims, build, act);
        save_shot("usage-popover-accounts", slug, &shot);
    }
}

/// The first run: Claude's active account (Work) not logged in — Log in; Codex and opencode logged in — Accounts…;
/// agy says nothing (no status); Gemini not found — its install line.
fn welcome_first_run() {
    use crate::agent_detect::Found;
    use crate::welcome_items::Origin;
    use std::cell::Cell;

    let dims = size(px(960.0), px(600.0));
    for &(slug, name) in shot_themes() {
        let theme = shot_theme(name);
        let slot: Slot = Rc::new(RefCell::new(None));
        let over = Rc::new(Cell::new(0));
        let inner = welcome_build(
            theme,
            fuxx_agent::presets::builtins(),
            false,
            slot.clone(),
            over.clone(),
        );
        let build = move |window: &mut Window, cx: &mut App| -> AnyView {
            cx.set_global(shot_store("welcome-logins"));
            inner(window, cx)
        };
        let n = format!("welcome-logins-{slug}");
        let act = move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
            let ws = slotted(&slot);
            open_welcome_on(cx, window, &ws, Origin::FirstRun { over: over.get() });
            let found: Vec<Found> = fuxx_agent::presets::builtins()
                .iter()
                .map(|p| {
                    if p.command.starts_with("gemini") {
                        Found::No
                    } else {
                        Found::Yes
                    }
                })
                .collect();
            welcome_found(cx, window, &ws, found);
            let texts = welcome_state(cx, &ws).1;
            for want in [
                "Not logged in",
                "Log in",
                "Logged in as me@example.com",
                "Logged in as Anthropic",
                "Accounts\u{2026}",
            ] {
                assert!(texts.iter().any(|t| t == want), "{n}: {want}: {texts:?}");
            }
            let gemini = fuxx_agent::presets::install_command("gemini").expect("gemini's command");
            assert!(
                texts.iter().any(|t| t == gemini),
                "{n}: not installed: {texts:?}"
            );
            slot.borrow_mut().take();
        };
        let shot = render_with(&theme, dims, build, act);
        save_shot("welcome-logins", slug, &shot);
    }
}

/// A Native Claude tab whose session fails for want of a login, after the agent offered its own terminal login.
fn failed_login(n: &str, cx: &mut VisualTestAppContext, tab: &Entity<AgentTab>) {
    let words = fuxx_agent::providers::acp::login_hint("claude").expect("Claude's login words");
    let offered = ["claude-agent-acp", "--cli", "auth", "login"].map(String::from);
    feed(cx, tab, |t, cx| {
        t.shot_feed(vec![Event::LoginMethods(vec![offered.to_vec()])], cx)
    });
    feed(cx, tab, |t, cx| t.send("Say hello in one word".into(), cx));
    feed(cx, tab, |t, cx| {
        // As a failed session says it: the error, then the held message's turn failing with the same words.
        let why = words.to_string();
        let failed = Event::TurnDone {
            ok: false,
            message: Some(why.clone()),
        };
        t.shot_feed(vec![Event::Error(why), failed], cx)
    });
    cx.read(|cx| {
        let t = tab.read(cx);
        let error = t
            .shot_items()
            .iter()
            .find_map(|i| match i {
                Item::Error(e) => Some(e.clone()),
                _ => None,
            })
            .expect("the login error");
        assert!(t.login_needed(&error), "{n}: its row shows Log in");
    });
}

/// The login error with its Log in button; pressing it asks for the login the agent offered.
fn agent_tab_log_in() {
    let provider = by_name("claude+native").expect("Claude's Native provider");
    scene_with(
        provider,
        start(),
        "agent-tab-log-in",
        super::acp::DIMS,
        |n, cx, _, tab| {
            failed_login(n, cx, tab);
            let asked: Rc<RefCell<Vec<Vec<Vec<String>>>>> = Rc::default();
            let seen = asked.clone();
            let _sub = cx.update(|cx| {
                cx.subscribe(tab, move |_, event: &AgentTabEvent, _| {
                    if let AgentTabEvent::LogIn(offered) = event {
                        seen.borrow_mut().push(offered.clone());
                    }
                })
            });
            feed(cx, tab, |t, cx| t.log_in(cx));
            let first = asked.borrow().first().and_then(|o| o.first()).cloned();
            assert_eq!(
                first.as_ref().map(|c| c[0].as_str()),
                Some("claude-agent-acp"),
                "{n}: Log in runs the login the agent offered"
            );
        },
    );
}

/// After the sign-in: the error and its message's row go, the agent starts again, and the message is sent again; an asleep
/// tab does it once the check it waits for says yes.
fn agent_tab_log_in_retry() {
    let provider = by_name("claude+native").expect("Claude's Native provider");
    scene_with(
        provider,
        start(),
        "agent-tab-log-in-retry",
        super::acp::DIMS,
        |n, cx, _, tab| {
            for asleep in [false, true] {
                failed_login(n, cx, tab);
                if asleep {
                    feed(cx, tab, |t, cx| t.shot_sleep(cx));
                }
                feed(cx, tab, |t, cx| t.retry_after_login(cx));
                if asleep {
                    feed(cx, tab, |t, cx| {
                        t.resume_after_classic(None, Holder::Free, None, cx)
                    });
                }
                cx.read(|cx| {
                    let t = tab.read(cx);
                    assert!(!t.asleep() && !t.shot_waking(), "{n}: it started");
                    let items = t.shot_items();
                    assert!(
                        !items.iter().any(|i| matches!(i, Item::Error(_))),
                        "{n}: the error went: {items:?}"
                    );
                    let yous: Vec<&String> = items
                        .iter()
                        .filter_map(|i| match i {
                            Item::You { text, .. } => Some(text),
                            _ => None,
                        })
                        .collect();
                    let sent = 1 + usize::from(asleep);
                    assert_eq!(yous.len(), sent, "{n}: sent again, once: {yous:?}");
                });
                feed(cx, tab, |t, cx| {
                    t.shot_feed(vec![super::agent_box::turn_done()], cx)
                });
            }
        },
    );
}
