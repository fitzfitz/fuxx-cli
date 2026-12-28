//! One session in the right sidebar's Agents panel (the redesign, chore 2026-12-21; spec
//! `docs/superpowers/specs/2026-12-21-agents-panel-redesign-design.md`): a green dot when it's open, its title over a dim
//! `when · size` line ("Open now · " in front, " · your setup" behind); under the pointer, ↻ Resume and 🗑 Delete… (an
//! open one: ↗ Go to tab). Its click goes to its tab or resumes it (`row_click`); ⌘-click picks it; right-click, its
//! menu (`menu_case`).

use std::path::PathBuf;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyView, ClickEvent, Context, Div, InteractiveElement, MouseButton, MouseDownEvent,
    SharedString, Stateful, Window, div, prelude::*, px,
};

use super::super::side::{RowClick, menu_case, pick_toggle, row_click};
use super::super::tidy::ListRow;
use super::group::SessionsGroup;
use fuxx_ui::components::panel_kit::{EDGE, NAME, SMALL};
use fuxx_ui::icons::{Icon, icon};
use fuxx_ui::theme::UiColors;
use fuxx_ui::theme::hsla;

/// A session's row: its title over its line.
pub(super) const SESSION_ROW: f32 = 46.0;
/// The lead column (the open dot).
const LEAD: f32 = 8.0;
const DOT: f32 = 7.0;
/// A hover button: its square and its glyph.
const BUTTON: f32 = 24.0;
const GLYPH: f32 = 14.0;

/// The row's dim line: `when · size · your setup`, with "Open now · " apart in front (it's green).
pub(crate) fn row_meta(row: &ListRow) -> (Option<&'static str>, String) {
    let mut line = row.when.clone();
    if let Some(size) = row.size {
        line.push_str(" · ");
        line.push_str(&crate::temp_files::size_label(size));
    }
    if row.from_setup {
        line.push_str(" · your setup");
    }
    (row.open.then_some("Open now · "), line)
}

/// Which hover button was pressed.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pressed {
    Resume,
    Go,
    Delete,
}

/// A row's session: its agent, folder and id.
type Of = (String, PathBuf, String);

impl SessionsGroup {
    /// Session `row` of `agent`.
    pub(super) fn side_row(
        &self,
        agent: &str,
        row: &ListRow,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let key = SharedString::from(format!("sessions-row-{}", row.id));
        let picked = self.ticked.contains(&row.id);
        let (open_words, line) = row_meta(row);
        let of: Of = (agent.to_string(), row.project.clone(), row.id.clone());
        let (open, clicked, menu, press) = (row.open, row.clone(), of.clone(), of.clone());
        let words = div()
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
            .child(
                div()
                    .flex()
                    .min_w(px(0.0))
                    .text_size(px(SMALL))
                    .text_color(hsla(ui.text_dim))
                    .children(
                        open_words
                            .map(|w| div().flex_none().text_color(hsla(ui.ring_done)).child(w)),
                    )
                    .child(div().truncate().child(line)),
            );
        let lead = div()
            .flex_none()
            .w(px(LEAD))
            .flex()
            .justify_center()
            .when(open, |l| {
                l.child(div().size(px(DOT)).rounded_full().bg(hsla(ui.ring_done)))
            });
        div()
            .id(key.clone())
            .group(key.clone())
            .flex()
            .items_center()
            .gap(px(10.0))
            .h(px(SESSION_ROW))
            .mx(px(6.0))
            .px(px(EDGE - 6.0))
            .rounded(px(7.0))
            .cursor_pointer()
            .when(picked, |r| r.bg(hsla(ui.row_selected)))
            .when(!picked, |r| r.hover(move |s| s.bg(hsla(ui.side_hover))))
            .child(lead)
            .child(words)
            .child(self.hover_buttons(&key, &of, open, ui, cx))
            .on_click(cx.listener(move |g, _: &ClickEvent, window, cx| {
                g.clear_problem(cx);
                if window.modifiers().platform {
                    pick_toggle(&mut g.ticked, &clicked);
                    g.asking = None;
                    cx.notify();
                    return;
                }
                let (agent, project, id) = press.clone();
                match row_click(clicked.open) {
                    RowClick::Resume => g.resume_row(agent, project, id, window, cx),
                    RowClick::GoTo => g.go_to_row(agent, project, id, window, cx),
                }
            }))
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

    /// Under the pointer: ↻ and 🗑 (an open one: ↗), each with its tooltip; a scene's `hover_shot` shows them.
    fn hover_buttons(
        &self,
        row: &SharedString,
        of: &Of,
        open: bool,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> Div {
        let id = &of.2;
        let shown = self.hover_shot.as_deref() == Some(id.as_str());
        let button = |name: &str, glyph, tip, pressed| {
            self.hover_button(
                format!("sessions-{name}-{id}"),
                glyph,
                tip,
                pressed,
                of,
                ui,
                cx,
            )
        };
        let buttons = if open {
            vec![button("go", Icon::ArrowUpRight, "Go to tab", Pressed::Go)]
        } else {
            vec![
                button("resume", Icon::RotateCcw, "Resume", Pressed::Resume),
                button("delete", Icon::Trash, "Delete…", Pressed::Delete),
            ]
        };
        div()
            .flex_none()
            .flex()
            .gap(px(2.0))
            .when(!shown, |d| {
                d.invisible().group_hover(row.clone(), |s| s.visible())
            })
            .children(buttons)
    }

    /// One hover button: its click is its own, never the row's.
    #[allow(clippy::too_many_arguments)]
    fn hover_button(
        &self,
        id: String,
        glyph: Icon,
        tip: &'static str,
        pressed: Pressed,
        of: &Of,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let of = of.clone();
        let ink = if pressed == Pressed::Delete {
            ui.menu_danger
        } else {
            ui.text
        };
        div()
            .id(SharedString::from(id))
            .flex_none()
            .size(px(BUTTON))
            .rounded(px(6.0))
            .flex()
            .items_center()
            .justify_center()
            .hover(move |s| s.bg(hsla(ui.side_tab_hover)))
            .tooltip(move |_, cx| -> AnyView {
                cx.new(|_| fuxx_ui::components::tip::Tip(tip.into())).into()
            })
            .child(icon(glyph, px(GLYPH), hsla(ink)))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |g, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                g.clear_problem(cx);
                let (agent, project, id) = of.clone();
                match pressed {
                    Pressed::Resume => g.resume_row(agent, project, id, window, cx),
                    Pressed::Go => g.go_to_row(agent, project, id, window, cx),
                    Pressed::Delete => g.ask_one(agent, id, cx),
                }
            }))
    }

    /// Go to tab, outside this update (the workspace finds the tab; none: it resumes).
    pub(super) fn go_to_row(
        &self,
        agent: String,
        project: PathBuf,
        id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let workspace = self.workspace.clone();
        window.defer(cx, move |window, cx| {
            let _ = workspace.update(cx, |w, cx| w.go_to_session(&agent, project, id, window, cx));
        });
    }
}
