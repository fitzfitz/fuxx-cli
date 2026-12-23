//! The right sidebar's Agents panel in the workspace (chore 2026-12-19; design
//! `docs/superpowers/specs/2026-12-19-agent-sessions-sidebar-design.md`): its tab shows while the sidebar follows an
//! agent tab whose sessions fuxx records (`agents_followed`); the panel is a `SessionsGroup` pointed at that tab's
//! agent and folder from `follow_terminal` (`sync_agent_sessions`, never while drawing), under a Project / All switch
//! saved in `sessions.json`. The list, its rows and its foot are `agent_sessions`'.

use std::path::PathBuf;

use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, ClickEvent, Context, InteractiveElement, div, prelude::*, px};

use crate::agent_sessions::{Scope, SessionsGroup, Side, records_sessions};
use crate::layout_model::TabKind;
use crate::right_sidebar::{EDGE, Panel, SMALL};
use crate::terminal_view::hsla;
use crate::theme::UiColors;
use crate::workspace::Workspace;

/// The Project / All switch's segments: height, corners, padding.
const SCOPE_HEIGHT: f32 = 24.0;
const SCOPE_RADIUS: f32 = 7.0;
const SCOPE_PAD: f32 = 10.0;

/// The agent and folder an agent tab of `kind` lists in the Agents panel: the agent's plain name, as the record keeps
/// it (a Native tab's id, `codex+native`, names its protocol too); none for a terminal, a browser or file tab, or an
/// agent whose sessions fuxx doesn't record (agy, added agents).
pub(crate) fn agent_sessions_of(kind: &TabKind) -> Option<(String, PathBuf)> {
    match kind {
        TabKind::Agent { provider, cwd, .. } if records_sessions(provider) => {
            let name = fuxx_agent::providers::by_name(provider)?.info().name;
            Some((name.to_string(), cwd.clone()))
        }
        _ => None,
    }
}

/// Whether the Agents list is worth making: only once its panel shows, so an agent tab with the sidebar closed or on
/// another panel measures nothing.
pub(crate) fn agents_group_wanted(panel: Panel, hidden: bool) -> bool {
    panel == Panel::Agents && !hidden
}

impl Workspace {
    /// Whether the sidebar follows an agent tab whose sessions are recorded (the strip's Agents tab), without copying
    /// its name and folder: asked a few times a frame.
    pub(crate) fn agents_shown(&self) -> bool {
        self.right_sidebar
            .followed_agent
            .and_then(|tab| self.model.tab(tab))
            .is_some_and(|t| matches!(&t.kind, TabKind::Agent { provider, .. } if records_sessions(provider)))
    }

    /// The followed agent tab's agent and folder, while that tab is still there and its sessions are recorded: the
    /// strip shows the Agents tab only then.
    pub(crate) fn agents_followed(&self) -> Option<(String, PathBuf)> {
        let tab = self.right_sidebar.followed_agent?;
        agent_sessions_of(&self.model.tab(tab)?.kind)
    }

    /// Points the panel's group at the followed agent tab (made the first time its panel shows).
    pub(crate) fn sync_agent_sessions(&mut self, cx: &mut Context<Self>) {
        let wanted = agents_group_wanted(self.right_sidebar.panel, self.right_sidebar.hidden);
        if self.right_sidebar.agents.is_none() && !wanted {
            return;
        }
        let Some((agent, project)) = self.agents_followed() else {
            return;
        };
        let side = Side {
            agent,
            project,
            scope: self.right_sidebar.agents_scope,
        };
        let workspace = cx.entity().downgrade();
        let group = self
            .right_sidebar
            .agents
            .get_or_insert_with(|| cx.new(|cx| SessionsGroup::new(workspace, cx)))
            .clone();
        group.update(cx, |g, cx| g.set_side(side, cx));
    }

    /// A session's row right-clicked at window point `at`: its menu for `case`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn open_session_menu(
        &mut self,
        agent: String,
        project: PathBuf,
        id: String,
        case: crate::context_menu::SessionCase,
        at: gpui::Point<gpui::Pixels>,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        let from = crate::workspace_menu::MenuFrom::AgentSession { agent, project, id };
        let entries = crate::context_menu::session_menu(case);
        self.open_context_menu(from, entries, at, window, cx);
    }

    /// Runs `f` on the Agents panel's sessions, outside this update (they read this workspace's open sessions).
    pub(crate) fn with_agent_sessions(
        &self,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut SessionsGroup, &mut Context<SessionsGroup>) + 'static,
    ) {
        if let Some(group) = self.right_sidebar.agents.clone() {
            cx.defer(move |cx| group.update(cx, f));
        }
    }

    /// Project or All chosen: saved, and the panel lists it.
    pub(crate) fn set_agents_scope(&mut self, scope: Scope, cx: &mut Context<Self>) {
        if self.right_sidebar.agents_scope == scope {
            return;
        }
        self.right_sidebar.agents_scope = scope;
        self.save();
        self.sync_agent_sessions(cx);
        cx.notify();
    }

    /// The Agents panel: the Project / All switch, then the sessions.
    pub(crate) fn render_agents_panel(&self, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        let chosen = self.right_sidebar.agents_scope;
        let switch = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(2.0))
            .px(px(EDGE))
            .py(px(8.0))
            .children(Scope::ALL.into_iter().map(|scope| {
                let on = scope == chosen;
                div()
                    .id(match scope {
                        Scope::Project => "agents-scope-project",
                        Scope::All => "agents-scope-all",
                    })
                    .flex()
                    .items_center()
                    .h(px(SCOPE_HEIGHT))
                    .px(px(SCOPE_PAD))
                    .rounded(px(SCOPE_RADIUS))
                    .text_size(px(SMALL))
                    .text_color(hsla(if on { ui.text } else { ui.text_dim }))
                    .when(on, |s| s.bg(hsla(ui.side_tab_selected)))
                    .when(!on, |s| {
                        s.cursor_pointer()
                            .hover(move |s| s.bg(hsla(ui.side_tab_hover)).text_color(hsla(ui.text)))
                    })
                    .child(scope.label())
                    .on_click(
                        cx.listener(move |w, _: &ClickEvent, _, cx| w.set_agents_scope(scope, cx)),
                    )
            }));
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.0))
            .child(switch)
            .children(self.right_sidebar.agents.clone())
            .into_any_element()
    }
}
