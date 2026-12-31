//! The rows that are more than a switch or a choice.

use std::path::Path;

use gpui::{AnyElement, App, ClickEvent, Context, Div, Stateful, div, prelude::*, px};

use super::choices;
use super::rows::{SWITCH, button, row_button, toggle};
use super::{EXPLANATION_SIZE, PreferencesView};
use crate::preferences_plugins;
use crate::settings_file::{self, SettingsFile, apply, write_setting};
use fuxx_ui::platform::sounds::{self, SoundKey};
use fuxx_ui::theme::UiColors;
use fuxx_ui::theme::hsla;
use fuxx_ui::theme::tokens::text;
use fuxx_ui::typeface::Typeface;

/// Draws a row, or its control.
type Draw = fn(&PreferencesView, UiColors, &Context<PreferencesView>) -> AnyElement;

/// A row that is more than a switch or a choice: the same texts, and how it is drawn.
pub(crate) struct OwnRow {
    pub label: &'static str,
    /// The short line under its name; may be empty.
    pub explanation: &'static str,
    /// Its name in the palette, where it stands without its section.
    pub palette_name: &'static str,
    /// The words the palette finds it by. A function, since some are only known as it runs (the agents' names).
    pub words: fn() -> Vec<&'static str>,
    /// What is wrong with it now, said under its words.
    pub problem: fn(&App) -> Option<&'static str>,
    /// Whether the page has it now.
    pub shown: fn(&App) -> bool,
    pub shape: Shape,
}

pub(crate) enum Shape {
    /// Its words at the left, this at the right.
    Beside(Draw),
    /// It draws the whole row.
    Whole(Draw),
    /// Its group's only row, drawn with no card round it.
    Bare(Draw),
}

impl OwnRow {
    pub(super) const fn new(
        label: &'static str,
        explanation: &'static str,
        words: fn() -> Vec<&'static str>,
        shape: Shape,
    ) -> Self {
        Self {
            label,
            explanation,
            palette_name: label,
            words,
            problem: |_| None,
            shown: |_| true,
            shape,
        }
    }

    /// Named so in the palette.
    pub(super) const fn named(mut self, name: &'static str) -> Self {
        self.palette_name = name;
        self
    }

    pub(super) const fn shown_if(mut self, shown: fn(&App) -> bool) -> Self {
        self.shown = shown;
        self
    }

    const fn with_problem(mut self, problem: fn(&App) -> Option<&'static str>) -> Self {
        self.problem = problem;
        self
    }
}

pub(super) const TIPS_CARD: OwnRow = OwnRow::new(
    "Tips card",
    "The welcome tips in the sidebar.",
    || vec!["tips", "welcome"],
    Shape::Beside(|page, ui, cx| page.tips_card_button(ui, cx).into_any_element()),
);

pub(super) const USAGE_PING_SENT: OwnRow = OwnRow::new(
    "What's sent",
    "The exact data of the next ping.",
    || vec!["usage ping", "telemetry", "privacy"],
    Shape::Beside(|_, ui, _| crate::usage_ping::show_button(ui).into_any_element()),
)
.named("What the usage ping sends");

/// Each installed agent's version and its Update button (M11bk); found by the agents' names too.
pub(super) const AGENT_VERSIONS: OwnRow = OwnRow::new(
    "Agent versions",
    "",
    || {
        let agents = fuxx_agent::providers::acp::updatable();
        let names = agents.into_iter().map(|(agent, _)| agent);
        ["update", "version", "newest", "npm"]
            .into_iter()
            .chain(names)
            .collect()
    },
    Shape::Whole(|page, _, _| page.agent_updates.clone().into_any_element()),
);

/// Each agent's accounts, each with its buttons (M11aw).
pub(super) const ACCOUNTS: OwnRow = OwnRow::new(
    "Agent accounts",
    "",
    || vec!["account", "login", "sign in", "api key"],
    Shape::Whole(|page, _, _| page.agents_page.clone().into_any_element()),
);

/// The sessions fuxx's agent tabs started, a row per agent (M11az).
pub(super) const AGENT_SESSIONS: OwnRow = OwnRow::new(
    "Sessions fuxx started",
    "",
    || vec!["sessions", "history", "transcript", "clean"],
    Shape::Whole(|page, _, _| page.agent_sessions.clone().into_any_element()),
);

pub(super) const THEME: OwnRow = OwnRow::new(
    "Theme",
    "",
    || vec!["theme", "colours", "dark", "light"],
    Shape::Bare(|page, ui, cx| page.theme_tiles(ui, cx).into_any_element()),
);

pub(super) const FONT: OwnRow = OwnRow::new(
    "Font",
    "Monospaced fonts installed on this Mac.",
    || vec!["font-family"],
    Shape::Beside(|page, ui, cx| page.font_dropdown(ui, cx).into_any_element()),
);

pub(super) const SIZE: OwnRow = OwnRow::new(
    "Size",
    "⌘+ and ⌘− change it too.",
    || vec!["font-size"],
    Shape::Beside(|_, ui, cx| size_row(ui, cx).into_any_element()),
)
.named("Font size");

pub(super) const LIGATURES: OwnRow = OwnRow::new(
    "Ligatures",
    "Joins pairs like != and => into one sign.",
    || vec!["font-feature"],
    Shape::Beside(|_, ui, cx| ligature_switch(ui, cx).into_any_element()),
);

/// The temp folders' size, Open folder and Clean (the temp-files chore).
pub(super) const TEMP_FILES: OwnRow = OwnRow::new(
    "Temp files",
    "Scratch files from your terminals and agents, a folder per tab. Clean removes the folders of tabs you've closed.",
    || vec!["temp", "tmp", "tmpdir", "scratch", "clean"],
    Shape::Beside(|page, _, _| page.temp_files.clone().into_any_element()),
);

/// What fuxx and its agents keep on disk, measured (M11be).
pub(super) const STORAGE: OwnRow = OwnRow::new(
    "On this Mac",
    "",
    || {
        vec![
            "disk", "storage", "space", "size", "worktree", "cache", "clean",
        ]
    },
    Shape::Whole(|page, _, _| page.storage.clone().into_any_element()),
);

pub(super) const SOUND_ENTER: OwnRow = OwnRow::new(
    "Enter",
    "When you press Enter in a terminal.",
    || vec!["sound-enter", "sound", "audio", "key"],
    Shape::Beside(|page, ui, cx| {
        page.sound_control(SoundKey::Enter, ui, cx)
            .into_any_element()
    }),
)
.named("Sound for Enter")
.with_problem(|cx| sounds::problem(SoundKey::Enter, cx));

pub(super) const SOUND_CTRL_C: OwnRow = OwnRow::new(
    "Ctrl + C",
    "When you press Ctrl + C in a terminal.",
    || vec!["sound-ctrl-c", "sound", "audio", "key"],
    Shape::Beside(|page, ui, cx| {
        page.sound_control(SoundKey::CtrlC, ui, cx)
            .into_any_element()
    }),
)
.named("Sound for Ctrl + C")
.with_problem(|cx| sounds::problem(SoundKey::CtrlC, cx));

pub(super) const SOUND_BANNER: OwnRow = OwnRow::new(
    "Banner sound",
    "Plays when fuxx shows a banner; never for what only goes to the 🔔 list.",
    || vec!["sound-banner", "sound", "audio", "notification", "banner"],
    Shape::Beside(|page, ui, cx| {
        page.sound_control(SoundKey::Banner, ui, cx)
            .into_any_element()
    }),
)
.with_problem(|cx| sounds::problem(SoundKey::Banner, cx));

/// The GitHub link field and its Install button (M11y).
pub(super) const PLUGIN_INSTALL: OwnRow = OwnRow::new(
    "Install a plugin",
    "Paste a repo link and press Enter.",
    || vec!["plugin", "github", "theme", "install"],
    Shape::Beside(|page, ui, cx| {
        preferences_plugins::install_card(page, ui, cx).into_any_element()
    }),
);

/// The installed plugins, each with its buttons (M11y).
pub(super) const PLUGIN_LIST: OwnRow = OwnRow::new(
    "Installed plugins",
    "",
    || vec!["plugin", "uninstall", "update"],
    Shape::Whole(|page, ui, cx| preferences_plugins::plugin_cards(page, ui, cx).into_any_element()),
);

/// The Telegram or Discord bot, its pairing and the setup guide (M11bh).
pub(super) const REMOTE: OwnRow = OwnRow::new(
    "Chat app",
    "",
    || vec!["telegram", "discord", "remote", "phone", "bot", "flying"],
    Shape::Whole(|page, _, _| page.remote_page.clone().into_any_element()),
);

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
    let size_label = format!("{} pt", format_size(Typeface::get(cx).size));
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
                .font_features(fuxx_ui::components::figures::tabular())
                .child(size_label),
        )
        .child(step_button("size-up", "+", choices::FontStep::Bigger))
}

/// Ligatures on / off (a switch): rewrites the `font-feature` lines, keeping every other
/// feature.
pub(super) fn ligature_switch(ui: UiColors, cx: &Context<PreferencesView>) -> Stateful<Div> {
    let ligatures = choices::ligatures_on(&Typeface::get(cx).settings.features);
    toggle("ligatures", ligatures, ui).on_click(cx.listener(|_, _: &ClickEvent, _, cx| {
        let features = Typeface::get(cx).settings.features.clone();
        let on = !choices::ligatures_on(&features);
        apply(cx, "font-feature", &choices::feature_lines(&features, on));
    }))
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
    let size = Typeface::get(cx).size;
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
