//! What Settings' Show sessions and the right sidebar's Agents panel draw alike (chore 2026-12-19): a session's tick,
//! its marker, and the foot — what's ticked with Delete (and Clean in the sidebar), or the open question.

use std::path::PathBuf;

use gpui::prelude::FluentBuilder;
use gpui::{
    ClickEvent, Context, Div, InteractiveElement, MouseButton, SharedString, Stateful, Window, div,
    prelude::*, px,
};

use super::super::Why;
use super::super::tidy::{ListRow, foot_text};
use super::group::SessionsGroup;
use crate::accounts::quiet;
use crate::icons::{Icon, icon};
use crate::preferences_plugins::action;
use crate::terminal_view::hsla;
use crate::theme::UiColors;

/// A session's marker: `open` (the words differ: "open in a tab" in Settings) or "from your setup".
pub(super) fn marker(row: &ListRow, open: &'static str) -> Option<&'static str> {
    if row.open {
        Some(open)
    } else if row.from_setup {
        Some("from your setup")
    } else {
        None
    }
}

impl SessionsGroup {
    /// Resumes session `id` of `agent` (in folder `project`) in a new tab, outside this update — not while it is being
    /// deleted (`Workspace::resume_session` checks). Settings' Resume and the sidebar row's click.
    pub(super) fn resume_row(
        &self,
        agent: String,
        project: PathBuf,
        id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let workspace = self.workspace.clone();
        window.defer(cx, move |window, cx| {
            let _ = workspace.update(cx, |w, cx| {
                w.resume_session(&agent, project, id, window, cx)
            });
        });
    }

    /// A session's tick (hidden while open in a tab). Its press is its own: the row under it never takes it.
    pub(super) fn tick_box(
        &self,
        row: &ListRow,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let ticked = self.ticked.contains(&row.id);
        let id = row.id.clone();
        div()
            .id(SharedString::from(format!("sessions-tick-{}", row.id)))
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
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |group, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                if !group.ticked.remove(&id) {
                    group.ticked.insert(id.clone());
                }
                group.asking = None;
                cx.notify();
            }))
    }

    /// "{n} selected · {size}" and Delete (and Clean for `agent` with `clean`), or the open question: a Delete's, or
    /// with `clean` a Clean's too.
    pub(super) fn foot(
        &self,
        agent: &str,
        rows: &[&ListRow],
        clean: bool,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> Div {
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
        let asked = |a: &&super::group::Ask| a.why == Why::Ticked || (clean && a.why == Why::Clean);
        if let Some(ask) = self.asking.as_ref().filter(asked) {
            // The sidebar's: the bar's width, so a narrow panel wraps the words and buttons instead of pushing them
            // out; Settings' stays at the bar's right.
            let question = self.question(ask, ui, cx);
            return bar.child(if clean { question.w_full() } else { question });
        }
        let ids: Vec<String> = picked.iter().map(|r| r.id.clone()).collect();
        let (delete_agent, clean_agent) = (agent.to_string(), agent.to_string());
        let busy = self.busy.as_deref() == Some(agent);
        bar.child(quiet(foot_text(picked.len(), size), ui))
            .child(
                action(
                    "Delete".into(),
                    !ids.is_empty() && self.busy.is_none(),
                    "sessions-delete".into(),
                    ui,
                )
                .on_click(cx.listener(move |group, _: &ClickEvent, _, cx| {
                    if !ids.is_empty() {
                        group.ask(Why::Ticked, delete_agent.clone(), Some(ids.clone()), cx)
                    }
                })),
            )
            .when(clean, |bar| {
                bar.child(
                    action(
                        if busy { "Cleaning…" } else { "Clean" }.into(),
                        self.busy.is_none(),
                        "sessions-side-clean".into(),
                        ui,
                    )
                    .on_click(cx.listener(
                        move |group, _: &ClickEvent, _, cx| {
                            group.ask(Why::Clean, clean_agent.clone(), None, cx)
                        },
                    )),
                )
            })
    }
}
