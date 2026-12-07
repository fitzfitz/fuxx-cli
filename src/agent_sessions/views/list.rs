//! Show sessions (M11az): one agent's sessions in place of the Agents page — "‹ Agents" back, by project, newest
//! first; each with a tick (none while open in a tab), its title, date and size, "open in a tab" or "from your
//! setup", and Resume. The foot counts the ticked and deletes them, asking first as Clean does.

use gpui::prelude::FluentBuilder;
use gpui::{ClickEvent, Context, Div, InteractiveElement, div, prelude::*, px};

use super::super::tidy::{ListRow, foot_text, list_rows, row_line};
use super::super::{Why, entries, now, open_ids};
use super::group::{EMPTY, SessionsGroup, label};
use crate::accounts::{quiet, row_box};
use crate::icons::{Icon, icon};
use crate::preferences_plugins::action;
use crate::terminal_view::hsla;
use crate::theme::UiColors;

impl SessionsGroup {
    /// `agent`'s list.
    pub(super) fn list(&self, agent: &str, ui: UiColors, cx: &Context<Self>) -> Div {
        let list = entries(cx);
        let now = now();
        let offset = crate::cli::local_utc_offset(now * 1000);
        let groups = list_rows(&list, agent, &open_ids(cx), &self.sizes, now, offset);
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
            .child(self.foot(agent, &rows, ui, cx));
        div().flex().flex_col().child(header).child(card)
    }

    /// One session: tick, title, date · size, then its marker and Resume.
    fn list_row(&self, agent: &str, row: &ListRow, ui: UiColors, cx: &Context<Self>) -> Div {
        let ticked = self.ticked.contains(&row.id);
        let id = row.id.clone();
        let tick = div()
            .id(gpui::SharedString::from(format!(
                "sessions-tick-{}",
                row.id
            )))
            .flex_none()
            .size(px(16.0))
            .rounded(px(4.0))
            .border_1()
            .border_color(hsla(if ticked { ui.accent } else { ui.card_border }))
            .flex()
            .items_center()
            .justify_center()
            .when(ticked, |t| {
                t.child(icon(Icon::Check, px(12.0), hsla(ui.accent)))
            })
            .when(!row.tickable(), |t| t.invisible())
            .on_click(cx.listener(move |group, _: &ClickEvent, _, cx| {
                if !group.ticked.remove(&id) {
                    group.ticked.insert(id.clone());
                }
                group.asking = None;
                cx.notify();
            }));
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
            .child(tick)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .child(div().text_size(px(14.0)).child(row.title.clone()))
                    .child(quiet(when, ui)),
            );
        let marker = if row.open {
            Some("open in a tab")
        } else if row.from_setup {
            Some("from your setup")
        } else {
            None
        };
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
                        row.resumable(&self.deleting),
                        format!("sessions-resume-{}", row.id).into(),
                        ui,
                    )
                    .on_click(cx.listener(
                        move |group, _: &ClickEvent, window, cx| {
                            // Its delete is running: a tab on it would find it gone.
                            if group.deleting.contains(&session) {
                                return;
                            }
                            let (agent, cwd, id) = (agent.clone(), cwd.clone(), session.clone());
                            let workspace = group.workspace.clone();
                            window.defer(cx, move |window, cx| {
                                let _ = workspace.update(cx, |w, cx| {
                                    w.resume_session(&agent, cwd, id, window, cx)
                                });
                            });
                        },
                    )),
                )
            });
        row_box(words, buttons)
            .border_t_1()
            .border_color(hsla(ui.divider))
    }

    /// "{n} selected · {size}" and Delete — or its question.
    fn foot(&self, agent: &str, rows: &[&ListRow], ui: UiColors, cx: &Context<Self>) -> Div {
        let picked: Vec<&&ListRow> = rows
            .iter()
            .filter(|r| self.ticked.contains(&r.id))
            .collect();
        let size: Option<u64> = picked.iter().map(|r| r.size).sum();
        let bar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_end()
            .gap(px(10.0))
            .px(px(16.0))
            .py(px(10.0))
            .border_t_1()
            .border_color(hsla(ui.divider));
        if let Some(ask) = self.asking.as_ref().filter(|a| a.why == Why::Ticked) {
            return bar.child(self.question(ask, ui, cx));
        }
        let ids: Vec<String> = picked.iter().map(|r| r.id.clone()).collect();
        let agent = agent.to_string();
        bar.child(quiet(foot_text(picked.len(), size), ui)).child(
            action(
                "Delete".into(),
                !ids.is_empty() && self.busy.is_none(),
                "sessions-delete".into(),
                ui,
            )
            .on_click(cx.listener(move |group, _: &ClickEvent, _, cx| {
                if !ids.is_empty() {
                    group.ask(Why::Ticked, agent.clone(), Some(ids.clone()), cx)
                }
            })),
        )
    }
}
