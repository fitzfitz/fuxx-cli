//! The rows that are more than a switch or a choice.

use std::path::Path;

use gpui::{App, ClickEvent, Context, Div, Stateful, div, prelude::*, px};

use super::choices::{self};
use super::rows::{SWITCH, button, choice_switch, option, row_button, switch, toggle};
use super::{EXPLANATION_SIZE, PreferencesView};
use crate::agent_settings::AgentSettings;
use crate::appearance::Appearance;
use crate::browser_settings::{BrowserSettings, OpenLinksIn};
use crate::restore::RestoreMode;
use crate::session_settings::SessionSettings;
use crate::settings_file::{self, SettingsFile, apply, write_setting};
use fuxx_agent::providers::Protocol;
use fuxx_ui::components::cursor_prefs::{CursorFun, CursorPrefs, CursorShapeSetting};
use fuxx_ui::platform::sounds::{self, SoundKey};
use fuxx_ui::theme::UiColors;
use fuxx_ui::theme::hsla;
use fuxx_ui::theme::tokens::text;

/// A sound row's link field.
const SOUND_FIELD: f32 = 200.0;

impl PreferencesView {
    /// "Show again": the sidebar shows the tips card, and remembers that.
    pub(super) fn show_tips_card(&mut self, cx: &mut Context<Self>) {
        if let Some(workspace) = self.workspace.upgrade() {
            workspace.update(cx, |workspace, cx| workspace.show_hint(cx));
        }
    }

    /// A sound's control (M11s, M11x): its switch, its link's field and ▶ (plays it).
    pub(super) fn sound_control(&self, key: SoundKey, ui: UiColors, cx: &Context<Self>) -> Div {
        let input = self.sound_inputs[key as usize].clone();
        let on_now = fuxx_ui::platform::sounds::SoundPrefs::get(cx).on[key as usize];
        // Empty: what goes in it, faint, until it's typed in.
        let empty = input.read(cx).text().is_empty();
        // The field is the input's own box; while it's empty, what goes in it lies over it, faint.
        let field = div()
            .relative()
            .w(px(SOUND_FIELD))
            .h(px(SWITCH))
            .flex()
            .items_center()
            .text_size(px(EXPLANATION_SIZE))
            .child(input)
            .when(empty, |f| {
                f.child(
                    div()
                        .absolute()
                        .left(px(10.0))
                        .top_0()
                        .h_full()
                        .flex()
                        .items_center()
                        .text_color(hsla(ui.text_faint))
                        .child(sounds::HINT),
                )
            });
        let play = div()
            .id(("sound-play", key as usize))
            .flex_none()
            .size(px(SWITCH))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(9.0))
            .bg(hsla(ui.row_active))
            .text_size(px(11.0))
            .text_color(hsla(ui.text_dim))
            .cursor_pointer()
            .hover(|s| s.bg(hsla(ui.row_hover)).text_color(hsla(ui.text)))
            .child("\u{25b6}")
            .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| sounds::play(key, cx)));
        // On / Off (2026-11-11, your call): off silences it and keeps its link.
        let toggle = toggle((key.switch_key(), 0usize), on_now, ui).on_click(cx.listener(
            move |_, _: &ClickEvent, _, cx| {
                let on = !fuxx_ui::platform::sounds::SoundPrefs::get(cx).on[key as usize];
                apply(cx, key.switch_key(), &sounds::switch_values(on));
            },
        ));
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(toggle)
            .child(field)
            .child(play)
    }

    /// "Show again"; greyed, with "Shown" beside it, while the card shows.
    pub(super) fn tips_card_button(&self, ui: UiColors, cx: &Context<Self>) -> Div {
        let dismissed = self.tips_dismissed;
        let button = row_button("tips-card", "Show again", ui)
            .text_color(hsla(if dismissed { ui.text } else { ui.text_faint }))
            .when(dismissed, |b| {
                b.hover(|s| s.bg(hsla(ui.row_hover)))
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.show_tips_card(cx)))
            });
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .when(!dismissed, |row| {
                row.child(
                    div()
                        .text_size(px(text::META))
                        .text_color(hsla(ui.text_faint))
                        .child("Shown"),
                )
            })
            .child(button)
    }
}

/// The size row: smaller, the size, bigger.
pub(super) fn size_row(ui: UiColors, cx: &Context<PreferencesView>) -> Div {
    let size_label = format!("{} pt", format_size(cx.global::<Appearance>().font_size));
    let step_button = |id: &'static str, label: &'static str, step: choices::FontStep| {
        button(id, ui)
            .child(label)
            .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                step_font_size(cx, step);
            }))
    };
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .child(step_button(
            "size-down",
            "\u{2212}",
            choices::FontStep::Smaller,
        ))
        .child(
            div()
                .min_w(px(56.0))
                .flex()
                .justify_center()
                .font_features(crate::sidebar::tabular())
                .child(size_label),
        )
        .child(step_button("size-up", "+", choices::FontStep::Bigger))
}

/// Ligatures on / off (a switch): rewrites the `font-feature` lines, keeping every other
/// feature.
pub(super) fn ligature_switch(ui: UiColors, cx: &Context<PreferencesView>) -> Stateful<Div> {
    let ligatures = choices::ligatures_on(&cx.global::<Appearance>().font_settings.features);
    toggle("ligatures", ligatures, ui).on_click(cx.listener(|_, _: &ClickEvent, _, cx| {
        let features = cx.global::<Appearance>().font_settings.features.clone();
        let on = !choices::ligatures_on(&features);
        apply(cx, "font-feature", &choices::feature_lines(&features, on));
    }))
}

/// Restore sessions: Off, Layout, or Layout + agents.
pub(super) fn restore_switch(ui: UiColors, cx: &Context<PreferencesView>) -> Div {
    let restore = cx.global::<SessionSettings>().restore;
    let restore_option = |id: &'static str, label: &'static str, mode: RestoreMode| {
        option(id, mode == restore, ui)
            .child(label)
            .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                if cx.global::<SessionSettings>().restore != mode {
                    // The default (agents) is the absence of the line.
                    let values = if mode == RestoreMode::default() {
                        vec![]
                    } else {
                        vec![mode.as_str().to_string()]
                    };
                    apply(cx, "session-restore", &values);
                }
            }))
    };
    switch(ui)
        .child(restore_option("restore-off", "Off", RestoreMode::Off))
        .child(restore_option(
            "restore-layout",
            "Layout",
            RestoreMode::Layout,
        ))
        .child(restore_option(
            "restore-agents",
            "Layout + agents",
            RestoreMode::Agents,
        ))
}

/// The cursor's shape when no program has chosen one: Bar, Underline, Hollow or Block.
pub(super) fn cursor_style_switch(ui: UiColors, cx: &Context<PreferencesView>) -> Div {
    let read = |cx: &App| CursorPrefs::get(cx).shape;
    choice_switch(
        "cursor-style",
        &CursorShapeSetting::ALL,
        CursorShapeSetting::label,
        read,
        choices::cursor_style_values,
        ui,
        cx,
    )
}

/// The cursor's Fun: Off, Trail or Sparks.
pub(super) fn cursor_fun_switch(ui: UiColors, cx: &Context<PreferencesView>) -> Div {
    let read = |cx: &App| CursorPrefs::get(cx).fun;
    choice_switch(
        "cursor-fun",
        &CursorFun::ALL,
        CursorFun::label,
        read,
        choices::cursor_fun_values,
        ui,
        cx,
    )
}

/// Where a clicked link opens: a split on the right, a tab in this pane, the default browser.
pub(super) fn open_links_switch(ui: UiColors, cx: &Context<PreferencesView>) -> Div {
    let read = |cx: &App| cx.global::<BrowserSettings>().open_links_in;
    choice_switch(
        "open-links-in",
        &OpenLinksIn::ALL,
        OpenLinksIn::label,
        read,
        choices::open_links_values,
        ui,
        cx,
    )
}

/// How new agent tabs talk to their agent: Terminal Agentic or ACP (M11av).
pub(super) fn agents_switch(ui: UiColors, cx: &Context<PreferencesView>) -> Div {
    let read = |cx: &App| cx.global::<AgentSettings>().protocol;
    choice_switch(
        "agent-protocol",
        &Protocol::ALL,
        Protocol::label,
        read,
        choices::agent_protocol_values,
        ui,
        cx,
    )
}

/// A size as written to the file: whole sizes without a trailing ".0" (14, not 14.0), others as-is.
pub(super) fn format_size(size: f32) -> String {
    // `Display` for f32 already omits ".0" for whole numbers and keeps the fraction otherwise.
    format!("{size}")
}

/// The View menu's Bigger, Smaller and Actual Size: write the new `font-size` as the
/// Preferences window does, so it applies to every session and is kept.
pub fn step_font_size(cx: &mut App, step: choices::FontStep) {
    let Some(path) = SettingsFile::path(cx) else {
        eprintln!("[fuxx] preferences: $HOME is unset, so there is no settings file to change");
        return;
    };
    let size = cx.global::<Appearance>().font_size;
    if let Err(err) = write_font_step(&path, size, step) {
        eprintln!("[fuxx] preferences: {err}");
        return;
    }
    settings_file::reload(cx);
}

/// Write the `font-size` that `step` from `size` gives to the settings file at `path`.
pub(super) fn write_font_step(
    path: &Path,
    size: f32,
    step: choices::FontStep,
) -> Result<(), String> {
    let size = choices::font_size_for(size, step);
    write_setting(path, "font-size", &[format_size(size)])
}
