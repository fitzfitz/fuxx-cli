//! Show sessions (M11az): one agent's sessions in place of the Agents page — "‹ Agents" back, by project, newest
//! first; each with a tick (none while open in a tab), its title, date and size, "open in a tab" or "from your
//! setup", and Resume. The foot counts the ticked and deletes them, asking first as Clean does.

use gpui::prelude::FluentBuilder;
use gpui::{ClickEvent, Context, Div, div, prelude::*, px};

use super::super::tidy::{ListRow, list_rows, row_line};
use super::super::{deleting, entries, now};
use super::group::{EMPTY, SessionsGroup, label};
use crate::accounts::{quiet, row_box};
use crate::preferences_plugins::action;
use crate::terminal_view::hsla;
use crate::theme::UiColors;

impl SessionsGroup {
    /// `agent`'s list.
    pub(super) fn list(&self, agent: &str, ui: UiColors, cx: &Context<Self>) -> Div {
        let list = entries(cx);
        let now = now();
        let offset = fuxx_base::clock::utc_offset(now * 1000);
        let groups = list_rows(&list, agent, &self.open_here(cx), &self.sizes, now, offset);
        let rows: Vec<&ListRow> = groups.iter().flat_map(|(_, rows)| rows).collect();
        let total: Option<u64> = rows.iter().map(|r| r.size).sum();
        let mut title = format!("{} · {}", label(agent), row_line(rows.len(), 0));
        if let Some(total) = total.filter(|_| !rows.is_empty()) {
            title = format!("{title} · {}", crate::temp_files::size_label(total));
        }
        let header = div()
            .flex()
            .items_center()
            .gap(px(12.0))
            .mb(px(16.0))
            .child(
                action("‹ Agents".into(), true, "sessions-back".into(), ui)
                    .on_click(cx.listener(|group, _: &ClickEvent, _, cx| group.show(None, cx))),
            )
            .child(div().text_size(px(15.0)).child(title));
        let card = div()
            .flex()
            .flex_col()
            .rounded(px(14.0))
            .border_1()
            .border_color(hsla(ui.card_border))
            .bg(hsla(ui.card))
            .children(self.problem_line(ui))
            .when(rows.is_empty(), |c| {
                c.child(div().px(px(16.0)).py(px(12.0)).child(quiet(EMPTY, ui)))
            })
            .children(groups.iter().map(|(heading, rows)| {
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .px(px(16.0))
                            .pt(px(12.0))
                            .text_size(px(12.0))
                            .text_color(hsla(ui.text_faint))
                            .child(heading.clone()),
                    )
                    .children(rows.iter().map(|row| self.list_row(agent, row, ui, cx)))
            }))
            .child(self.foot(agent, &rows, false, ui, cx));
        div().flex().flex_col().child(header).child(card)
    }

    /// One session: tick, title, date · size, then its marker and Resume.
    fn list_row(&self, agent: &str, row: &ListRow, ui: UiColors, cx: &Context<Self>) -> Div {
        let when = match row.size {
            Some(size) => format!("{} · {}", row.when, crate::temp_files::size_label(size)),
            None => row.when.clone(),
        };
        let words = div()
            .flex_1()
            .min_w(px(200.0))
            .flex()
            .items_center()
            .gap(px(10.0))
            .child(self.tick_box(row, ui, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .child(div().text_size(px(14.0)).child(row.title.clone()))
                    .child(quiet(when, ui)),
            );
        let marker = super::shared::marker(row, "open in a tab");
        let (agent, cwd, session) = (agent.to_string(), row.project.clone(), row.id.clone());
        let buttons = div()
            .flex()
            .items_center()
            .gap(px(10.0))
            .children(marker.map(|m| quiet(m, ui)))
            .when(!row.open, |b| {
                b.child(
                    action(
                        "Resume".into(),
                        row.resumable(&deleting(cx)),
                        format!("sessions-resume-{}", row.id).into(),
                        ui,
                    )
                    .on_click(cx.listener(
                        move |group, _: &ClickEvent, window, cx| {
                            group.resume_row(
                                agent.clone(),
                                cwd.clone(),
                                session.clone(),
                                window,
                                cx,
                            )
                        },
                    )),
                )
            });
        row_box(words, buttons)
            .border_t_1()
            .border_color(hsla(ui.divider))
    }
}
