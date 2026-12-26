//! Settings → Agents' "Sessions fuxx started" (M11az): a row per agent with its sessions' count, how many are open,
//! their size, Show sessions and Clean — which asks first, saying how many and how much. Show sessions puts the
//! agent's list in place of the page (`list.rs`). Measuring, the question's count and the deleting run off the UI
//! thread; the record changing redraws it.

use fuxx_ui::theme::ActiveTheme;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use gpui::prelude::FluentBuilder;
use gpui::{App, ClickEvent, Context, Div, Subscription, WeakEntity, Window, div, prelude::*, px};

use super::super::side::{Folds, Side};
use super::super::tidy::{self, Summary, ask_text, row_line, summaries};
use super::super::{Keep, Sessions, Why, entries, forget, mark_deleting, open_ids};
use crate::accounts::{quiet, row_box};
use crate::agent_settings::AgentSettings;
use crate::preferences_plugins::action;
use crate::workspace::Workspace;
use fuxx_ui::theme::UiColors;
use fuxx_ui::theme::hsla;

/// A question open before deleting: what it would take.
pub(super) struct Ask {
    pub agent: String,
    pub why: Why,
    pub ids: Vec<String>,
    pub text: String,
    /// Their size, as far as known (the sidebar's question says it apart).
    pub size: Option<u64>,
}

pub(crate) struct SessionsGroup {
    /// Resume opens its tab here.
    pub(super) workspace: WeakEntity<Workspace>,
    /// Each session's size once measured (None inside: unknown).
    pub(super) sizes: HashMap<String, Option<u64>>,
    pub(super) asking: Option<Ask>,
    /// The agent whose question is being worked out, or whose sessions are being deleted.
    pub(super) busy: Option<String>,
    /// What last went wrong.
    pub(super) problem: Option<String>,
    /// The agent whose list is shown (Show sessions), and the sessions ticked in it.
    pub(super) listing: Option<String>,
    pub(super) ticked: HashSet<String>,
    /// A scene's row drawn as under the pointer (its hover buttons shown).
    pub(super) hover_shot: Option<String>,
    /// The right sidebar's group (chore 2026-12-19): what it shows, its open folds and the folds moving.
    pub(super) side: Option<Side>,
    pub(super) folds: Folds,
    pub(super) motion: HashMap<PathBuf, crate::agent_unfold::Unfold>,
    _record: Option<Subscription>,
}

impl SessionsGroup {
    pub(crate) fn new(workspace: WeakEntity<Workspace>, cx: &mut Context<Self>) -> Self {
        let record = cx
            .try_global::<Sessions>()
            .is_some()
            .then(|| cx.observe_global::<Sessions>(|group, cx| group.measure(cx)));
        let group = SessionsGroup {
            workspace,
            sizes: HashMap::new(),
            asking: None,
            busy: None,
            problem: None,
            listing: None,
            ticked: HashSet::new(),
            hover_shot: None,
            side: None,
            folds: Folds::default(),
            motion: HashMap::new(),
            _record: record,
        };
        // Measured once made, outside whatever update made it (`open_here` reads the workspace).
        let this = cx.weak_entity();
        cx.defer(move |cx| {
            let _ = this.update(cx, |g, cx| g.measure(cx));
        });
        group
    }

    /// The sessions open in a tab: every window's, and this group's own workspace's, read through its handle — a window
    /// can't be read while it draws or handles a click, so `open_ids` alone misses the one the group is in (the review's
    /// finding 2). Not to be called while the workspace itself is being updated.
    pub(crate) fn open_here(&self, cx: &App) -> HashSet<String> {
        let mut open = open_ids(cx);
        if let Some(ws) = self.workspace.upgrade() {
            open.extend(ws.read(cx).open_session_ids(cx));
        }
        open
    }

    /// Whether an agent's list is shown in place of the page.
    pub(crate) fn listing(&self) -> bool {
        self.listing.is_some()
    }

    /// A scene's list: `agent`'s, with `ticked` ticked.
    #[cfg(feature = "ui-shots")]
    pub(crate) fn shot_list(&mut self, agent: &str, ticked: &[&str], cx: &mut Context<Self>) {
        self.show(Some(agent.to_string()), cx);
        self.ticked = ticked.iter().map(|id| id.to_string()).collect();
    }

    /// Shows `agent`'s list (Settings → Storage's "Manage →", M11be).
    pub(crate) fn show_list(&mut self, agent: &str, cx: &mut Context<Self>) {
        self.show(Some(agent.to_string()), cx);
    }

    /// Each agent with sessions fuxx started: (agent, count, their measured size) for Settings →
    /// Storage (M11be).
    pub(crate) fn per_agent(&self, cx: &App) -> Vec<(String, usize, u64)> {
        let list = entries(cx);
        summaries(&list, &HashSet::new())
            .into_iter()
            .map(|s| {
                let size = (list.iter())
                    .filter(|e| e.agent == s.agent)
                    .filter_map(|e| self.sizes.get(&e.id).copied().flatten())
                    .sum();
                (s.agent, s.count, size)
            })
            .collect()
    }

    /// Shows `agent`'s list (none: back to the page).
    pub(super) fn show(&mut self, agent: Option<String>, cx: &mut Context<Self>) {
        self.listing = agent;
        self.ticked.clear();
        self.asking = None;
        self.problem = None;
        cx.notify();
    }

    /// Measures every session (and drops those whose files are gone): at once in the screenshots, else off the UI
    /// thread.
    fn measure(&mut self, cx: &mut Context<Self>) {
        let (list, open) = (entries(cx), self.open_here(cx));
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

    /// Clean or Delete pressed: works out what `why` would take of `agent`'s (among `ids`), then asks.
    pub(super) fn ask(
        &mut self,
        why: Why,
        agent: String,
        ids: Option<Vec<String>>,
        cx: &mut Context<Self>,
    ) {
        if self.busy.is_some() {
            return;
        }
        self.busy = Some(agent.clone());
        self.problem = None;
        cx.notify();
        let (list, open) = (entries(cx), self.open_here(cx));
        // What the sidebar showed when asked: a result for anything else (agent, folder, scope) is dropped (the
        // reviews' findings: 2026-12-19's 4, 2026-12-21's 1).
        let shown = self.side.clone();
        cx.spawn(async move |this, cx| {
            let only = agent.clone();
            let (ids, size) = cx
                .background_spawn(async move {
                    tidy::plan(&list, why, Some(&only), ids.as_deref(), &open)
                })
                .await;
            let _ = this.update(cx, |group, cx| {
                group.busy = None;
                if group.side != shown {
                    cx.notify();
                    return;
                }
                if ids.is_empty() {
                    group.problem = Some(NOTHING.to_string());
                } else {
                    let text = ask_text(ids.len(), size);
                    group.asking = Some(Ask {
                        agent,
                        why,
                        ids,
                        text,
                        size,
                    });
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Yes to the question: deletes what it named (the rules checked again).
    pub(super) fn confirm(&mut self, cx: &mut Context<Self>) {
        let Some(ask) = self.asking.take() else {
            return;
        };
        self.busy = Some(ask.agent.clone());
        mark_deleting(&ask.ids, true, cx);
        let taking = ask.ids.clone();
        cx.notify();
        let (list, open) = (entries(cx), self.open_here(cx));
        cx.spawn(async move |this, cx| {
            let tidied = cx
                .background_spawn(async move {
                    tidy::take(&list, ask.why, Some(&ask.agent), Some(&ask.ids), &open)
                })
                .await;
            let _ = this.update(cx, |group, cx| {
                group.busy = None;
                mark_deleting(&taking, false, cx);
                group.problem = tidied
                    .failed
                    .map(|e| format!("Some couldn't be deleted: {e}"));
                for id in &tidied.removed {
                    group.ticked.remove(id);
                }
                forget(&tidied.removed, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// No to the question.
    pub(crate) fn cancel_ask(&mut self, cx: &mut Context<Self>) {
        self.asking = None;
        cx.notify();
    }

    /// The question's words with Delete and Cancel.
    pub(super) fn question(&self, ask: &Ask, ui: UiColors, cx: &Context<Self>) -> Div {
        let key = ask.agent.clone();
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.0))
            // Wraps in a narrow place (the right sidebar) instead of running past it.
            .child(quiet(ask.text.clone(), ui).min_w(px(0.0)))
            .child(
                action(
                    "Delete".into(),
                    true,
                    format!("sessions-yes-{key}").into(),
                    ui,
                )
                .text_color(hsla(ui.ring_waiting))
                .on_click(cx.listener(|group, _: &ClickEvent, _, cx| group.confirm(cx))),
            )
            .child(
                action(
                    "Cancel".into(),
                    true,
                    format!("sessions-no-{key}").into(),
                    ui,
                )
                .on_click(cx.listener(|group, _: &ClickEvent, _, cx| group.cancel_ask(cx))),
            )
    }

    /// One agent's row: its name and line, then its size, Show sessions and Clean — or Clean's question.
    fn row(&self, summary: Summary, ui: UiColors, cx: &Context<Self>) -> Div {
        let words = div()
            .flex_1()
            .min_w(px(200.0))
            .flex()
            .flex_col()
            .gap(px(3.0))
            .child(div().text_size(px(14.0)).child(label(&summary.agent)))
            .child(quiet(row_line(summary.count, summary.open), ui));
        if let Some(ask) = self.asking.as_ref().filter(|a| a.agent == summary.agent) {
            return row_box(words, self.question(ask, ui, cx));
        }
        let key = summary.agent.clone();
        let busy = self.busy.as_deref() == Some(summary.agent.as_str());
        let size = summary
            .size
            .map_or("…".to_string(), crate::temp_files::size_label);
        let (show, clean) = (summary.agent.clone(), summary.agent.clone());
        let buttons = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.0))
            .child(quiet(size, ui).px(px(6.0)))
            .child(
                action(
                    "Show sessions".into(),
                    true,
                    format!("sessions-show-{key}").into(),
                    ui,
                )
                .on_click(cx.listener(move |group, _: &ClickEvent, _, cx| {
                    group.show(Some(show.clone()), cx)
                })),
            )
            .child(
                action(
                    if busy { "Cleaning…" } else { "Clean" }.into(),
                    self.busy.is_none(),
                    format!("sessions-clean-{key}").into(),
                    ui,
                )
                .on_click(cx.listener(move |group, _: &ClickEvent, _, cx| {
                    group.ask(Why::Clean, clean.clone(), None, cx)
                })),
            );
        row_box(words, buttons)
    }

    /// The problem line, if any.
    pub(super) fn problem_line(&self, ui: UiColors) -> Option<Div> {
        self.problem.clone().map(|p| {
            div()
                .px(px(16.0))
                .pt(px(10.0))
                .text_size(px(12.0))
                .text_color(hsla(ui.ring_waiting))
                .child(p)
        })
    }
}

/// An agent's name as Settings shows it.
pub(super) fn label(agent: &str) -> &'static str {
    fuxx_agent::providers::by_name(agent).map_or("", |p| p.info().label)
}

/// Clean or Delete found nothing it may take.
const NOTHING: &str =
    "Nothing to clean: open sessions, ones used in the last hour and your own stay.";

/// When no tab has started a session yet.
pub(crate) const EMPTY: &str = "No sessions yet. Agent tabs you open from now on show up here.";

impl Render for SessionsGroup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = cx.theme().ui();
        if let Some(side) = self.side.clone() {
            return self.sidebar(&side, ui, window, cx);
        }
        if let Some(agent) = self.listing.clone() {
            return self.list(&agent, ui, cx);
        }
        let list = entries(cx);
        let mut rows = summaries(&list, &self.open_here(cx));
        for row in &mut rows {
            row.size = list
                .iter()
                .filter(|e| e.agent == row.agent)
                .map(|e| self.sizes.get(&e.id).copied().flatten())
                .sum();
        }
        let empty = rows
            .is_empty()
            .then(|| div().px(px(16.0)).py(px(12.0)).child(quiet(EMPTY, ui)));
        div()
            .flex()
            .flex_col()
            .children(self.problem_line(ui))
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
        |cx: &gpui::App| cx.global::<AgentSettings>().sessions_keep,
        crate::preferences::choices::agent_sessions_keep_values,
        ui,
        cx,
    )
}
