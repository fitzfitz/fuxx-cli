//! Drawing the page's cards and rows, and the controls they share: a switch, a choice, a button.

use fuxx_ui::platform::sounds;
use fuxx_ui::settings::row::{OFF, ON, RowControl, SettingRow};
use fuxx_ui::theme::{UiColors, hsla};
use gpui::{AnyElement, ClickEvent, Context, Div, ElementId, Stateful, div, prelude::*, px};

use super::own_rows::Shape;
use super::pages::{Group, Row};
use super::{CARD_RADIUS, EXPLANATION_SIZE, PreferencesView, ROW_NAME_SIZE};
use crate::settings_file;

/// A row's name and explanation never narrower than this; the control wraps under them.
const WORDS_MIN: f32 = 200.0;
/// The on/off switch: its track and knob.
const TOGGLE_WIDTH: f32 = 38.0;
const TOGGLE_HEIGHT: f32 = 22.0;
const TOGGLE_KNOB: f32 = 16.0;
/// The size row's square buttons, and the tips card's button.
pub(super) const SIZE_ROW: f32 = 28.0;
/// A segmented control: options 24 px tall inside 2 px of padding and a 1 px border.
pub(super) const SWITCH: f32 = 30.0;
pub(super) const SWITCH_INSET: f32 = 2.0;

impl PreferencesView {
    /// A group's card: its rows, split by hairlines.
    pub(super) fn card(&self, group: &Group, ui: UiColors, cx: &Context<Self>) -> Div {
        let rows = group.rows.iter().filter(|row| row.is_shown(cx));
        div()
            .flex()
            .flex_col()
            .rounded(px(CARD_RADIUS))
            .border_1()
            .border_color(hsla(ui.card_border))
            .bg(hsla(ui.card))
            .children(rows.enumerate().map(|(i, &row)| {
                self.row(row, ui, cx)
                    .when(i > 0, |r| r.border_t_1().border_color(hsla(ui.divider)))
            }))
    }

    /// One row: the setting's name and its explanation (and what's wrong with it) at the left, its
    /// control at the right.
    fn row(&self, row: Row, ui: UiColors, cx: &Context<Self>) -> Div {
        let (control, problem) = match row {
            Row::Set(row) => (setting_control(row, ui, cx), None),
            Row::Own(own) => match own.shape {
                Shape::Whole(draw) | Shape::Bare(draw) => return div().child(draw(self, ui, cx)),
                Shape::Beside(draw) => (draw(self, ui, cx), (own.problem)(cx)),
            },
        };
        // At least `WORDS_MIN` wide: in a narrow panel the control goes under the words.
        let words = div()
            .flex_1()
            .min_w(px(WORDS_MIN))
            .flex()
            .flex_col()
            .gap(px(3.0))
            .child(div().text_size(px(ROW_NAME_SIZE)).child(row.label()))
            .when(!row.explanation().is_empty(), |w| {
                w.child(
                    div()
                        .text_size(px(EXPLANATION_SIZE))
                        .text_color(hsla(ui.text_dim))
                        .child(row.explanation()),
                )
            })
            .children(problem.map(|problem| {
                div()
                    .text_size(px(EXPLANATION_SIZE))
                    .text_color(hsla(match problem {
                        sounds::DOWNLOADING => ui.text_faint,
                        _ => ui.ring_waiting,
                    }))
                    .child(problem)
            }));
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(16.0))
            .gap_y(px(10.0))
            .px(px(16.0))
            .py(px(12.0))
            .child(words)
            .child(div().flex_none().ml_auto().child(control))
    }
}

/// A feature's switch or choice; a click sets it (`settings_file::choose`).
fn setting_control(
    row: &'static SettingRow,
    ui: UiColors,
    cx: &Context<PreferencesView>,
) -> AnyElement {
    let now = row.shown(cx);
    match row.control {
        RowControl::Switch(_) => {
            let track = toggle(row.key, now == ON, ui);
            // One that can't be turned (M11ab): shown off, faint, no click.
            if !row.can_change(cx) {
                return track.opacity(0.5).into_any_element();
            }
            let turn = move |_: &mut _, _: &ClickEvent, _: &mut _, cx: &mut Context<_>| {
                let turned = if row.current(cx) == ON { OFF } else { ON };
                settings_file::choose(cx, row, turned);
            };
            track.on_click(cx.listener(turn)).into_any_element()
        }
        RowControl::Choice(choice) => switch(ui)
            .children(choice.labels().into_iter().enumerate().map(|(i, label)| {
                option((row.key, i), i == now, ui)
                    .child(label)
                    .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                        // Clicking the option already chosen changes nothing.
                        if row.current(cx) != i {
                            settings_file::choose(cx, row, i);
                        }
                    }))
            }))
            .into_any_element(),
    }
}

/// A settings row's button ("Show again", "Show what's sent"): the caller adds its text colour and click.
pub(crate) fn row_button(id: &'static str, label: &'static str, ui: UiColors) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(SIZE_ROW + 2.0))
        .flex()
        .items_center()
        .px(px(14.0))
        .rounded(px(9.0))
        .bg(hsla(ui.row_active))
        .text_size(px(13.0))
        .child(label)
}

/// A switch (M11x): a 38 × 22 pt track, filled in the accent colour with its knob at the right
/// when on, grey with its knob at the left when off.
pub(crate) fn toggle(id: impl Into<ElementId>, on: bool, ui: UiColors) -> Stateful<Div> {
    let inset = (TOGGLE_HEIGHT - TOGGLE_KNOB) / 2.0;
    div()
        .id(id)
        .flex_none()
        .w(px(TOGGLE_WIDTH))
        .h(px(TOGGLE_HEIGHT))
        .px(px(inset))
        .flex()
        .items_center()
        .when(on, |t| t.justify_end())
        .rounded(px(TOGGLE_HEIGHT / 2.0))
        .bg(hsla(if on { ui.accent } else { ui.divider }))
        .cursor_pointer()
        .child(
            div()
                .size(px(TOGGLE_KNOB))
                .rounded(px(TOGGLE_KNOB / 2.0))
                .bg(hsla(if on { ui.on_accent } else { ui.text_dim })),
        )
}

/// The box a switch's options sit in, side by side, only as wide as they are.
pub(crate) fn switch(ui: UiColors) -> Div {
    div()
        // The control column would otherwise stretch it to its width.
        .self_start()
        .flex_none()
        .h(px(SWITCH))
        .flex()
        .flex_row()
        .p(px(SWITCH_INSET))
        .gap(px(SWITCH_INSET))
        .rounded(px(6.0))
        .border_1()
        .border_color(hsla(ui.sidebar_border))
}

/// One option of a switch, filled when it is the current choice.
pub(crate) fn option(id: impl Into<ElementId>, current: bool, ui: UiColors) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(SWITCH - 2.0 * (1.0 + SWITCH_INSET)))
        .flex()
        .items_center()
        .px_3()
        .rounded(px(4.0))
        .text_color(hsla(if current { ui.text } else { ui.text_dim }))
        .when(current, |r| r.bg(hsla(ui.row_active)))
        .hover(|s| s.bg(hsla(ui.row_hover)))
        .cursor_pointer()
}

/// A small square push button (there is no built-in button widget).
pub(super) fn button(id: &'static str, ui: UiColors) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(SIZE_ROW))
        .rounded_md()
        .border_1()
        .border_color(hsla(ui.sidebar_border))
        .hover(|s| s.bg(hsla(ui.row_hover)))
        .cursor_pointer()
}
