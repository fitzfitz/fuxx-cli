//! The Agents panel's newer scene steps (the redesign, chore 2026-12-21), on `agent_sessions_sidebar.rs`'s Claude tab
//! in fuxx-cli showing TICKED[0]:
//! - `agent-sessions-sidebar-picked`: a row under the pointer and two picked.
//! - `agent-sessions-sidebar-goto`: another tab focused, Go to Tab → that Claude tab; it closed, Go to Tab again → a
//!   resumed tab on TICKED[0].
//! - `agent-sessions-sidebar-classic`: Open in Classic View on SETUP (no tab shows it) → a terminal tab on its resume
//!   command, noted, and SETUP now reads open.
//! - `agent-sessions-sidebar-classic-held`: a `claude --resume` of TICKED[1] in the process list → no terminal, the
//!   panel says another process runs it.

use std::path::Path;

use gpui::{AnyWindowHandle, Entity, VisualTestAppContext};

use super::agent_sessions::{SETUP, TICKED};
use super::settle;
use crate::agent_sessions::SessionsGroup;
use crate::context_menu::MenuAction;
use crate::layout_model::{TabId, TabKind};
use crate::workspace::Workspace;
use crate::workspace_menu::MenuFrom;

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
            (t, ws.model.tab(t).map(|t| t.kind.clone()))
        })
    };
    match what {
        Reach::GoTo => {
            menu(cx, SETUP, MenuAction::ResumeSession);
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
                matches!(kind, Some(TabKind::Agent { conversation: Some(ref c), .. }) if c == TICKED[0]),
                "{n}: gone, it resumes: {kind:?}"
            );
        }
        Reach::Classic => {
            // Twice before the process check answers: one terminal (2026-12-21 review).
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
            let opened = cx.read(|cx| {
                let ws = ws.read(cx);
                let items = ws.sessions.items().iter();
                items
                    .filter(|s| s.preset.as_ref().is_some_and(|p| p.command.contains(SETUP)))
                    .count()
            });
            assert_eq!(opened, 1, "{n}: one classic view, however many asks");
            let (sid, command) = cx.read(|cx| {
                let ws = ws.read(cx);
                let sid = *ws
                    .session_classics
                    .get(SETUP)
                    .expect("the classic view noted");
                let s = ws
                    .sessions
                    .items()
                    .iter()
                    .find(|s| s.id == sid)
                    .expect("it runs");
                let command = s.preset.as_ref().map(|p| p.command.clone());
                (sid, command.unwrap_or_default())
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
            let noted = cx.read(|cx| ws.read(cx).session_classics.contains_key(TICKED[1]));
            assert!(!noted, "{n}: no second one opened");
            let (_, problem) = cx.read(|cx| group.read(cx).shot_pick_and_problem());
            assert_eq!(
                problem.as_deref(),
                Some(crate::workspace_sessions::HELD),
                "{n}"
            );
        }
    }
}
