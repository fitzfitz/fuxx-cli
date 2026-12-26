//! Drawing the page's cards and rows, and the controls they share: a switch, a choice, a button.

use gpui::{App, ClickEvent, Context, Div, ElementId, Stateful, div, prelude::*, px};

use super::own_rows::*;
use super::pages::{Control, Group, OnOff};
use super::{CARD_RADIUS, EXPLANATION_SIZE, PreferencesView, ROW_NAME_SIZE};
use crate::preferences_plugins;
use crate::settings_file::apply;
use crate::terminal_settings::TerminalSettings;
use fuxx_ui::platform::sounds::{self};
use fuxx_ui::theme::UiColors;
use fuxx_ui::theme::hsla;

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
        div()
            .flex()
            .flex_col()
            .rounded(px(CARD_RADIUS))
            .border_1()
            .border_color(hsla(ui.card_border))
            .bg(hsla(ui.card))
            .children(group.rows.iter().enumerate().map(|(i, &control)| {
                self.row(control, ui, cx)
                    .when(i > 0, |r| r.border_t_1().border_color(hsla(ui.divider)))
            }))
    }

    /// One row: the setting's name and its explanation (and a sound's problem) at the left, its
    /// control at the right.
    pub(super) fn row(&self, control: Control, ui: UiColors, cx: &Context<Self>) -> Div {
        // The list draws its own rows, each with its buttons.
        if control == Control::PluginList {
            return preferences_plugins::plugin_cards(self, ui, cx);
        }
        if control == Control::AgentUpdates {
            return div().child(self.agent_updates.clone());
        }
        if control == Control::AgentAccounts {
            return div().child(self.agents_page.clone());
        }
        if control == Control::AgentSessions {
            return div().child(self.agent_sessions.clone());
        }
        if control == Control::Storage {
            return div().child(self.storage.clone());
        }
        if control == Control::RemoteChat {
            return div().child(self.remote_page.clone());
        }
        let problem = match control {
            Control::Sound(key) => sounds::problem(key, cx),
            _ => None,
        };
        // At least `WORDS_MIN` wide: in a narrow panel the control goes under the words.
        let words = div()
            .flex_1()
            .min_w(px(WORDS_MIN))
            .flex()
            .flex_col()
            .gap(px(3.0))
            .child(div().text_size(px(ROW_NAME_SIZE)).child(control.label()))
            .when(!control.explanation().is_empty(), |w| {
                w.child(
                    div()
                        .text_size(px(EXPLANATION_SIZE))
                        .text_color(hsla(ui.text_dim))
                        .child(control.explanation()),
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
        let element = match control {
            Control::Theme => div().into_any_element(),
            Control::Font => self.font_dropdown(ui, cx).into_any_element(),
            Control::Size => size_row(ui, cx).into_any_element(),
            Control::Ligatures => ligature_switch(ui, cx).into_any_element(),
            Control::Restore => restore_switch(ui, cx).into_any_element(),
            Control::TipsCard => self.tips_card_button(ui, cx).into_any_element(),
            Control::UsagePingShow => crate::usage_ping::show_button(ui).into_any_element(),
            Control::CursorStyle => cursor_style_switch(ui, cx).into_any_element(),
            Control::CursorFun => cursor_fun_switch(ui, cx).into_any_element(),
            Control::OpenLinks => open_links_switch(ui, cx).into_any_element(),
            Control::Agents => agents_switch(ui, cx).into_any_element(),
            Control::TempFiles => self.temp_files.clone().into_any_element(),
            Control::TempKeep => crate::temp_files::keep_switch(ui, cx).into_any_element(),
            Control::AgentSessionsKeep => {
                crate::agent_sessions::keep_switch(ui, cx).into_any_element()
            }
            Control::Switch(s) => on_off_switch(s, ui, cx).into_any_element(),
            Control::Sound(key) => self.sound_control(key, ui, cx).into_any_element(),
            Control::PluginInstall => {
                preferences_plugins::install_card(self, ui, cx).into_any_element()
            }
            Control::PluginList
            | Control::AgentUpdates
            | Control::AgentAccounts
            | Control::AgentSessions
            | Control::Storage
            | Control::RemoteChat => div().into_any_element(),
        };
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(16.0))
            .gap_y(px(10.0))
            .px(px(16.0))
            .py(px(12.0))
            .child(words)
            .child(div().flex_none().ml_auto().child(element))
    }
}

/// A segmented choice for `key` (the shared shape of the choices below): one option per `all`, the one `read` from
/// the settings in use marked (the app's or the UI kit's); a click on another writes its `values`.
pub(crate) fn choice_switch<T: Copy + PartialEq + 'static>(
    key: &'static str,
    all: &[T],
    label: fn(T) -> &'static str,
    read: fn(&App) -> T,
    values: fn(T) -> Vec<String>,
    ui: UiColors,
    cx: &Context<PreferencesView>,
) -> Div {
    let now = read(cx);
    switch(ui).children(all.iter().copied().enumerate().map(|(i, c)| {
        option((key, i), c == now, ui)
            .child(label(c))
            .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                // Clicking the option already chosen changes nothing.
                if read(cx) != c {
                    apply(cx, key, &values(c));
                }
            }))
    }))
}

/// An on / off switch for `setting` (M11x): a click turns it the other way.
pub(super) fn on_off_switch(
    setting: OnOff,
    ui: UiColors,
    cx: &Context<PreferencesView>,
) -> Stateful<Div> {
    let on_now = setting.current(cx);
    if !switch_enabled(setting, cx.global::<TerminalSettings>().command_blocks) {
        // Disabled (M11ab): shown off, faint, no click.
        return toggle(setting.key(), false, ui).opacity(0.5);
    }
    toggle(setting.key(), on_now, ui).on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
        let on = !setting.current(cx);
        apply(cx, setting.key(), &setting.values(on));
        // Off forgets the days waiting at once, not at the next send (M11bg).
        if setting == OnOff::UsagePing && !on {
            crate::usage_ping::forget_days(cx);
        }
    }))
}

/// Whether a switch can be turned (M11ab): "Commands as cards" only while Command blocks is on
/// (`command_blocks`); every other switch always.
pub(super) fn switch_enabled(setting: OnOff, command_blocks: bool) -> bool {
    setting != OnOff::ShellCards || command_blocks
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
