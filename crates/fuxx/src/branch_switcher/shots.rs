//! What the UI screenshots see and set.
//!
//! Must not: be used by the app.

use std::collections::HashMap;

use gpui::{App, Bounds, Context, Pixels, Window};

use fuxx_git::branch_list::InWay;
use fuxx_git::branches::Snapshot;
use fuxx_ui::components::name_input::NameInputEvent;

use super::fetch::typed_text;
use super::view::{CANCEL, ORIGIN_HEADING, SWITCH, right_text};
use super::{BranchSwitcher, Line, RepoAt, Step};

/// The UI screenshots' look inside.
impl BranchSwitcher {
    /// Open on `snapshot` as read, `conflicts` counted, `programs` running; no git runs (no
    /// fetch, no counts, no typed name's fetch). Its Switch fails with `fail_switch`'s message,
    /// or (none) succeeds at once: `Switched`, nothing switched.
    pub fn seeded(
        repo: RepoAt,
        programs: Vec<String>,
        snapshot: Snapshot,
        conflicts: HashMap<String, InWay>,
        fail_switch: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self::make(repo, programs, false, window, cx);
        this.fail_switch = fail_switch;
        this.conflicts = conflicts;
        this.set_snapshot(snapshot);
        this
    }

    /// `new`, with `read` in place of git's first read.
    pub fn with_read(
        repo: RepoAt,
        programs: Vec<String>,
        read: impl FnOnce() -> Option<Snapshot> + Send + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::reading(repo, programs, read, window, cx)
    }

    pub fn label(&self) -> &str {
        &self.repo.label
    }

    /// Each line as it reads: a row's name and its mark (` · ` between), the heading, the
    /// typed name's row.
    pub fn line_texts(&self) -> Vec<String> {
        self.lines
            .iter()
            .map(|line| match line {
                Line::Row(i) => {
                    let row = &self.rows[*i];
                    match right_text(row) {
                        Some(mark) => format!("{} \u{b7} {mark}", row.label),
                        None => row.label.clone(),
                    }
                }
                Line::OriginHeading => ORIGIN_HEADING.to_string(),
                Line::Typed(name) => typed_text(name),
            })
            .collect()
    }

    /// The chosen row's name (the typed name's row: its whole text).
    pub fn selected_label(&self) -> Option<String> {
        match self.lines.get(*self.selectable.get(self.selected)?)? {
            Line::Row(i) => Some(self.rows[*i].label.clone()),
            Line::Typed(name) => Some(typed_text(name)),
            Line::OriginHeading => None,
        }
    }

    /// Where line `at` was last drawn.
    pub fn line_bounds(&self, at: usize) -> Option<Bounds<Pixels>> {
        self.scroll.bounds_for_item(at)
    }

    pub fn panel_bounds(&self) -> Option<Bounds<Pixels>> {
        self.panel_bounds.get()
    }

    pub fn fetch_bounds(&self) -> Option<Bounds<Pixels>> {
        self.fetch_bounds.get()
    }

    /// The text beside the Fetch button, if any.
    pub fn fetch_status(&self) -> Option<String> {
        self.status()
    }

    /// The confirmation's lines while it shows; none on the list.
    pub fn confirm_texts(&self) -> Option<Vec<String>> {
        match &self.step {
            Step::Confirm(c) => Some(c.lines.clone()),
            Step::List => None,
        }
    }

    /// The confirmation's buttons and whether each can be pressed; none on the list.
    pub fn buttons(&self) -> Vec<(&'static str, bool)> {
        match &self.step {
            Step::Confirm(c) => {
                let idle = self.busy.is_none();
                vec![(CANCEL, idle), (SWITCH, idle && c.can_switch)]
            }
            Step::List => Vec::new(),
        }
    }

    /// git's refusal or a typed name not found, under the box.
    pub fn note(&self) -> Option<String> {
        self.note.clone()
    }

    /// Whether git is working on a choice (input ignored).
    pub fn busy(&self) -> bool {
        self.busy.is_some()
    }

    pub fn switch_bounds(&self) -> Option<Bounds<Pixels>> {
        self.switch_bounds.get()
    }

    pub fn cancel_bounds(&self) -> Option<Bounds<Pixels>> {
        self.cancel_bounds.get()
    }

    pub fn note_bounds(&self) -> Option<Bounds<Pixels>> {
        self.note_bounds.get()
    }

    /// Choose the row named `label` as Enter would, without drawing first (so a row out of
    /// view, not counted, is chosen before its count). False if no such row can be chosen.
    pub fn choose_label(&mut self, label: &str, cx: &mut Context<Self>) -> bool {
        let Some(place) = self.selectable.iter().position(
            |&at| matches!(self.lines.get(at), Some(Line::Row(i)) if self.rows[*i].label == label),
        ) else {
            return false;
        };
        self.selected = place;
        self.choose(cx);
        true
    }

    /// What git is doing for a choice, as the line under the box says it.
    pub fn busy_text(&self) -> Option<String> {
        self.busy.clone()
    }

    /// Land `snapshot` as a later read does (one from the background, e.g. after a fetch).
    pub fn land_read(&mut self, snapshot: Snapshot, cx: &mut Context<Self>) {
        self.got_snapshot(Some(snapshot), false, cx);
    }

    /// The box reports losing the keyboard, as GPUI's blur does in an active window (the
    /// screenshots' window is never active, so GPUI reports none there).
    pub fn report_blur(&mut self, cx: &mut Context<Self>) {
        self.input
            .update(cx, |_, cx| cx.emit(NameInputEvent::Cancel));
    }

    /// The box's text.
    pub fn query_text(&self, cx: &App) -> String {
        self.input.read(cx).text().to_string()
    }

    /// How far inside its frame the box's text starts, (left, top) (chore 29).
    #[cfg(feature = "ui-shots")]
    pub fn input_insets(&self, cx: &App) -> Option<(f32, f32)> {
        self.input.read(cx).shot_insets()
    }
}
