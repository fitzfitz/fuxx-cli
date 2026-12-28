//! The right sidebar's Agents panel header (the redesign, chore 2026-12-21): the followed agent's logo or badge, its
//! name, and how many sessions the switch shows.

use gpui::{App, IntoElement, ParentElement, Styled, div, px};

use crate::agent_sessions::{Scope, header_count};
use crate::workspace::Workspace;
use fuxx_ui::components::panel_kit::{EDGE, SMALL};
use fuxx_ui::theme::UiColors;
use fuxx_ui::theme::hsla;

/// The header's agent mark.
const MARK: f32 = 18.0;

impl Workspace {
    /// The agent's badge, its name, and the count on the right ("4 sessions"; This project "3 in fuxx-cli").
    pub(crate) fn agents_header(&self, ui: UiColors, cx: &App) -> Option<gpui::Div> {
        let (agent, project) = self.agents_followed()?;
        let provider = fuxx_agent::providers::by_name(&agent)?;
        let info = provider.info();
        let scope = self.panels.agents.scope;
        let n = crate::agent_sessions::entries(cx)
            .iter()
            .filter(|e| e.agent == agent && (scope == Scope::All || e.project == project))
            .count();
        let folder = project
            .file_name()
            .map_or(String::new(), |f| f.to_string_lossy().into());
        let mark = info
            .logo
            .and_then(|logo| crate::logos::image(logo, MARK, cx))
            .map(|img| gpui::img(img).size(px(MARK)).into_any_element())
            .unwrap_or_else(|| {
                crate::workspace_agent::agent_badge(info.badge, info.badge_rgb, MARK)
                    .into_any_element()
            });
        Some(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(8.0))
                .px(px(EDGE))
                .pt(px(12.0))
                .pb(px(10.0))
                .child(mark)
                .child(
                    div()
                        .text_size(px(fuxx_ui::components::panel_kit::NAME))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(hsla(ui.text))
                        .child(info.label),
                )
                .child(div().flex_1())
                .child(
                    div()
                        .text_size(px(SMALL))
                        .text_color(hsla(ui.text_dim))
                        .child(header_count(scope, n, &folder)),
                ),
        )
    }
}
