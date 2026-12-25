//! The right sidebar's Agents panel (chore 2026-12-19): a Claude tab in fuxx-cli followed, the sidebar open on Agents,
//! over M11az's made-up record (`agent_sessions::fill`: three Claude sessions in fuxx-cli — one open in a tab, one from
//! your setup — and one in fuxx-landing):
//! - `agent-sessions-sidebar-project`: Project, fuxx-cli's three; the tab shows one of them (open).
//! - `agent-sessions-sidebar-all`: All on a Native tab (`claude+native`), fuxx-cli open, fuxx-landing folded.
//! - `agent-sessions-sidebar-ask`: All with both projects open, two ticked and Delete pressed: the foot's question.
//! - `agent-sessions-sidebar-menu`: the menu's Resume opens a tab on that session and its Delete… asks about it; then
//!   a row's menu open.
//! - `agent-sessions-sidebar-empty`: Project in a folder with no sessions.
//! - `-picked`: a row hovered, two picked (the pick's foot); `-goto`, `-classic`, `-classic-held`, `-menu-open`:
//!   `agent_sessions_reach`.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use gpui::{AnyView, AnyWindowHandle, App, VisualTestAppContext, Window, point, px, size};

use super::agent_sessions::{OPEN, SETUP, TICKED, fill};
use super::agent_sessions_reach::{Reach, reach};
use super::branch::settle_until;
use super::{
    Kind, Scene, Slot, Themes, palette_build, render_with, save_shot, settle, shot_theme,
    shot_themes, slotted,
};
use crate::agent_sessions::Scope;

pub(super) const FILE: &str = file!();

const SOURCES: &[&str] = &[
    "crates/fuxx/src/agent_sessions/views/sidebar.rs",
    "crates/fuxx/src/agent_sessions/views/group.rs",
    "crates/fuxx/src/agent_sessions/tidy.rs",
    "crates/fuxx/src/agent_sessions/mod.rs",
    "crates/fuxx/src/right_sidebar/",
    "crates/fuxx/src/files_panel/",
    "crates/fuxx/src/panel_kit.rs",
    "crates/fuxx/src/agent_sessions/views/shared.rs",
    "crates/fuxx/src/agent_sessions/side.rs",
    "crates/fuxx/src/right_sidebar_agents.rs",
    "crates/fuxx/src/context_menu.rs",
    "crates/fuxx/src/context_menu/session.rs",
    "crates/fuxx/src/agent_sessions/views/side_row.rs",
    "crates/fuxx/src/agent_sessions/views/side_foot.rs",
    "crates/fuxx/src/agent_sessions/side_words.rs",
    "crates/fuxx/src/workspace_sessions.rs",
    "crates/fuxx/src/right_sidebar_agents_header.rs",
    "crates/fuxx/src/agent_sessions/side_pick.rs",
    "crates/fuxx/src/ui_shots/agent_sessions_reach.rs",
];

/// A scene of `name` doing `step` (its run never takes the name twice).
macro_rules! scene {
    ($name:literal, $step:expr) => {
        shot($name, || shoot($name, $step))
    };
}

pub(super) const SCENES: &[Scene] = &[
    scene!("agent-sessions-sidebar-project", Step::Project),
    scene!("agent-sessions-sidebar-all", Step::All),
    scene!("agent-sessions-sidebar-ask", Step::Ask),
    scene!("agent-sessions-sidebar-menu", Step::Menu),
    scene!("agent-sessions-sidebar-empty", Step::Empty),
    scene!("agent-sessions-sidebar-picked", Step::Picked),
    scene!("agent-sessions-sidebar-goto", Step::Reach(Reach::GoTo)),
    scene!(
        "agent-sessions-sidebar-classic",
        Step::Reach(Reach::Classic)
    ),
    scene!(
        "agent-sessions-sidebar-classic-held",
        Step::Reach(Reach::Held)
    ),
    scene!(
        "agent-sessions-sidebar-menu-open",
        Step::Reach(Reach::MenuOpen)
    ),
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

/// What a scene does once the panel shows.
#[derive(Clone, Copy, PartialEq)]
enum Step {
    Project,
    All,
    Ask,
    Menu,
    Empty,
    Picked,
    Reach(Reach),
}

/// Shoots `name` in both themes: a Claude tab followed in fuxx-cli (an empty folder for `Empty`), the right sidebar
/// open on Agents, then `step`.
fn shoot(name: &'static str, step: Step) {
    let dims = size(px(1400.0), px(900.0));
    for &(slug, theme_name) in shot_themes() {
        let theme = shot_theme(theme_name);
        let slot: Slot = Rc::new(RefCell::new(None));
        let inner = palette_build(theme, slot.clone());
        let root = fuxx_base::test_temp::dir(&format!("{name}-folders"));
        fill(&root);
        let folder: PathBuf = if step == Step::Empty {
            let empty = root.join("code/empty");
            std::fs::create_dir_all(&empty).expect("the empty folder");
            empty
        } else {
            root.join("code/fuxx-cli")
        };
        let build = move |window: &mut Window, cx: &mut App| -> AnyView {
            crate::agent_sessions::init(cx);
            cx.set_global(crate::agent_sessions::ShotOpen(vec![OPEN.into()]));
            inner(window, cx)
        };
        let n = format!("{name}-{slug}");
        let act = move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
            let ws = slotted(&slot);
            let scope = match step {
                Step::Project | Step::Empty | Step::Reach(_) => Scope::Project,
                _ => Scope::All,
            };
            let tab = cx
                .update_window(window, |_, window, cx| {
                    ws.update(cx, |ws, cx| {
                        let pane = ws.model.focused_pane().expect("a pane");
                        let tab = ws
                            .new_agent_tab(pane, "claude", window, cx)
                            .expect("a Claude tab");
                        if let Some(agent) = ws
                            .model
                            .data_of_mut::<crate::agent_tab::tab_item::AgentData>(tab)
                        {
                            let (cwd, conversation, provider) =
                                (&mut agent.cwd, &mut agent.conversation, &mut agent.provider);
                            *cwd = folder.clone();
                            // Project: the tab shows a session of the record (seen open from the tab itself, not
                            // the scene's list); All: a Native tab, whose id names its protocol.
                            match step {
                                Step::Project | Step::Reach(_) => {
                                    *conversation = Some(TICKED[0].into())
                                }
                                Step::All => *provider = "claude+native".into(),
                                _ => {}
                            }
                        }
                        ws.select_tab(tab, window, cx);
                        ws.sidebar.hidden = true;
                        ws.right_sidebar.hidden = false;
                        ws.right_sidebar.panel = crate::right_sidebar_agents::KEY;
                        ws.panels.agents.scope = scope;
                        ws.follow_terminal(cx);
                        cx.notify();
                        tab
                    })
                })
                .expect("the window");
            settle(cx, window);
            let (tabs, shown) = cx.read(|cx| ws.read(cx).right_panels_shown());
            assert!(
                tabs.contains(&crate::right_sidebar_agents::KEY),
                "{n}: the strip has Agents"
            );
            assert_eq!(
                shown,
                crate::right_sidebar_agents::KEY,
                "{n}: the Agents panel shows"
            );
            let group = cx
                .read(|cx| ws.read(cx).panels.agents.group.clone())
                .expect("the panel's sessions");
            match step {
                Step::Project => {
                    let open = cx.read(|cx| group.read(cx).open_here(cx));
                    assert!(
                        open.contains(TICKED[0]),
                        "{n}: the tab's own session is open (review finding 2)"
                    );
                }
                Step::All => {
                    let listed = cx.read(|cx| group.read(cx).shot_listed(cx));
                    assert_eq!(
                        listed, 4,
                        "{n}: a Native tab lists Claude's sessions (review finding 1)"
                    );
                }
                Step::Empty => {}
                Step::Picked => super::agent_sessions_reach::picked(cx, window, &group, &root, &n),
                Step::Reach(what) => reach(what, cx, window, &ws, &group, tab, &root, &n),
                Step::Ask => {
                    // fuxx-landing's fold opened too, so both ticked rows show.
                    let landing = root.join("code/fuxx-landing");
                    cx.update(|cx| {
                        group.update(cx, |g, cx| {
                            g.shot_open_fold(&landing, cx);
                            g.shot_tick_and_delete(&TICKED, cx);
                        })
                    });
                    let asked = settle_until(cx, window, 10, |cx| {
                        cx.read(|cx| group.read(cx).shot_asking().is_some())
                    });
                    assert!(asked, "{n}: Delete asks");
                    let ids = cx
                        .read(|cx| group.read(cx).shot_asking())
                        .unwrap_or_default();
                    assert_eq!(ids.len(), 2, "{n}: the question names both");
                }
                Step::Menu => {
                    use crate::context_menu::MenuAction;
                    use crate::workspace_menu::MenuFrom;
                    let from = |id: &str| MenuFrom::AgentSession {
                        agent: "claude".into(),
                        project: root.join("code/fuxx-cli"),
                        id: id.into(),
                    };
                    // Resume: a new Claude tab on that session, focused.
                    cx.update_window(window, |_, window, cx| {
                        ws.update(cx, |ws, cx| {
                            ws.run_menu_action(from(SETUP), MenuAction::ResumeSession, window, cx)
                        })
                    })
                    .expect("the window");
                    settle(cx, window);
                    let resumed = cx.read(|cx| {
                        let ws = ws.read(cx);
                        let focused = ws.model.focused_tab().expect("a focused tab");
                        let kind = ws.model.tab(focused).map(|t| t.data.clone_box());
                        (focused != tab, kind)
                    });
                    assert!(resumed.0, "{n}: Resume opened a tab");
                    assert!(
                        resumed
                            .1
                            .as_ref()
                            .and_then(|d| crate::agent_tab::tab_item::agent_of(d.as_ref()))
                            .and_then(|a| a.conversation.as_deref())
                            == Some(SETUP),
                        "{n}: on that session: {:?}",
                        resumed.1
                    );
                    // Delete…: the foot asks about that one; then No.
                    cx.update_window(window, |_, window, cx| {
                        ws.update(cx, |ws, cx| {
                            ws.run_menu_action(
                                from(TICKED[0]),
                                MenuAction::DeleteSession,
                                window,
                                cx,
                            )
                        })
                    })
                    .expect("the window");
                    let asked = settle_until(cx, window, 10, |cx| {
                        cx.read(|cx| group.read(cx).shot_asking().is_some())
                    });
                    assert!(asked, "{n}: Delete… asks");
                    let ids = cx
                        .read(|cx| group.read(cx).shot_asking())
                        .unwrap_or_default();
                    assert_eq!(ids, [TICKED[0].to_string()], "{n}: about that session");
                    cx.update(|cx| group.update(cx, |g, cx| g.cancel_ask(cx)));
                    // A row's menu, over the panel.
                    cx.update_window(window, |_, window, cx| {
                        ws.update(cx, |ws, cx| {
                            ws.open_session_menu(
                                "claude".into(),
                                root.join("code/fuxx-cli"),
                                TICKED[0].into(),
                                crate::context_menu::SessionCase::Closed { picked: false },
                                point(px(1180.0), px(170.0)),
                                window,
                                cx,
                            )
                        })
                    })
                    .expect("the window");
                    settle(cx, window);
                    assert!(
                        cx.read(|cx| ws.read(cx).overlay.is::<crate::workspace_menu::OpenMenu>()),
                        "{n}: the menu is open"
                    );
                }
            }
            slot.borrow_mut().take();
        };
        let shot = render_with(&theme, dims, build, act);
        save_shot(name, slug, &shot);
    }
}
