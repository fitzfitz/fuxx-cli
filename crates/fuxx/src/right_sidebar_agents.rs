//! The right sidebar's Agents panel in the workspace (chore 2026-12-19; design
//! `docs/superpowers/specs/2026-12-19-agent-sessions-sidebar-design.md`): its tab shows while the sidebar follows an
//! agent tab whose sessions fuxx records (`agents_followed`); the panel is a `SessionsGroup` pointed at that tab's
//! agent and folder from `follow_terminal` (`sync_agent_sessions`, never while drawing), under a Project / All switch
//! saved in `sessions.json`. The list, its rows and its foot are `agent_sessions`'.

use std::path::PathBuf;

use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, ClickEvent, Context, Entity, InteractiveElement, div, prelude::*, px};

use crate::agent_sessions::{Scope, SessionsGroup, Side, records_sessions};
use crate::panel_kit::{EDGE, SMALL};
use crate::workspace::Workspace;
use crate::workspace_panels::Panels;
use fuxx_ui::icons::Icon;
use fuxx_ui::theme::UiColors;
use fuxx_ui::theme::hsla;
use fuxx_workspace::panel::PanelKind;
use fuxx_workspace::tab::TabData;

/// The Project / All switch's segments: height, corners, padding.
const SCOPE_HEIGHT: f32 = 24.0;
const SCOPE_RADIUS: f32 = 7.0;

/// How the sessions file names it (`right_sidebar_panel`).
pub(crate) const KEY: &str = "agents";

/// The panel, as the right sidebar lists it.
pub(crate) fn panel() -> PanelKind<Workspace> {
    PanelKind::<Workspace>::new(KEY, "Agents", Icon::Users, |w, room, _, cx| {
        w.render_agents_panel(room.ui, cx)
    })
    .shown_when(Workspace::agents_shown)
    .goes_stale(|w| go_stale(&mut w.panels))
    .follows(Workspace::sync_agent_sessions)
}

/// Files stands in while no agent tab is followed: it refreshes at once (its own refresh does nothing unless it shows).
pub(crate) fn go_stale(panels: &mut Panels) {
    panels.files.go_stale();
}

/// What the panel keeps: the followed agent tab's sessions, made the first time it shows, and the Project / All choice
/// (saved).
pub(crate) struct AgentsPanel {
    pub(crate) group: Option<Entity<SessionsGroup>>,
    pub(crate) scope: Scope,
}

impl AgentsPanel {
    pub(crate) fn new() -> Self {
        Self {
            group: None,
            scope: Scope::Project,
        }
    }
}

/// The agent and folder an agent tab with `data` lists in the Agents panel: the agent's plain name, as the record keeps
/// it (a Native tab's id, `codex+native`, names its protocol too); none for a terminal, a browser or file tab, or an
/// agent whose sessions fuxx doesn't record (agy, added agents).
pub(crate) fn agent_sessions_of(data: &dyn TabData) -> Option<(String, PathBuf)> {
    let agent =
        crate::agent_tab::tab_item::agent_of(data).filter(|a| records_sessions(&a.provider))?;
    let name = fuxx_agent::providers::by_name(&agent.provider)?.info().name;
    Some((name.to_string(), agent.cwd.clone()))
}

/// Whether the Agents list is worth making: only once its panel shows, so an agent tab with the sidebar closed or on
/// another panel measures nothing.
pub(crate) fn agents_group_wanted(chosen: &str, hidden: bool) -> bool {
    chosen == KEY && !hidden
}

impl Workspace {
    /// Whether the sidebar follows an agent tab whose sessions are recorded (the strip's Agents tab), without copying
    /// its name and folder: asked a few times a frame.
    pub(crate) fn agents_shown(&self) -> bool {
        self.right_sidebar
            .followed_agent
            .and_then(|tab| self.model.tab(tab))
            .and_then(|t| crate::agent_tab::tab_item::agent_of(t.data.as_ref()))
            .is_some_and(|a| records_sessions(&a.provider))
    }

    /// The followed agent tab's agent and folder, while that tab is still there and its sessions are recorded: the
    /// strip shows the Agents tab only then.
    pub(crate) fn agents_followed(&self) -> Option<(String, PathBuf)> {
        let tab = self.right_sidebar.followed_agent?;
        agent_sessions_of(self.model.tab(tab)?.data.as_ref())
    }

    /// Points the panel's group at the followed agent tab (made the first time its panel shows).
    pub(crate) fn sync_agent_sessions(&mut self, cx: &mut Context<Self>) {
        let wanted = agents_group_wanted(self.right_sidebar.panel, self.right_sidebar.hidden);
        if self.panels.agents.group.is_none() && !wanted {
            return;
        }
        let Some((agent, project)) = self.agents_followed() else {
            return;
        };
        let side = Side {
            agent,
            project,
            scope: self.panels.agents.scope,
        };
        let workspace = cx.entity().downgrade();
        let group = self
            .panels
            .agents
            .group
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

    /// Project or All chosen: saved, and the panel lists it.
    pub(crate) fn set_agents_scope(&mut self, scope: Scope, cx: &mut Context<Self>) {
        if self.panels.agents.scope == scope {
            return;
        }
        self.panels.agents.scope = scope;
        self.save();
        self.sync_agent_sessions(cx);
        cx.notify();
    }

    /// The Agents panel: the agent's badge, name and count, the This project / All projects switch, then the sessions.
    fn render_agents_panel(&self, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        let chosen = self.panels.agents.scope;
        let switch = div()
            .mx(px(EDGE))
            .mb(px(8.0))
            .p(px(2.0))
            .flex()
            .flex_none()
            .rounded(px(SCOPE_RADIUS))
            .bg(hsla(ui.side_tab_hover))
            .children(Scope::ALL.into_iter().map(|scope| {
                let on = scope == chosen;
                div()
                    .id(match scope {
                        Scope::Project => "agents-scope-project",
                        Scope::All => "agents-scope-all",
                    })
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(px(SCOPE_HEIGHT))
                    .rounded(px(SCOPE_RADIUS - 2.0))
                    .text_size(px(SMALL))
                    .text_color(hsla(if on { ui.text } else { ui.text_dim }))
                    .when(on, |s| s.bg(hsla(ui.side_tab_selected)))
                    .when(!on, |s| {
                        s.cursor_pointer()
                            .hover(move |s| s.text_color(hsla(ui.text)))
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
            .children(self.agents_header(ui, cx))
            .child(switch)
            .children(self.panels.agents.group.clone())
            .into_any_element()
    }
}
