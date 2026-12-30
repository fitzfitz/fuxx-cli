//! Drawing the popup.
//!
//! Must not: run git, or decide what a row does.

use fuxx_ui::theme::ActiveTheme;
use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;

use gpui::{
    AnyElement, Bounds, ClickEvent, Context, FontWeight, MouseDownEvent, Pixels, Window, canvas,
    div, prelude::*, px,
};

use crate::help_panel::render_group;
use crate::switcher::ROW_GAP;
use fuxx_git::branch_list::{self, Mark, Row};
use fuxx_git::branches::FetchMode;
use fuxx_ui::components::figures::tabular;
use fuxx_ui::components::overlay_panel;
use fuxx_ui::components::pick_rows::{
    PANEL_WIDTH, item_frame, item_row, list_max_height, name_cell,
};
use fuxx_ui::theme::UiColors;
use fuxx_ui::theme::hsla;
use fuxx_ui::theme::tokens::text;

use super::fetch::typed_text;
use super::{
    BranchSwitcher, BranchSwitcherEvent, Confirm, FetchState, Line, SelectNext, SelectPrev, Step,
};

pub(super) const PLACEHOLDER: &str = "type a branch name\u{2026}";
pub(super) const ORIGIN_HEADING: &str = "ORIGIN";
pub(super) const FETCH: &str = "Fetch";
/// The Fetch button's height (the palette's chips'), and the confirmation's buttons'.
pub(super) const BUTTON: f32 = 22.0;
pub(super) const CANCEL: &str = "Cancel";
pub(super) const SWITCH: &str = "Switch";

/// A folder's own name (`/` for the disk's top).
pub(super) fn folder_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "/".into())
}

/// A row's text at its right: its conflict count while it has one, else its mark.
pub(super) fn right_text(row: &Row) -> Option<String> {
    match row.conflict.filter(|&n| n > 0) {
        Some(n) => Some(branch_list::conflict_text(n)),
        None => branch_list::mark_text(&row.mark),
    }
}

impl BranchSwitcher {
    /// `Switch branch · <repo folder>` (the repo's name once it has been read).
    pub fn title(&self) -> String {
        match &self.snapshot {
            Some(s) => format!("Switch branch \u{b7} {}", folder_name(&s.root)),
            None => "Switch branch".into(),
        }
    }

    pub(super) fn render_line(
        &self,
        at: usize,
        line: &Line,
        ui: &UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let place = self.places.get(at).copied().flatten();
        let chosen = place == Some(self.selected);
        let row = match line {
            Line::OriginHeading => return render_group(ORIGIN_HEADING, at == 0, ui),
            Line::Typed(name) => {
                let text = typed_text(name);
                item_row(chosen, ui, None).child(name_cell(&text, &[], chosen))
            }
            Line::Row(i) => {
                let row = &self.rows[*i];
                let conflict = row.conflict.filter(|&n| n > 0);
                let positions = self.matches.get(at).map(Vec::as_slice).unwrap_or(&[]);
                let icon = (row.mark == Mark::Current)
                    .then(|| div().text_color(hsla(ui.text_faint)).child("\u{2713}"));
                // Not clickable (the current branch, a conflict): no hover fill.
                let frame = if place.is_some() {
                    item_row(chosen, ui, icon)
                } else {
                    item_frame(chosen, ui, icon)
                };
                frame
                    .when(conflict.is_some(), |el| el.text_color(hsla(ui.text_faint)))
                    .child(name_cell(&row.label, positions, chosen))
                    .when_some(right_text(row), |el, right| {
                        el.child(
                            div()
                                .flex_none()
                                .ml(px(8.0))
                                .text_size(px(text::META))
                                .font_features(tabular())
                                .text_color(hsla(ui.text_faint))
                                .child(right),
                        )
                    })
            }
        };
        let Some(place) = place else {
            return row.into_any_element();
        };
        // A click chooses it, as Enter does.
        row.id(("branch-row", at))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                if this.busy.is_some() || this.step != Step::List {
                    return;
                }
                this.selected = place;
                this.choose(cx);
            }))
            .into_any_element()
    }

    /// The Fetch button: dimmed and inert while a fetch runs, on the confirmation, or while git
    /// works on a choice.
    pub(super) fn fetch_button(&self, ui: &UiColors, cx: &mut Context<Self>) -> AnyElement {
        let running =
            self.fetch == FetchState::Running || self.busy.is_some() || self.step != Step::List;
        let hover = ui.panel_hover;
        let bounds = self.fetch_bounds.clone();
        div()
            .id("branch-fetch")
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .h(px(BUTTON))
            .px(px(10.0))
            .rounded(px(5.0))
            .border_1()
            .border_color(hsla(ui.panel_border))
            .text_size(px(text::META))
            .when(running, |b| b.text_color(hsla(ui.text_faint)))
            .when(!running, |b| {
                b.text_color(hsla(ui.text))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hsla(hover)))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.start_fetch(FetchMode::Button, cx)
                    }))
            })
            .child(FETCH)
            .child(
                canvas(move |b, _, _| bounds.set(Some(b)), |_, _, _, _| {})
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
            )
            .into_any_element()
    }

    /// The line under the box: what git is doing for a choice (faint), else its refusal or a
    /// typed name not found (in the failure colour).
    pub(super) fn note_line(&self, ui: &UiColors) -> Option<AnyElement> {
        let (text, colour) = match (&self.busy, &self.note) {
            (Some(busy), _) => (busy.clone(), ui.text_faint),
            (None, Some(note)) => (note.clone(), ui.ring_waiting),
            (None, None) => return None,
        };
        let bounds = self.note_bounds.clone();
        Some(
            div()
                .relative()
                .px(px(8.0))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(text::META))
                .text_color(hsla(colour))
                .child(text)
                .child(
                    canvas(move |b, _, _| bounds.set(Some(b)), |_, _, _, _| {})
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full(),
                )
                .into_any_element(),
        )
    }

    /// The confirmation step: its title, its warnings (a running program's with ⚠), then
    /// Cancel and Switch (the default, filled with the accent; dimmed and inert for a typed
    /// branch that would conflict, and both while the switch runs).
    pub(super) fn render_confirm(
        &self,
        confirm: &Confirm,
        ui: &UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let running = branch_list::running_line(self.programs_here());
        let idle = self.busy.is_none();
        let mut lines = confirm.lines.iter();
        let title = lines.next().cloned().unwrap_or_default();
        let warnings = lines.map(|line| {
            let warn = running.as_deref() == Some(line.as_str());
            div()
                .flex()
                .gap(px(6.0))
                .text_color(hsla(ui.text_dim))
                .when(warn, |l| {
                    l.child(div().text_color(hsla(ui.ring_waiting)).child("\u{26a0}"))
                })
                .child(line.clone())
        });
        let cancel = self
            .confirm_button(CANCEL, false, idle, self.cancel_bounds.clone(), ui)
            .when(idle, |b| {
                b.on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.escape(false, cx)))
            });
        let can_switch = idle && confirm.can_switch;
        let switch = self
            .confirm_button(SWITCH, true, can_switch, self.switch_bounds.clone(), ui)
            .when(can_switch, |b| {
                b.on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.start_switch(cx)))
            });
        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .px(px(8.0))
            .py(px(4.0))
            .child(div().font_weight(FontWeight::MEDIUM).child(title))
            .children(warnings)
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.0))
                    .pt(px(6.0))
                    .child(cancel)
                    .child(switch),
            )
            .into_any_element()
    }

    /// A confirmation button: `primary` filled with the accent; inert ones dimmed.
    pub(super) fn confirm_button(
        &self,
        label: &'static str,
        primary: bool,
        enabled: bool,
        bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
        ui: &UiColors,
    ) -> gpui::Stateful<gpui::Div> {
        let hover = ui.panel_hover;
        div()
            .id(label)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .h(px(BUTTON))
            .px(px(12.0))
            .rounded(px(5.0))
            .text_size(px(text::META))
            .map(|b| match (primary, enabled) {
                (true, true) => b.bg(hsla(ui.accent)).text_color(hsla(ui.on_accent)),
                (false, true) => b
                    .border_1()
                    .border_color(hsla(ui.panel_border))
                    .text_color(hsla(ui.text))
                    .hover(move |s| s.bg(hsla(hover))),
                (_, false) => b
                    .border_1()
                    .border_color(hsla(ui.panel_border))
                    .text_color(hsla(ui.text_faint)),
            })
            .when(enabled, |b| b.cursor_pointer())
            .child(label)
            .child(
                canvas(move |b, _, _| bounds.set(Some(b)), |_, _, _, _| {})
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
            )
    }
}

impl Render for BranchSwitcher {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = cx.theme().ui();
        let confirm = match &self.step {
            Step::Confirm(c) => Some(self.render_confirm(c, &ui, cx)),
            Step::List => None,
        };
        let rows: Vec<AnyElement> = match confirm {
            Some(_) => Vec::new(),
            None => self
                .lines
                .iter()
                .enumerate()
                .map(|(at, line)| self.render_line(at, line, &ui, cx))
                .collect(),
        };
        // After this frame is laid out (deferred past the draw), count the rows it shows.
        if confirm.is_none() && self.may_count() {
            cx.defer_in(window, |this, _, cx| this.count_conflicts(cx));
        }
        let has_origin = self.snapshot.as_ref().is_some_and(|s| s.has_origin);
        let status = self.status();
        let title = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .child(self.title()),
            )
            .when(has_origin, |t| t.child(self.fetch_button(&ui, cx)))
            .when_some(status.filter(|_| has_origin), |t, status| {
                t.child(
                    div()
                        .flex_initial()
                        .min_w(px(0.0))
                        .max_w(px(PANEL_WIDTH / 2.0))
                        .truncate()
                        .text_size(px(text::META))
                        .text_color(hsla(ui.text_faint))
                        .child(status),
                )
            });
        let header = div()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .px(px(8.0))
            .pt(px(2.0))
            .child(title)
            .child(
                div()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis_start()
                    .text_size(px(text::META))
                    .text_color(hsla(ui.text_faint))
                    .child(self.repo.label.clone()),
            );
        let empty = self.input.read(cx).text().is_empty();
        let field = overlay_panel::filter_box(&ui, &self.input, empty, PLACEHOLDER);
        let max_h = list_max_height(f32::from(window.viewport_size().height));
        let bounds = self.panel_bounds.clone();

        overlay_panel::shell(&ui, PANEL_WIDTH)
            .relative()
            .key_context("BranchSwitcher")
            .on_action(cx.listener(|this, _: &SelectPrev, _, cx| this.select_by(-1, cx)))
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.select_by(1, cx)))
            // The terminal under the panel gets neither its clicks nor its hover.
            .occlude()
            // A click outside closes it, except while git works on a choice.
            .on_mouse_down_out(cx.listener(|this, _: &MouseDownEvent, _, cx| {
                if this.busy.is_none() {
                    cx.emit(BranchSwitcherEvent::Cancel)
                }
            }))
            .child(header)
            .child(field)
            .when_some(self.note_line(&ui), |panel, note| panel.child(note))
            .when_some(confirm, |panel, confirm| panel.child(confirm))
            .when(!rows.is_empty(), |panel| {
                panel.child(
                    div()
                        .id("branch-rows")
                        .flex()
                        .flex_col()
                        .gap(px(ROW_GAP))
                        .max_h(px(max_h))
                        .overflow_y_scroll()
                        .track_scroll(&self.scroll)
                        .children(rows),
                )
            })
            .child(
                canvas(move |b, _, _| bounds.set(Some(b)), |_, _, _, _| {})
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
            )
    }
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;
