//! The right sidebar's Agents panel (chore 2026-12-19; redesigned 2026-12-21, spec
//! `docs/superpowers/specs/2026-12-21-agents-panel-redesign-design.md`): the followed agent tab's sessions from the
//! record — This project, a plain list of its folder's; All projects, each project a fold that opens and shuts with the
//! fold motion (the tab's own marked "this tab"). A row (`side_row.rs`) resumes or goes to its tab, ⌘-click picks it,
//! right-click opens its menu; the foot, the question and the empty panel are `side_foot.rs`; the rules `side.rs`.

use std::time::Instant;

use gpui::prelude::FluentBuilder;
use gpui::{
    ClickEvent, Context, Div, InteractiveElement, SharedString, Window, div, prelude::*, px,
};

use super::super::side::{
    Side, SideChange, question_survives, question_survives_fold, shown_groups, side_change,
    trim_pick,
};
use super::super::tidy::{ListRow, ProjectGroup, project_groups};
use super::super::{Scope, Why, entries, now};
use super::group::SessionsGroup;
use super::side_row::SESSION_ROW;
use crate::accounts::quiet;
use fuxx_ui::components::panel_kit::{EDGE, NAME};
use fuxx_ui::theme::UiColors;
use fuxx_ui::theme::hsla;

/// A project's header in All.
const FOLD_HEAD: f32 = 30.0;

impl SessionsGroup {
    /// The right sidebar's group shows `side` (the followed agent tab's agent and folder, This project or All projects).
    /// Anything else shown: the pick and any open question go (they hold only what you see); another agent: its problem
    /// and folds' motion too; another folder or agent: its fold opens.
    pub(crate) fn set_side(&mut self, side: Side, cx: &mut Context<Self>) {
        let change = side_change(self.side.as_ref(), &side);
        if !question_survives(change) {
            self.ticked.clear();
            self.asking = None;
        }
        match change {
            SideChange::Same => return,
            SideChange::Scope => {}
            SideChange::Project => self.open_fold(&side.project, cx),
            SideChange::Agent => {
                self.problem = None;
                self.motion.clear();
                self.open_fold(&side.project, cx);
            }
        }
        self.side = Some(side);
        cx.notify();
    }

    /// The panel's problem line says `text` (a classic view that didn't open).
    pub(crate) fn set_problem(&mut self, text: String, cx: &mut Context<Self>) {
        self.problem = Some(text);
        cx.notify();
    }

    /// The problem line goes (the next thing asked of the panel).
    pub(crate) fn clear_problem(&mut self, cx: &mut Context<Self>) {
        if self.problem.take().is_some() {
            cx.notify();
        }
    }

    /// The menu's Select / Deselect: session `id` in or out of the pick (an open one never stays: `trim_pick`).
    pub(crate) fn toggle_pick(&mut self, id: String, cx: &mut Context<Self>) {
        if !self.ticked.remove(&id) {
            self.ticked.insert(id);
        }
        self.asking = None;
        cx.notify();
    }

    /// Clear / Clear Selection: the pick empties, and a Delete question about it goes.
    pub(crate) fn clear_pick(&mut self, cx: &mut Context<Self>) {
        self.ticked.clear();
        if self.asking.as_ref().is_some_and(|a| a.why == Why::Ticked) {
            self.asking = None;
        }
        cx.notify();
    }

    /// Delete… on the pick: the question about every picked session.
    pub(crate) fn ask_picked(&mut self, cx: &mut Context<Self>) {
        let Some(agent) = self.side.as_ref().map(|s| s.agent.clone()) else {
            return;
        };
        // Only what's on screen now (open folds, nothing open in a tab): never a session out of sight.
        let groups = self.side.as_ref().map(|side| {
            let all = project_groups(
                &entries(cx),
                &side.agent,
                &self.open_here(cx),
                &self.sizes,
                now(),
                0,
            );
            shown_groups(all, side)
        });
        let in_sight = self.in_sight(groups.as_deref().unwrap_or_default());
        trim_pick(&mut self.ticked, &in_sight);
        let ids: Vec<String> = self.ticked.iter().cloned().collect();
        if ids.is_empty() {
            cx.notify();
        } else {
            self.ask(Why::Ticked, agent, Some(ids), cx);
        }
    }

    /// The rows on screen of `groups` (the shown projects'): in All, only open folds'.
    fn in_sight<'a>(&self, groups: &'a [ProjectGroup]) -> Vec<&'a ListRow> {
        let all = self.side.as_ref().is_some_and(|s| s.scope == Scope::All);
        let groups = groups
            .iter()
            .filter(|g| !all || self.folds.is_open(&g.path));
        groups.flat_map(|g| &g.rows).collect()
    }

    /// The menu's Delete…: asks about session `id` of `agent` as a tick and Delete would.
    pub(crate) fn ask_one(&mut self, agent: String, id: String, cx: &mut Context<Self>) {
        self.ask(Why::Ticked, agent, Some(vec![id]), cx);
    }

    /// A scene's ticks on `ids`, then Delete pressed: the foot's question.
    #[cfg(feature = "ui-shots")]
    pub(crate) fn shot_tick_and_delete(&mut self, ids: &[&str], cx: &mut Context<Self>) {
        let Some(agent) = self.side.as_ref().map(|s| s.agent.clone()) else {
            return;
        };
        self.ticked = ids.iter().map(|id| id.to_string()).collect();
        let ids = ids.iter().map(|id| id.to_string()).collect();
        self.ask(Why::Ticked, agent, Some(ids), cx);
    }

    /// A scene's fold opened on `path`'s project (no motion).
    #[cfg(feature = "ui-shots")]
    pub(crate) fn shot_open_fold(&mut self, path: &std::path::Path, cx: &mut Context<Self>) {
        self.folds.open(path);
        cx.notify();
    }

    /// How many sessions the panel lists for its agent (a scene's check).
    #[cfg(feature = "ui-shots")]
    pub(crate) fn shot_listed(&self, cx: &gpui::App) -> usize {
        let Some(side) = self.side.as_ref() else {
            return 0;
        };
        let list = entries(cx);
        let open = self.open_here(cx);
        project_groups(&list, &side.agent, &open, &self.sizes, now(), 0)
            .iter()
            .map(|g| g.rows.len())
            .sum()
    }

    /// A scene's row drawn as under the pointer, and its pick.
    #[cfg(feature = "ui-shots")]
    pub(crate) fn shot_hover_and_pick(
        &mut self,
        hover: Option<&str>,
        pick: &[&str],
        cx: &mut Context<Self>,
    ) {
        self.hover_shot = hover.map(str::to_string);
        self.ticked = pick.iter().map(|id| id.to_string()).collect();
        cx.notify();
    }

    /// The pick and the problem line (a scene's checks).
    #[cfg(feature = "ui-shots")]
    pub(crate) fn shot_pick_and_problem(&self) -> (usize, Option<String>) {
        (self.ticked.len(), self.problem.clone())
    }

    /// The sessions the open question would delete (a scene's check).
    #[cfg(feature = "ui-shots")]
    pub(crate) fn shot_asking(&self) -> Option<Vec<String>> {
        self.asking.as_ref().map(|a| a.ids.clone())
    }

    /// The panel for `side`.
    pub(super) fn sidebar(
        &mut self,
        side: &Side,
        ui: UiColors,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        // The folds' motion: a frame each while one moves; those over forgotten (drawn, never notified).
        let at = Instant::now();
        self.motion.retain(|_, u| !u.step(at));
        if !self.motion.is_empty() {
            window.request_animation_frame();
        }
        let list = entries(cx);
        let now = now();
        let offset = fuxx_base::clock::utc_offset(now * 1000);
        let all = project_groups(
            &list,
            &side.agent,
            &self.open_here(cx),
            &self.sizes,
            now,
            offset,
        );
        let groups = shown_groups(all, side);
        // The pick holds only what's in sight and closed, so what it counts is what shows (2026-12-21 review).
        let in_sight = self.in_sight(&groups);
        trim_pick(&mut self.ticked, &in_sight);
        let rows: Vec<&ListRow> = groups.iter().flat_map(|g| &g.rows).collect();
        let body = if rows.is_empty() {
            self.side_empty(side, ui)
        } else if side.scope == Scope::All {
            div()
                .flex()
                .flex_col()
                .children(groups.iter().enumerate().map(|(i, g)| {
                    let here = g.path == side.project;
                    self.fold(i, g, here, &side.agent, ui, cx)
                }))
        } else {
            div().flex().flex_col().children(
                rows.iter()
                    .map(|row| self.side_row(&side.agent, row, ui, cx)),
            )
        };
        let foot = (!rows.is_empty() || self.asking.is_some())
            .then(|| self.side_foot(side, &rows, ui, cx));
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.0))
            // The panel sets no colour of its own: titles and names in the text colour.
            .text_color(hsla(ui.text))
            .children(self.problem_line(ui))
            .child(
                div()
                    .id("sessions-side-list")
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .child(body),
            )
            .children(foot)
    }

    /// Opens `path`'s project for a new followed folder: with motion when it was folded or folding (so a fold under way
    /// turns back instead of popping open), nothing when already open.
    fn open_fold(&mut self, path: &std::path::Path, cx: &mut Context<Self>) {
        let folding = self.motion.get(path).is_some_and(|u| !u.opening());
        if self.folds.is_open(path) && !folding {
            return;
        }
        self.folds.open(path);
        let motion = !cx.reduce_motion();
        crate::agent_unfold::start(
            &mut self.motion,
            path.to_path_buf(),
            true,
            Instant::now(),
            motion,
        );
    }

    /// A header's click in All: opens or folds `path`'s project, with motion (none under Reduce motion).
    fn toggle_fold(&mut self, path: std::path::PathBuf, cx: &mut Context<Self>) {
        let opening = self.folds.toggle(&path);
        if !opening {
            // Its rows go out of sight: out of the pick too.
            let inside: Vec<String> = entries(cx)
                .into_iter()
                .filter(|e| e.project == path)
                .map(|e| e.id)
                .collect();
            self.ticked.retain(|id| !inside.contains(id));
            if self
                .asking
                .as_ref()
                .is_some_and(|a| !question_survives_fold(&a.ids, &inside))
            {
                self.asking = None;
            }
        }
        let motion = !cx.reduce_motion();
        crate::agent_unfold::start(&mut self.motion, path, opening, Instant::now(), motion);
        cx.notify();
    }

    /// One project in All: its header (chevron, name, "this tab" when `here`, count), then its rows while open or folding.
    fn fold(
        &self,
        i: usize,
        group: &ProjectGroup,
        here: bool,
        agent: &str,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> Div {
        let open = self.folds.is_open(&group.path);
        let moving = self.motion.get(&group.path);
        let shown = moving.map(|u| u.shown(Instant::now()));
        let drawn = open || moving.is_some_and(|u| !u.opening());
        let path = group.path.clone();
        let head = div()
            .id(("sessions-fold", i))
            .flex()
            .items_center()
            .gap(px(6.0))
            .h(px(FOLD_HEAD))
            .px(px(EDGE))
            .cursor_pointer()
            .hover(move |s| s.bg(hsla(ui.side_hover)))
            .child(fuxx_ui::components::panel_kit::thin_chevron(
                open,
                ui.text_dim,
            ))
            .child(
                div()
                    .min_w(px(0.0))
                    .truncate()
                    .text_size(px(NAME))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(group.name.clone()),
            )
            .when(here, |h| h.child(this_tab(ui)))
            .child(div().flex_1())
            .child(quiet(group.rows.len().to_string(), ui))
            .tooltip({
                let whole: SharedString = group.path.display().to_string().into();
                move |_, cx| {
                    cx.new(|_| fuxx_ui::components::tip::Tip(whole.clone()))
                        .into()
                }
            })
            .on_click(cx.listener(move |g, _: &ClickEvent, _, cx| g.toggle_fold(path.clone(), cx)));
        let full = group.rows.len() as f32 * SESSION_ROW;
        let rows = drawn.then(|| {
            div()
                .flex()
                .flex_col()
                .children(
                    group
                        .rows
                        .iter()
                        .map(|row| self.side_row(agent, row, ui, cx)),
                )
                .when_some(shown.filter(|s| *s < 1.0), |d, s| {
                    d.h(px(full * s)).overflow_hidden().opacity(s)
                })
        });
        div().flex().flex_col().child(head).children(rows)
    }
}

/// The "this tab" pill on the followed tab's own project.
fn this_tab(ui: UiColors) -> Div {
    div()
        .flex_none()
        .px(px(7.0))
        .rounded(px(9.0))
        .bg(hsla(ui.row_selected))
        .text_size(px(fuxx_ui::components::panel_kit::SMALL))
        .text_color(hsla(ui.accent))
        .child("this tab")
}
