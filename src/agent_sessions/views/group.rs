//! Settings → Agents' "Sessions fuxx started" (M11az): a row per agent with its sessions' count, how many are open,
//! their size, and Clean — which asks first, saying how many and how much. Measuring, the question's count and the
//! deleting run off the UI thread; the record changing redraws it.

use std::collections::HashMap;

use gpui::prelude::FluentBuilder;
use gpui::{ClickEvent, Context, Div, Subscription, Window, div, prelude::*, px};

use super::super::tidy::{self, Summary, ask_text, row_line, summaries};
use super::super::{Keep, Sessions, Why, entries, forget, open_ids};
use crate::accounts::{quiet, row_box};
use crate::appearance::Appearance;
use crate::preferences_plugins::action;
use crate::terminal_view::hsla;
use crate::theme::UiColors;

/// Clean's question, open on one agent: what it would take.
struct Ask {
    agent: String,
    ids: Vec<String>,
    text: String,
}

pub(crate) struct SessionsGroup {
    /// Each session's size once measured (None inside: unknown).
    sizes: HashMap<String, Option<u64>>,
    asking: Option<Ask>,
    /// The agent whose Clean (or question) is being worked out or run.
    busy: Option<String>,
    /// What last went wrong.
    problem: Option<String>,
    _record: Option<Subscription>,
}

impl SessionsGroup {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        let record = cx
            .try_global::<Sessions>()
            .is_some()
            .then(|| cx.observe_global::<Sessions>(|group, cx| group.measure(cx)));
        let mut group = SessionsGroup {
            sizes: HashMap::new(),
            asking: None,
            busy: None,
            problem: None,
            _record: record,
        };
        group.measure(cx);
        group
    }

    /// Measures every session (and drops those whose files are gone): at once in the screenshots, else off the UI
    /// thread.
    fn measure(&mut self, cx: &mut Context<Self>) {
        let (list, open) = (entries(cx), open_ids(cx));
        if cfg!(feature = "ui-shots") {
            let (sizes, gone) = tidy::measure(&list, &open);
            self.sizes = sizes;
            forget(&gone, cx);
            return;
        }
        cx.spawn(async move |this, cx| {
            let (sizes, gone) = cx
                .background_spawn(async move { tidy::measure(&list, &open) })
                .await;
            let _ = this.update(cx, |group, cx| {
                group.sizes = sizes;
                forget(&gone, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Clean pressed: works out what it would take, then asks.
    fn ask_clean(&mut self, agent: String, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        self.busy = Some(agent.clone());
        self.problem = None;
        cx.notify();
        let (list, open) = (entries(cx), open_ids(cx));
        cx.spawn(async move |this, cx| {
            let only = agent.clone();
            let (ids, size) = cx
                .background_spawn(
                    async move { tidy::plan(&list, Why::Clean, Some(&only), None, &open) },
                )
                .await;
            let _ = this.update(cx, |group, cx| {
                group.busy = None;
                if ids.is_empty() {
                    group.problem = Some(NOTHING.to_string());
                } else {
                    let text = ask_text(ids.len(), size);
                    group.asking = Some(Ask { agent, ids, text });
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Yes to the question: deletes what it named (the rules checked again).
    fn clean(&mut self, cx: &mut Context<Self>) {
        let Some(ask) = self.asking.take() else {
            return;
        };
        self.busy = Some(ask.agent.clone());
        cx.notify();
        let (list, open) = (entries(cx), open_ids(cx));
        cx.spawn(async move |this, cx| {
            let tidied = cx
                .background_spawn(async move {
                    tidy::take(&list, Why::Clean, Some(&ask.agent), Some(&ask.ids), &open)
                })
                .await;
            let _ = this.update(cx, |group, cx| {
                group.busy = None;
                group.problem = tidied
                    .failed
                    .map(|e| format!("Some couldn't be deleted: {e}"));
                forget(&tidied.removed, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// One agent's row: its name and line, then its size and Clean — or Clean's question.
    fn row(&self, summary: Summary, ui: UiColors, cx: &Context<Self>) -> Div {
        let label = crate::providers::by_name(&summary.agent).map_or("", |p| p.info().label);
        let words = div()
            .flex_1()
            .min_w(px(200.0))
            .flex()
            .flex_col()
            .gap(px(3.0))
            .child(div().text_size(px(14.0)).child(label))
            .child(quiet(row_line(summary.count, summary.open), ui));
        let key = summary.agent.clone();
        let mut buttons = div().flex().flex_wrap().items_center().gap(px(6.0));
        if let Some(ask) = self.asking.as_ref().filter(|a| a.agent == summary.agent) {
            buttons = buttons
                .child(quiet(ask.text.clone(), ui))
                .child(
                    action(
                        "Delete".into(),
                        true,
                        format!("sessions-yes-{key}").into(),
                        ui,
                    )
                    .text_color(hsla(ui.ring_waiting))
                    .on_click(cx.listener(|group, _: &ClickEvent, _, cx| group.clean(cx))),
                )
                .child(
                    action(
                        "Cancel".into(),
                        true,
                        format!("sessions-no-{key}").into(),
                        ui,
                    )
                    .on_click(cx.listener(|group, _: &ClickEvent, _, cx| {
                        group.asking = None;
                        cx.notify();
                    })),
                );
            return row_box(words, buttons);
        }
        let busy = self.busy.as_deref() == Some(summary.agent.as_str());
        let size = summary
            .size
            .map_or("…".to_string(), crate::temp_files::size_label);
        let agent = summary.agent.clone();
        buttons = buttons.child(quiet(size, ui).px(px(6.0))).child(
            action(
                if busy { "Cleaning…" } else { "Clean" }.into(),
                self.busy.is_none(),
                format!("sessions-clean-{key}").into(),
                ui,
            )
            .on_click(
                cx.listener(move |group, _: &ClickEvent, _, cx| group.ask_clean(agent.clone(), cx)),
            ),
        );
        row_box(words, buttons)
    }
}

/// Clean found nothing it may take.
const NOTHING: &str =
    "Nothing to clean: open sessions, ones used in the last hour and your own stay.";

/// When no tab has started a session yet.
const EMPTY: &str = "No sessions yet. Agent tabs you open from now on show up here.";

impl Render for SessionsGroup {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = cx.global::<Appearance>().theme.ui();
        let open = open_ids(cx);
        let mut rows = summaries(&entries(cx), &open);
        for row in &mut rows {
            let ids: Vec<String> = entries(cx)
                .into_iter()
                .filter(|e| e.agent == row.agent)
                .map(|e| e.id)
                .collect();
            row.size = ids
                .iter()
                .map(|id| self.sizes.get(id).copied().flatten())
                .sum();
        }
        let problem = self.problem.clone().map(|p| {
            div()
                .px(px(16.0))
                .pt(px(10.0))
                .text_size(px(12.0))
                .text_color(hsla(ui.ring_waiting))
                .child(p)
        });
        let empty = rows
            .is_empty()
            .then(|| div().px(px(16.0)).py(px(12.0)).child(quiet(EMPTY, ui)));
        div()
            .flex()
            .flex_col()
            .children(problem)
            .children(empty)
            .children(rows.into_iter().enumerate().map(|(i, row)| {
                self.row(row, ui, cx)
                    .when(i > 0, |r| r.border_t_1().border_color(hsla(ui.divider)))
            }))
    }
}

/// Settings' "Delete fuxx's sessions after" choice (`agent-sessions-keep`).
pub(crate) fn keep_switch(ui: UiColors, cx: &Context<crate::preferences::PreferencesView>) -> Div {
    crate::preferences::choice_switch(
        "agent-sessions-keep",
        &Keep::ALL,
        Keep::label,
        |a: &Appearance| a.agent_sessions_keep,
        crate::prefs::agent_sessions_keep_values,
        ui,
        cx,
    )
}
