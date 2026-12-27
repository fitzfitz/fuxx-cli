//! The Agents panel's foot, its Delete question and its empty look (the redesign, chore 2026-12-21; spec
//! `docs/superpowers/specs/2026-12-21-agents-panel-redesign-design.md`): with a pick, "<n> selected · <size>", Clear and
//! Delete…; else "<size> on disk" and Clean up… (This project's folder only, All projects' every one); a question
//! below the list once asked; and, with nothing listed, the Users icon over two lines.

use gpui::prelude::FluentBuilder;
use gpui::{
    ClickEvent, Context, Div, InteractiveElement, SharedString, Stateful, div, prelude::*, px,
};

use super::super::side::{Side, ask_lines, clean_ids, disk_text, empty_words};
use super::super::tidy::{ListRow, foot_text};
use super::super::{Scope, Why};
use super::group::{Ask, SessionsGroup, label};
use fuxx_ui::components::panel_kit::{EDGE, NAME, SMALL};
use fuxx_ui::icons::{Icon, icon};
use fuxx_ui::theme::UiColors;
use fuxx_ui::theme::hsla;

/// The foot's buttons: their height and padding.
const BUTTON_HEIGHT: f32 = 26.0;
const BUTTON_PAD: f32 = 11.0;
/// The empty look's icon square.
const EMPTY_MARK: f32 = 38.0;

/// A foot button: `quiet` has no fill (Clean up…, Clear, Cancel); `danger` the danger fill (the question's Delete).
fn button(id: &str, label: String, look: Look, enabled: bool, ui: UiColors) -> Stateful<Div> {
    let (fill, ink) = match look {
        Look::Quiet => (None, ui.text_dim),
        Look::Plain => (Some(ui.row_active), ui.text),
        Look::Danger => (Some(ui.menu_danger), ui.on_accent),
    };
    div()
        .id(SharedString::from(id.to_string()))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.0))
        .h(px(BUTTON_HEIGHT))
        .px(px(BUTTON_PAD))
        .rounded(px(6.0))
        .text_size(px(SMALL))
        .when_some(fill, |b, f| b.bg(hsla(f)))
        .text_color(hsla(if enabled { ink } else { ui.text_faint }))
        .when(enabled, |b| {
            b.cursor_pointer()
                .hover(move |s| s.bg(hsla(ui.side_tab_hover)).text_color(hsla(ui.text)))
        })
        .child(label)
}

#[derive(Clone, Copy)]
enum Look {
    Quiet,
    Plain,
    Danger,
}

impl SessionsGroup {
    /// The foot for `side` over the shown `rows`: the question once asked, else the pick's bar, else the size and Clean up….
    pub(super) fn side_foot(
        &self,
        side: &Side,
        rows: &[&ListRow],
        ui: UiColors,
        cx: &Context<Self>,
    ) -> Div {
        let bar = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .px(px(EDGE))
            .py(px(10.0))
            .border_t_1()
            .border_color(hsla(ui.divider));
        if let Some(ask) = self.asking.as_ref() {
            return self.side_question(ask, ui, cx);
        }
        let idle = self.busy.is_none();
        let picked: Vec<&&ListRow> = rows
            .iter()
            .filter(|r| self.ticked.contains(&r.id))
            .collect();
        if !picked.is_empty() {
            let size: Option<u64> = picked.iter().map(|r| r.size).sum();
            return bar
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .truncate()
                        .text_size(px(SMALL))
                        .child(foot_text(picked.len(), size)),
                )
                .child(
                    button("sessions-side-clear", "Clear".into(), Look::Quiet, true, ui)
                        .on_click(cx.listener(|g, _: &ClickEvent, _, cx| g.clear_pick(cx))),
                )
                .child(
                    button(
                        "sessions-side-delete",
                        "Delete\u{2026}".into(),
                        Look::Plain,
                        idle,
                        ui,
                    )
                    .on_click(cx.listener(|g, _: &ClickEvent, _, cx| g.ask_picked(cx))),
                );
        }
        let agent = side.agent.clone();
        let only = (side.scope == Scope::Project).then(|| clean_ids(rows));
        let cleaning = self.busy.as_deref() == Some(side.agent.as_str());
        bar.child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .text_size(px(SMALL))
                .text_color(hsla(ui.text_dim))
                .children(disk_text(rows)),
        )
        .child(
            button(
                "sessions-side-clean",
                if cleaning {
                    "Cleaning\u{2026}"
                } else {
                    "Clean up\u{2026}"
                }
                .into(),
                Look::Quiet,
                idle,
                ui,
            )
            .on_click(cx.listener(move |g, _: &ClickEvent, _, cx| {
                g.ask(Why::Clean, agent.clone(), only.clone(), cx)
            })),
        )
    }

    /// The question below the list: its two lines, then Cancel and Delete (danger) on the right.
    fn side_question(&self, ask: &Ask, ui: UiColors, cx: &Context<Self>) -> Div {
        let (first, then) = ask_lines(ask.ids.len(), ask.size);
        let key = ask.agent.clone();
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .px(px(EDGE))
            .py(px(12.0))
            .border_t_1()
            .border_color(hsla(ui.divider))
            .bg(hsla(ui.card))
            .child(div().text_size(px(NAME)).child(first))
            .child(
                div()
                    .text_size(px(SMALL))
                    .text_color(hsla(ui.text_dim))
                    .child(then),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(6.0))
                    .child(
                        button(
                            &format!("sessions-no-{key}"),
                            "Cancel".into(),
                            Look::Quiet,
                            true,
                            ui,
                        )
                        .on_click(cx.listener(|g, _: &ClickEvent, _, cx| g.cancel_ask(cx))),
                    )
                    .child(
                        button(
                            &format!("sessions-yes-{key}"),
                            "Delete".into(),
                            Look::Danger,
                            true,
                            ui,
                        )
                        .on_click(cx.listener(|g, _: &ClickEvent, _, cx| g.confirm(cx))),
                    ),
            )
    }

    /// Nothing listed for `side`: the Users icon in a rounded square, the title, the line — centred.
    pub(super) fn side_empty(&self, side: &Side, ui: UiColors) -> Div {
        let (title, line) = empty_words(label(&side.agent), side.scope);
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(8.0))
            .px(px(28.0))
            .pt(px(48.0))
            .text_center()
            .child(
                div()
                    .size(px(EMPTY_MARK))
                    .rounded(px(10.0))
                    .bg(hsla(ui.row_active))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(Icon::Users, px(19.0), hsla(ui.text_dim))),
            )
            .child(div().text_size(px(NAME)).child(title))
            .child(
                div()
                    .text_size(px(SMALL))
                    .text_color(hsla(ui.text_dim))
                    .child(line),
            )
    }
}
