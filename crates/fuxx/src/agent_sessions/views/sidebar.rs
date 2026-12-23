//! The right sidebar's Agents panel (chore 2026-12-19; design `docs/superpowers/specs/2026-12-19-agent-sessions-sidebar-
//! design.md`): the followed agent tab's sessions from the record — Project, a plain list of its folder's; All, each
//! project a fold that opens and shuts with the fold motion. A row's click resumes it in a new tab, its tick picks it
//! for Delete, a right-click opens its menu (Resume, Delete…) in the workspace. The foot: what's picked, Delete and Clean, or the
//! question. The rules (which projects, which folds, the words) are `side.rs`.

use std::time::Instant;

use gpui::prelude::FluentBuilder;
use gpui::{
    ClickEvent, Context, Div, InteractiveElement, MouseButton, MouseDownEvent, SharedString,
    Stateful, Window, div, prelude::*, px,
};

use super::super::side::{Side, SideChange, empty_words, menu_case, shown_groups, side_change};
use super::super::tidy::{ListRow, ProjectGroup, project_groups};
use super::super::{Scope, Why, entries, now};
use super::group::{SessionsGroup, label};
use crate::accounts::quiet;
use crate::right_sidebar::{EDGE, NAME};
use crate::terminal_view::hsla;
use crate::theme::UiColors;

/// A session's row: its title over its date and size.
const SESSION_ROW: f32 = 44.0;
/// A project's header in All.
const FOLD_HEAD: f32 = 30.0;

impl SessionsGroup {
    /// The right sidebar's group shows `side` (the followed agent tab's agent and folder, Project or All). Another
    /// agent: its ticks, question and problem go (folds are kept for the run); another folder: its fold opens and a Delete
    /// question about the old one goes.
    pub(crate) fn set_side(&mut self, side: Side, cx: &mut Context<Self>) {
        match side_change(self.side.as_ref(), &side) {
            SideChange::Same => return,
            SideChange::Scope => {}
            SideChange::Project => {
                // A Delete question was about rows of the folder no longer shown.
                if self.asking.as_ref().is_some_and(|a| a.why == Why::Ticked) {
                    self.asking = None;
                }
                self.open_fold(&side.project, cx);
            }
            SideChange::Agent => {
                self.ticked.clear();
                self.asking = None;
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
        let ids: Vec<String> = self.ticked.iter().cloned().collect();
        if !ids.is_empty() {
            self.ask(Why::Ticked, agent, Some(ids), cx);
        }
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
        let any = list.iter().any(|e| e.agent == side.agent);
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
        let rows: Vec<&ListRow> = groups.iter().flat_map(|g| &g.rows).collect();
        let body = if rows.is_empty() {
            div()
                .px(px(EDGE))
                .py(px(12.0))
                .child(quiet(empty_words(label(&side.agent), side.scope).1, ui))
        } else if side.scope == Scope::All {
            div().flex().flex_col().children(
                groups
                    .iter()
                    .enumerate()
                    .map(|(i, g)| self.fold(i, g, &side.agent, ui, cx)),
            )
        } else {
            div().flex().flex_col().children(
                rows.iter()
                    .map(|row| self.side_row(&side.agent, row, ui, cx)),
            )
        };
        let foot =
            (any || self.asking.is_some()).then(|| self.foot(&side.agent, &rows, true, ui, cx));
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
        let motion = !cx.reduce_motion();
        crate::agent_unfold::start(&mut self.motion, path, opening, Instant::now(), motion);
        cx.notify();
    }

    /// One project in All: its header (chevron, name, count), then its rows while open or folding.
    fn fold(
        &self,
        i: usize,
        group: &ProjectGroup,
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
            .child(crate::right_sidebar::thin_chevron(open, ui.text_dim))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .truncate()
                    .text_size(px(NAME))
                    .child(group.name.clone()),
            )
            .child(quiet(format!("({})", group.rows.len()), ui))
            .tooltip({
                let whole: SharedString = group.path.display().to_string().into();
                move |_, cx| cx.new(|_| crate::sidebar_toggle::Tip(whole.clone())).into()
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

    /// One session: tick, title over `when · size`, then `open` or `from your setup`. A click resumes it (not while
    /// open); a right-click opens its menu.
    fn side_row(
        &self,
        agent: &str,
        row: &ListRow,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let when = match row.size {
            Some(size) => format!("{} · {}", row.when, crate::temp_files::size_label(size)),
            None => row.when.clone(),
        };
        let menu = (agent.to_string(), row.project.clone(), row.id.clone());
        let (agent, project, id, open) = (
            agent.to_string(),
            row.project.clone(),
            row.id.clone(),
            row.open,
        );
        div()
            .id(SharedString::from(format!("sessions-row-{}", row.id)))
            .flex()
            .items_center()
            .gap(px(10.0))
            .h(px(SESSION_ROW))
            .px(px(EDGE))
            .child(self.tick_box(row, ui, cx))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(NAME))
                            .child(row.title.clone()),
                    )
                    .child(quiet(when, ui).truncate()),
            )
            .children(super::shared::marker(row, "open").map(|m| quiet(m, ui).flex_none()))
            .when(!open, |r| {
                r.cursor_pointer()
                    .hover(move |s| s.bg(hsla(ui.side_hover)))
                    .on_click(cx.listener(move |g, _: &ClickEvent, window, cx| {
                        g.resume_row(agent.clone(), project.clone(), id.clone(), window, cx)
                    }))
            })
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |g, e: &MouseDownEvent, window, cx| {
                    let (agent, project, id) = menu.clone();
                    cx.stop_propagation();
                    let case = menu_case(open, g.ticked.contains(&id), g.ticked.len());
                    let workspace = g.workspace.clone();
                    let at = e.position;
                    window.defer(cx, move |window, cx| {
                        let _ = workspace.update(cx, |w, cx| {
                            w.open_session_menu(agent, project, id, case, at, window, cx)
                        });
                    });
                }),
            )
    }
}
