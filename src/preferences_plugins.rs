//! The two controls of Settings → Plugins: the link field with its Install button, and the
//! list of installed plugins. Kept out of `preferences.rs`, which is already long.

use gpui::StatefulInteractiveElement;
use gpui::prelude::FluentBuilder;
use gpui::{
    ClickEvent, Context, Div, InteractiveElement, IntoElement, ParentElement, Styled, div, px,
};

use crate::appearance::Appearance;
use crate::plugin_settings::{self, Kind};
use crate::plugin_source::{Installed, parse_link};
use crate::plugin_store::Record;
use crate::plugins::{self, Busy, Plugins};
use crate::preferences::PreferencesView;
use crate::preferences::toggle;
use crate::terminal_view::hsla;
use crate::theme::UiColors;
use crate::ui_tokens::text;

/// What goes faint in the empty link field.
pub const FIELD_HINT: &str = "github.com/owner/repo";
/// Where "How to make a plugin" goes.
pub const MAKING_URL: &str = "https://github.com/fitzfitz/fuxx-cli#making-a-plugin";

const FIELD_WIDTH: f32 = 260.0;
const CONTROL_HEIGHT: f32 = 30.0;
const NAME_SIZE: f32 = 14.0;
const NOTE_SIZE: f32 = 12.0;

/// The text a busy plugin page shows in place of buttons.
pub fn busy_text(busy: &Busy) -> &'static str {
    match busy {
        Busy::Downloading => "Downloading\u{2026}",
        Busy::Checking => "Checking\u{2026}",
        Busy::Removing(_) => "Removing\u{2026}",
        Busy::Updating(_) => "Updating\u{2026}",
        Busy::Switching(_) => "Working\u{2026}",
    }
}

/// What a card says about a plugin that runs code.
pub const RUNS_A_PROGRAM: &str = "Runs a program";

/// The card's theme count; a plugin with no themes leaves it out.
pub fn themes_part(count: usize) -> Option<String> {
    (count > 0).then(|| themes_text(count))
}

/// "1 theme", "3 themes".
pub fn themes_text(count: usize) -> String {
    format!("{count} {}", if count == 1 { "theme" } else { "themes" })
}

/// The version as the card shows it: the plugin's own, plus the release it came from when that
/// reads differently (`1.0 (v1.0.2)`); a `v` tag for the same number adds nothing.
pub fn version_text(version: &str, installed: &Installed) -> String {
    let label = installed.label();
    if label == version || label == format!("v{version}") {
        version.to_string()
    } else {
        format!("{version} ({label})")
    }
}

/// The line under a plugin's settings (M11au): a change reaches new terminals only.
pub const SETTINGS_NOTE: &str = "New terminals get these settings.";

const NUMBER_FIELD_WIDTH: f32 = 72.0;

/// What a number field's text does when Enter is pressed or it is left.
#[derive(Debug, PartialEq)]
pub enum NumberEdit {
    /// A new number: keep it.
    Save(String),
    /// The number already kept.
    Keep,
    /// Not a number: the field goes back to the kept value.
    Revert,
}

/// What `typed` does to a number setting whose value is `current`.
pub fn number_edit(typed: &str, current: &str) -> NumberEdit {
    let typed = typed.trim();
    if !plugin_settings::is_number(typed) {
        NumberEdit::Revert
    } else if plugin_settings::same(Kind::Number, typed, current) {
        NumberEdit::Keep
    } else {
        NumberEdit::Save(typed.to_string())
    }
}

/// What leaving a number field does. `shown` is the text the page last put in it: while the
/// field still holds that, the user chose nothing, so nothing is saved, even when `current` has
/// changed meanwhile (a plugin update moved the default); the field then shows `current`.
pub fn number_left(typed: &str, shown: &str, current: &str) -> NumberEdit {
    if typed.trim() == shown.trim() {
        NumberEdit::Keep
    } else {
        number_edit(typed, current)
    }
}

/// The text to put in a number field showing `shown` once the kept value is `current`: none
/// when they match, or while the field has focus (the user may be typing).
pub fn field_refresh(shown: &str, current: &str, focused: bool) -> Option<String> {
    (!focused && shown != current).then(|| current.to_string())
}

/// A switch's value after a click.
pub fn flipped(value: &str) -> &'static str {
    if value == "on" { "off" } else { "on" }
}

/// A plugin's declared settings (M11au): a row each, its label at the left and a switch or a
/// number field at the right, then `SETTINGS_NOTE`. Dead and faint while `free` is false.
fn settings_rows(
    view: &PreferencesView,
    record: &Record,
    free: bool,
    ui: UiColors,
    cx: &Context<PreferencesView>,
) -> Div {
    let values = &cx.global::<Appearance>().plugin_values;
    let rows = record.settings.iter().filter_map(|s| {
        let current = plugin_settings::current(values, &record.id, s);
        let control = match s.kind {
            Kind::Bool => {
                let id = gpui::ElementId::Name(
                    format!("plugin-setting-{}-{}", record.id, s.name).into(),
                );
                let mut switch = toggle(id, current == "on", ui);
                if free {
                    let (plugin, setting) = (record.id.clone(), s.clone());
                    switch = switch.on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                        plugins::set_setting(&plugin, &setting, flipped(&current), cx)
                    }));
                } else {
                    switch = switch.opacity(0.45).cursor_default();
                }
                switch.into_any_element()
            }
            Kind::Number => match view.plugin_field(&record.id, &s.name) {
                Some(input) => div()
                    .w(px(NUMBER_FIELD_WIDTH))
                    .h(px(CONTROL_HEIGHT))
                    .flex()
                    .items_center()
                    .text_size(px(NOTE_SIZE))
                    .child(input)
                    .into_any_element(),
                // Not made yet (the page makes the fields as it draws): the value, plain.
                None => div()
                    .text_size(px(NOTE_SIZE))
                    .child(current)
                    .into_any_element(),
            },
            // Dropped when the records file is read; never drawn.
            Kind::Unknown => return None,
        };
        Some(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(16.0))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(NOTE_SIZE))
                        .text_color(hsla(ui.text))
                        .child(s.label.clone()),
                )
                .child(control),
        )
    });
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .pt(px(10.0))
        .border_t_1()
        .border_color(hsla(ui.divider))
        .children(rows)
        .child(
            div()
                .text_size(px(NOTE_SIZE))
                .text_color(hsla(ui.text_faint))
                .child(SETTINGS_NOTE),
        )
}

/// A button that does something while `enabled`; faint, with no hover and no click, otherwise.
pub(crate) fn action(
    label: String,
    enabled: bool,
    id: gpui::ElementId,
    ui: UiColors,
) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(CONTROL_HEIGHT))
        .flex()
        .items_center()
        .px(px(14.0))
        .rounded(px(9.0))
        .bg(hsla(ui.row_active))
        .text_size(px(13.0))
        .text_color(hsla(if enabled { ui.text } else { ui.text_faint }))
        .child(label)
        .when_enabled(enabled, ui)
}

trait WhenEnabled {
    fn when_enabled(self, enabled: bool, ui: UiColors) -> Self;
}

impl WhenEnabled for gpui::Stateful<Div> {
    fn when_enabled(self, enabled: bool, ui: UiColors) -> Self {
        if enabled {
            self.hover(|s| s.bg(hsla(ui.row_hover))).cursor_pointer()
        } else {
            self
        }
    }
}

/// The link field, the Install button, and the line under them (what is running, or how the
/// last thing went).
pub(crate) fn install_card(
    view: &PreferencesView,
    ui: UiColors,
    cx: &Context<PreferencesView>,
) -> Div {
    let state = cx.try_global::<Plugins>();
    let free = state.is_none_or(plugins::can_start);
    let empty = view.plugin_link.read(cx).text().is_empty();
    let field = div()
        .relative()
        .w(px(FIELD_WIDTH))
        .h(px(CONTROL_HEIGHT))
        .flex()
        .items_center()
        .text_size(px(NOTE_SIZE))
        .child(view.plugin_link.clone())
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
                    .child(FIELD_HINT),
            )
        });
    let link = view.plugin_link.clone();
    let mut install = action("Install".into(), free, "plugin-install".into(), ui);
    if free {
        install = install.on_click(cx.listener(move |_, _: &ClickEvent, window, cx| {
            let text = link.read(cx).text().to_string();
            plugins::install(&text, window, cx);
        }));
    }
    let line = match state {
        Some(Plugins {
            busy: Some(busy), ..
        }) => Some((busy_text(busy).to_string(), false)),
        Some(Plugins {
            message: Some(m), ..
        }) => Some((m.text.clone(), m.error)),
        _ => None,
    };
    div()
        .flex()
        .flex_col()
        .items_end()
        .gap(px(8.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(field)
                .child(install),
        )
        .children(line.map(|(line, error)| {
            div()
                .max_w(px(FIELD_WIDTH + 80.0))
                .text_size(px(NOTE_SIZE))
                .text_color(hsla(if error { ui.ring_waiting } else { ui.text_dim }))
                .child(line)
        }))
}

/// One installed plugin: what it is at the left, Update and Uninstall at the right.
fn plugin_card(
    view: &PreferencesView,
    index: usize,
    state: &Plugins,
    ui: UiColors,
    cx: &Context<PreferencesView>,
) -> Div {
    let record = &state.records[index];
    let free = plugins::can_start(state);
    let repo = parse_link(&record.repo);
    let mut meta = div()
        .flex()
        .flex_wrap()
        .gap_x(px(8.0))
        .text_size(px(NOTE_SIZE))
        .text_color(hsla(ui.text_dim));
    if let Some(repo) = repo {
        meta = meta.child(
            div()
                .id(("plugin-repo", index))
                .text_color(hsla(ui.accent))
                .cursor_pointer()
                .child(format!("github.com/{}", record.repo))
                .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| cx.open_url(&repo.page()))),
        );
    }
    meta = meta
        .children(themes_part(record.themes.len()))
        .when(record.runs_code(), |m| {
            m.child(
                div()
                    .text_color(hsla(ui.ring_waiting))
                    .child(RUNS_A_PROGRAM),
            )
        });
    let words = div()
        .flex_1()
        .min_w(px(220.0))
        .flex()
        .flex_col()
        .gap(px(3.0))
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(px(8.0))
                .child(div().text_size(px(NAME_SIZE)).child(record.name.clone()))
                .child(
                    div()
                        .text_size(px(NOTE_SIZE))
                        .text_color(hsla(ui.text_dim))
                        .child(version_text(&record.version, &record.installed)),
                ),
        )
        // The description on a line of its own: inside the wrapping row above it was one item as
        // wide as its whole sentence, so a long one ran under the switch and the buttons. Here it
        // has the column's width and wraps.
        .children(record.description.clone().map(|d| {
            div()
                .w_full()
                .text_size(px(NOTE_SIZE))
                .text_color(hsla(ui.text_dim))
                .child(d)
        }))
        .child(meta);

    // While this plugin is being changed its buttons give way to what is happening.
    let working = match &state.busy {
        Some(b @ (Busy::Removing(id) | Busy::Updating(id) | Busy::Switching(id)))
            if *id == record.id =>
        {
            Some(b)
        }
        _ => None,
    };
    let mut buttons = div().flex_none().flex().items_center().gap(px(8.0));
    if let Some(busy) = working {
        buttons = buttons.child(
            div()
                .text_size(px(NOTE_SIZE))
                .text_color(hsla(ui.text_dim))
                .child(busy_text(busy)),
        );
    } else {
        if record.runs_code() {
            let id = record.id.clone();
            let on = record.enabled;
            let mut switch = toggle(("plugin-switch", index), on, ui);
            if free {
                switch =
                    switch.on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                        plugins::set_enabled(&id, !on, cx)
                    }));
            } else {
                // Faint and dead while something else is running.
                switch = switch.opacity(0.45).cursor_default();
            }
            buttons = buttons.child(switch);
        }
        if let Some(newer) = state.updates.get(&record.id) {
            let id = record.id.clone();
            let mut update = action(
                format!("Update to {}", newer.label()),
                free,
                ("plugin-update", index).into(),
                ui,
            );
            if free {
                update = update.on_click(cx.listener(move |_, _: &ClickEvent, window, cx| {
                    plugins::update(&id, window, cx)
                }));
            }
            buttons = buttons.child(update);
        }
        let id = record.id.clone();
        let mut remove = action(
            "Uninstall".into(),
            free,
            ("plugin-uninstall", index).into(),
            ui,
        );
        if free {
            remove = remove.on_click(cx.listener(move |_, _: &ClickEvent, window, cx| {
                plugins::uninstall(&id, window, cx)
            }));
        }
        buttons = buttons.child(remove);
    }
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(16.0))
        .gap_y(px(10.0))
        .px(px(16.0))
        .py(px(12.0))
        .child(words)
        .child(buttons)
        // Its settings on their own line under the rest; a plugin without any looks as before.
        .when(!record.settings.is_empty(), |card| {
            card.child(settings_rows(view, record, free, ui, cx))
        })
}

/// The installed plugins, split by hairlines; or, with none, how to get one.
pub(crate) fn plugin_cards(
    view: &PreferencesView,
    ui: UiColors,
    cx: &Context<PreferencesView>,
) -> Div {
    let empty = Plugins::default();
    let state = cx.try_global::<Plugins>().unwrap_or(&empty);
    if state.records.is_empty() {
        return div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .px(px(16.0))
            .py(px(12.0))
            .child(
                div()
                    .text_size(px(text::META))
                    .text_color(hsla(ui.text_dim))
                    .child("No plugins yet. Paste a GitHub link above."),
            )
            .child(
                div()
                    .id("plugin-making")
                    .text_size(px(text::META))
                    .text_color(hsla(ui.accent))
                    .cursor_pointer()
                    .child("How to make a plugin")
                    .on_click(|_, _, cx| cx.open_url(MAKING_URL)),
            );
    }
    div()
        .flex()
        .flex_col()
        .children((0..state.records.len()).map(|i| {
            plugin_card(view, i, state, ui, cx)
                .when(i > 0, |c| c.border_t_1().border_color(hsla(ui.divider)))
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_shows_the_release_only_when_it_says_more() {
        let tag = |t: &str| Installed::Tag(t.into());
        assert_eq!(version_text("1.0.0", &tag("1.0.0")), "1.0.0");
        assert_eq!(version_text("1.0.0", &tag("v1.0.0")), "1.0.0");
        assert_eq!(version_text("1.0.0", &tag("v1.0.2")), "1.0.0 (v1.0.2)");
        assert_eq!(
            version_text("1.0.0", &Installed::Commit("abcdef0123".into())),
            "1.0.0 (abcdef0)"
        );
    }

    #[test]
    fn a_number_field_saves_numbers_and_puts_back_the_rest() {
        assert_eq!(number_edit("1.5", "3"), NumberEdit::Save("1.5".into()));
        assert_eq!(number_edit(" 2 ", "3"), NumberEdit::Save("2".into()));
        assert_eq!(number_edit("3", "3"), NumberEdit::Keep);
        // The same number written another way changes nothing either.
        assert_eq!(number_edit("3.0", "3"), NumberEdit::Keep);
        assert_eq!(number_edit("abc", "3"), NumberEdit::Revert);
        assert_eq!(number_edit("", "3"), NumberEdit::Revert);
        assert_eq!(number_edit("1e3", "3"), NumberEdit::Revert);
    }

    #[test]
    fn leaving_an_untouched_field_saves_nothing() {
        // The page put `3` in the field; a plugin update made the default 4 meanwhile.
        assert_eq!(number_left("3", "3", "4"), NumberEdit::Keep);
        assert_eq!(number_left(" 3 ", "3", "4"), NumberEdit::Keep);
        // Typed something: as Enter.
        assert_eq!(number_left("2", "3", "4"), NumberEdit::Save("2".into()));
        assert_eq!(number_left("4", "3", "4"), NumberEdit::Keep);
        assert_eq!(number_left("x", "3", "4"), NumberEdit::Revert);
    }

    #[test]
    fn a_field_takes_a_changed_value_unless_it_has_focus() {
        assert_eq!(field_refresh("3", "4", false), Some("4".to_string()));
        assert_eq!(field_refresh("3", "4", true), None);
        assert_eq!(field_refresh("3", "3", false), None);
    }

    #[test]
    fn a_switch_flips_on_and_off() {
        assert_eq!(flipped("on"), "off");
        assert_eq!(flipped("off"), "on");
    }

    #[test]
    fn themes_are_counted() {
        assert_eq!(themes_text(1), "1 theme");
        assert_eq!(themes_text(2), "2 themes");
    }
}
