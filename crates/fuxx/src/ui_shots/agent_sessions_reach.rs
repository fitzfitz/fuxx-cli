//! The Agents panel's newer scene steps (the redesign, chore 2026-12-21), on `agent_sessions_sidebar.rs`'s Claude tab
//! in fuxx-cli showing TICKED[0]:
//! - `agent-sessions-sidebar-picked`: a row under the pointer and two picked.
//! - `agent-sessions-sidebar-goto`: another tab focused, Go to Tab → that Claude tab; it closed, Go to Tab again → a
//!   resumed tab on TICKED[0].
//! - `agent-sessions-sidebar-classic`: Open in Classic View on SETUP (no tab shows it) → a terminal tab on its resume
//!   command, noted, and SETUP now reads open.
//! - `agent-sessions-sidebar-menu-open`: right-click on TICKED[0], open in the tab: Go to Tab, Open in Classic View,
//!   Delete… (off).
//! - `agent-sessions-sidebar-classic-held`: a `claude --resume` of TICKED[1] in the process list → no terminal, the
//!   panel says Claude already runs it in another terminal.

use std::path::Path;

use gpui::{AnyWindowHandle, Entity, VisualTestAppContext};

use super::agent_sessions::{SETUP, TICKED};
use super::settle;
use crate::agent_sessions::SessionsGroup;
use crate::context_menu::MenuAction;
use crate::workspace::Workspace;
use crate::workspace_menu::MenuFrom;
use fuxx_workspace::model::TabId;

/// `agent-sessions-sidebar-picked`: fuxx-landing's fold open, SETUP's row under the pointer, both TICKED picked.
pub(super) fn picked(
    cx: &mut VisualTestAppContext,
    window: AnyWindowHandle,
    group: &Entity<SessionsGroup>,
    root: &Path,
    n: &str,
) {
    let landing = root.join("code/fuxx-landing");
    cx.update(|cx| {
        group.update(cx, |g, cx| {
            g.shot_open_fold(&landing, cx);
            g.shot_hover_and_pick(Some(SETUP), &TICKED, cx);
        })
    });
    settle(cx, window);
    let picked = cx.read(|cx| group.read(cx).shot_pick_and_problem().0);
    assert_eq!(picked, 2, "{n}: two picked");
}

/// Which reach a scene shows.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Reach {
    GoTo,
    Classic,
    Held,
    MenuOpen,
}

/// Runs `what` on the workspace `ws` whose Claude tab `tab` shows TICKED[0] (sessions in `root`), checking as it goes.
#[allow(clippy::too_many_arguments)]
pub(super) fn reach(
    what: Reach,
    cx: &mut VisualTestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
    group: &Entity<SessionsGroup>,
    tab: TabId,
    root: &Path,
    n: &str,
) {
    let project = root.join("code/fuxx-cli");
    let menu = |cx: &mut VisualTestAppContext, id: &str, action: MenuAction| {
        let from = MenuFrom::AgentSession {
            agent: "claude".into(),
            project: project.clone(),
            id: id.into(),
        };
        cx.update_window(window, |_, window, cx| {
            ws.update(cx, |ws, cx| ws.run_menu_action(from, action, window, cx))
        })
        .expect("the window");
        settle(cx, window);
    };
    let focused = |cx: &mut VisualTestAppContext| {
        cx.read(|cx| {
            let ws = ws.read(cx);
            let t = ws.model.focused_tab().expect("a focused tab");
            (t, ws.model.tab(t).map(|t| t.data.clone_box()))
        })
    };
    match what {
        Reach::GoTo => {
            // Picked, then opened: the pick drops it at the next draw (2026-12-21 review).
            cx.update(|cx| group.update(cx, |g, cx| g.shot_hover_and_pick(None, &[SETUP], cx)));
            menu(cx, SETUP, MenuAction::ResumeSession);
            let picked = cx.read(|cx| group.read(cx).shot_pick_and_problem().0);
            assert_eq!(picked, 0, "{n}: an open session isn't picked");
            assert_ne!(focused(cx).0, tab, "{n}: another tab has the focus");
            menu(cx, TICKED[0], MenuAction::GoToSession);
            assert_eq!(focused(cx).0, tab, "{n}: Go to Tab shows the tab on it");
            cx.update_window(window, |_, window, cx| {
                ws.update(cx, |ws, cx| ws.close_tab(tab, window, cx))
            })
            .expect("the window");
            settle(cx, window);
            menu(cx, TICKED[0], MenuAction::GoToSession);
            let (now, kind) = focused(cx);
            assert_ne!(now, tab, "{n}: the closed tab isn't back");
            assert!(
                kind.as_ref()
                    .and_then(|d| crate::agent_tab::tab_item::agent_of(d.as_ref()))
                    .and_then(|a| a.conversation.as_deref())
                    == Some(TICKED[0]),
                "{n}: gone, it resumes: {kind:?}"
            );
        }
        Reach::Classic => {
            // Asked twice before the process check answers: one terminal (2026-12-21 review).
            let twice = |cx: &mut VisualTestAppContext| {
                let from = MenuFrom::AgentSession {
                    agent: "claude".into(),
                    project: project.clone(),
                    id: SETUP.into(),
                };
                cx.update_window(window, |_, window, cx| {
                    ws.update(cx, |ws, cx| {
                        ws.run_menu_action(from.clone(), MenuAction::ClassicSession, window, cx);
                        ws.run_menu_action(from, MenuAction::ClassicSession, window, cx);
                    })
                })
                .expect("the window");
                settle(cx, window);
                cx.read(|cx| {
                    let ws = ws.read(cx);
                    let items = ws.sessions.items().iter();
                    items
                        .filter(|s| s.preset.as_ref().is_some_and(|p| p.command.contains(SETUP)))
                        .count()
                })
            };
            let problem = |cx: &mut VisualTestAppContext| {
                cx.read(|cx| group.read(cx).shot_pick_and_problem().1)
            };
            // Refused (the background service starting): the panel says so.
            let service = |cx: &mut VisualTestAppContext, to| {
                cx.update(|cx| ws.update(cx, |ws, _| std::mem::replace(&mut ws.service.link, to)))
            };
            let was = service(cx, crate::workspace_daemon::Service::Starting);
            assert_eq!(twice(cx), 0, "{n}: refused, none");
            let words = crate::workspace_sessions::NOT_OPENED;
            assert_eq!(problem(cx).as_deref(), Some(words), "{n}: refused, said");
            service(cx, was);
            assert_eq!(twice(cx), 1, "{n}: one classic view, however many asks");
            assert_eq!(problem(cx), None, "{n}: the next ask clears the line");
            let noted =
                |cx: &mut VisualTestAppContext| cx.read(|cx| session_classic(ws.read(cx), SETUP));
            // Closed: forgotten at once; asked again, a new one.
            let first = noted(cx).expect("the classic view noted");
            cx.update_window(window, |_, window, cx| {
                ws.update(cx, |ws, cx| {
                    let index = ws.index_of(first).expect("it runs");
                    ws.close_at(index, window, cx)
                })
            })
            .expect("the window");
            settle(cx, window);
            assert_eq!(noted(cx), None, "{n}: its terminal closed, forgotten");
            assert_eq!(twice(cx), 1, "{n}: asked again, a new one");
            let sid = noted(cx).expect("the classic view noted");
            let command = cx.read(|cx| {
                let ws = ws.read(cx);
                let s = ws.sessions.items().iter().find(|s| s.id == sid);
                s.and_then(|s| s.preset.as_ref().map(|p| p.command.clone()))
                    .unwrap_or_default()
            });
            assert!(
                command.contains("--resume") && command.contains(SETUP),
                "{n}: {command}"
            );
            let open = cx.read(|cx| group.read(cx).open_here(cx));
            assert!(
                open.contains(SETUP),
                "{n}: its classic view counts as open (s{sid})"
            );
        }
        Reach::MenuOpen => {
            // The open session's own menu, its case as its row asks for it (2026-12-21 review).
            let case = cx.read(|cx| {
                let g = group.read(cx);
                let open = g.open_here(cx).contains(TICKED[0]);
                let (picked, _) = g.shot_pick_and_problem();
                crate::agent_sessions::menu_case(open, false, picked)
            });
            assert_eq!(
                case,
                crate::context_menu::SessionCase::Open,
                "{n}: the tab shows it"
            );
            cx.update_window(window, |_, window, cx| {
                ws.update(cx, |ws, cx| {
                    let at = gpui::point(gpui::px(1180.0), gpui::px(170.0));
                    let (agent, id) = ("claude".into(), TICKED[0].into());
                    ws.open_session_menu(agent, project.clone(), id, case, at, window, cx)
                })
            })
            .expect("the window");
            settle(cx, window);
            let first = cx.read(|cx| {
                let menu = ws
                    .read(cx)
                    .overlay
                    .get::<crate::workspace_menu::OpenMenu>()
                    .map(|m| m.entries.clone());
                match menu.unwrap_or_default().first() {
                    Some(crate::context_menu::Entry::Item(item)) => item.label.clone(),
                    _ => String::new(),
                }
            });
            assert_eq!(first, "Go to Tab", "{n}: the open case's menu");
        }
        Reach::Held => {
            let held = fuxx_term::procs::Proc {
                pid: 4242,
                ppid: 1,
                pgid: 4242,
                tpgid: 0,
                stat: "S".into(),
                args: format!("claude --resume {}", TICKED[1]),
            };
            cx.update(|cx| ws.update(cx, |ws, _| ws.shot_ps = Some(Some(vec![held]))));
            menu(cx, TICKED[1], MenuAction::ClassicSession);
            settle(cx, window);
            let noted = cx.read(|cx| session_classic(ws.read(cx), TICKED[1]).is_some());
            assert!(!noted, "{n}: no second one opened");
            let (_, problem) = cx.read(|cx| group.read(cx).shot_pick_and_problem());
            let held = crate::workspace_agent::Holder::Held;
            let words = crate::workspace_sessions::classic_refused("Claude", &held, None);
            assert_eq!(problem, Some(words), "{n}: outside fuxx, another terminal");
        }
    }
}

/// The terminal of session `id`'s classic view from the panel.
fn session_classic(ws: &Workspace, id: &str) -> Option<u64> {
    let mut all = ws.agents.session_classics();
    all.find(|(of, _)| *of == id).map(|(_, terminal)| terminal)
}
