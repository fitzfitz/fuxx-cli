//! The Theme group: a tile per theme.

use alacritty_terminal::vte::ansi::Rgb;
use gpui::{AnyElement, App, ClickEvent, Context, Div, div, prelude::*, px};

use super::choices::{self, DEFAULT_CHOICE};
use super::{EXPLANATION_SIZE, PreferencesView};
use crate::appearance::Appearance;
use crate::settings_file::apply;
use fuxx_ui::theme::UiColors;
use fuxx_ui::theme::hsla;

/// The theme tiles: four to a row, each with a small screen this tall.
const TILES_PER_ROW: usize = 4;
const TILE_SCREEN: f32 = 46.0;

/// `Default` and every theme, the plugin each came from, and each one's swatch: what the
/// Appearance page lists, read from the current appearance.
pub(super) fn theme_lists(cx: &App) -> (Vec<String>, Vec<Option<String>>, Vec<[Rgb; 8]>) {
    let appearance = cx.global::<Appearance>();
    let user_dir = appearance.user_theme_dir.clone();
    let plugin_themes = appearance.plugin_themes.clone();
    let plugin_names: Vec<String> = plugin_themes.iter().map(|t| t.name.clone()).collect();
    let themes = choices::theme_choices(
        &crate::appearance::user_theme_names(user_dir.as_deref()),
        &plugin_names,
    );
    // The plugin behind each plugin theme, in the order of `themes`.
    let theme_plugins = themes
        .iter()
        .map(|n| {
            plugin_themes
                .iter()
                .find(|t| &t.name == n)
                .map(|t| t.plugin.clone())
        })
        .collect();
    // As the app reads a theme name (`appearance::read_theme_text`).
    let read_theme =
        |name: &str| crate::appearance::read_theme_text(name, user_dir.as_deref(), &plugin_themes);
    let swatches = themes
        .iter()
        .map(|name| choices::swatch(&choices::choice_theme(name, &read_theme)))
        .collect();
    (themes, theme_plugins, swatches)
}

impl PreferencesView {
    pub(super) fn current_theme(&self, a: &Appearance) -> String {
        a.theme_name
            .clone()
            .unwrap_or_else(|| DEFAULT_CHOICE.to_string())
    }

    /// The themes as tiles, four to a row: each a small screen in its colours and its name; the
    /// one in use outlined in the accent colour, with a ✓.
    pub(super) fn theme_tiles(&self, ui: UiColors, cx: &Context<Self>) -> Div {
        let selected = self.current_theme(cx.global::<Appearance>());
        let blank = [Rgb { r: 0, g: 0, b: 0 }; 8];
        let tiles: Vec<AnyElement> = self
            .themes
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let current = name.eq_ignore_ascii_case(&selected);
                let colours = self.swatches.get(i).copied().unwrap_or(blank);
                let values: Vec<String> = if name == DEFAULT_CHOICE {
                    vec![]
                } else {
                    vec![name.clone()]
                };
                let screen = div()
                    .h(px(TILE_SCREEN))
                    .rounded(px(7.0))
                    .bg(hsla(colours[0]))
                    .px(px(8.0))
                    .py(px(7.0))
                    .flex()
                    .flex_col()
                    .justify_between()
                    .child(
                        div()
                            .w(px(46.0))
                            .h(px(4.0))
                            .rounded(px(2.0))
                            .bg(hsla(colours[1])),
                    )
                    .child(
                        div().flex().gap(px(3.0)).children(
                            colours[2..7]
                                .iter()
                                .map(|&c| div().size(px(9.0)).rounded(px(3.0)).bg(hsla(c))),
                        ),
                    );
                div()
                    .id(("theme-tile", i))
                    .flex_1()
                    .min_w(px(0.0))
                    .p(px(8.0))
                    .rounded(px(12.0))
                    .bg(hsla(ui.card))
                    .border_1()
                    .border_color(hsla(if current { ui.accent } else { ui.card_border }))
                    .when(!current, |t| t.hover(|s| s.bg(hsla(ui.card_hover))))
                    .cursor_pointer()
                    .child(screen)
                    .child(
                        div()
                            .mt(px(7.0))
                            .flex()
                            .justify_between()
                            .gap(px(4.0))
                            .text_size(px(EXPLANATION_SIZE))
                            .child(div().min_w(px(0.0)).truncate().child(name.clone()))
                            .when(current, |n| {
                                n.child(div().text_color(hsla(ui.accent)).child("\u{2713}"))
                            }),
                    )
                    .children(self.theme_plugins.get(i).cloned().flatten().map(|plugin| {
                        div()
                            .min_w(px(0.0))
                            .truncate()
                            .text_size(px(EXPLANATION_SIZE))
                            .text_color(hsla(ui.text_faint))
                            .child(plugin)
                    }))
                    .on_click(
                        cx.listener(move |_, _: &ClickEvent, _, cx| apply(cx, "theme", &values)),
                    )
                    .into_any_element()
            })
            .collect();
        let mut rows = div().flex().flex_col().gap(px(10.0));
        let mut tiles = tiles.into_iter().peekable();
        while tiles.peek().is_some() {
            let mut row = div().flex().gap(px(10.0));
            for _ in 0..TILES_PER_ROW {
                row = row.child(match tiles.next() {
                    Some(tile) => tile,
                    // The last row's empty places, sized as a tile is (its padding and
                    // border), keep the tiles their width.
                    None => div()
                        .flex_1()
                        .min_w(px(0.0))
                        .p(px(8.0))
                        .border_1()
                        .border_color(gpui::transparent_black())
                        .into_any_element(),
                });
            }
            rows = rows.child(row);
        }
        rows
    }
}
