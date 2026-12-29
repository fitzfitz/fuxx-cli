//! A typed result's row and its heading, as the + menu and the New Tab page draw them, each in its own sizes. Must not:
//! light or pick one (each view adds that).

use fuxx_ui::components::pick_rows;
use fuxx_ui::theme::{UiColors, hsla};
use gpui::{App, Div, div, prelude::*, px};

use super::agents::{agent_logo, provider_logo};
use super::model::AgentRow;
use super::results::{Row, RowIcon};

/// The sizes a list of results is drawn in.
pub struct RowLook {
    pub row: f32,
    pub heading: f32,
    pub icon: f32,
    /// Between a row's parts, and at its ends.
    pub gap: f32,
    pub pad: f32,
    pub radius: f32,
    pub text: f32,
    pub meta: f32,
    pub meta_max: f32,
}

pub fn heading(words: &'static str, look: &RowLook, ui: &UiColors) -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .h(px(look.heading))
        .px(px(look.pad))
        .text_size(px(look.meta))
        .text_color(hsla(ui.text_dim))
        .child(words)
}

/// Said when nothing matches `query`.
pub fn no_matches(query: &str, look: &RowLook, ui: &UiColors) -> Div {
    div()
        .px(px(look.pad))
        .py(px(4.0))
        .text_size(px(look.text))
        .text_color(hsla(ui.text_dim))
        .child(format!("No matches for \u{2018}{}\u{2019}", query.trim()))
}

/// `row`, `lit` or not: its icon (an agent's logo, from `agents`), its label with what matched, and what it says of itself.
pub fn row(
    row: &Row,
    lit: bool,
    agents: &[AgentRow],
    look: &RowLook,
    ui: &UiColors,
    cx: &App,
) -> Div {
    let icon = match row.icon {
        RowIcon::Icon(icon) => {
            fuxx_ui::icons::icon(icon, px(look.icon), hsla(ui.text_dim)).into_any_element()
        }
        RowIcon::Agent(p) => match agents.iter().find(|a| a.preset == p) {
            Some(a) => agent_logo(a, look.icon, cx),
            None => div().size(px(look.icon)).into_any_element(),
        },
        RowIcon::Provider(name) => provider_logo(name, look.icon, cx),
        RowIcon::Tab(icon) => crate::tab_bar::tile(icon, ui, cx).into_any_element(),
    };
    let ink = if row.enabled { ui.text } else { ui.text_faint };
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(look.gap))
        .h(px(look.row))
        .px(px(look.pad))
        .rounded(px(look.radius))
        .text_size(px(look.text))
        .when(lit, |r| r.bg(hsla(ui.panel_hover)))
        .child(icon)
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .text_color(hsla(ink))
                .child(pick_rows::highlighted(&row.label, &row.positions)),
        )
        .children(row.meta.clone().map(|meta| {
            div()
                .flex_none()
                .max_w(px(look.meta_max))
                .truncate()
                .text_size(px(look.meta))
                .text_color(hsla(ui.text_faint))
                .child(meta)
        }))
}
