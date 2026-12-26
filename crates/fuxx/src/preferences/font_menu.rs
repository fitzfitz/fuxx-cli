//! The font: its dropdown and the list under it.

use fuxx_ui::components::popup::{self, Placement};
use gpui::{Anchor, ClickEvent, Context, Div, SharedString, Stateful, div, prelude::*, px};

use super::choices::DEFAULT_CHOICE;
use super::rows::SIZE_ROW;
use super::{PreferencesView, raised};
use crate::appearance::Appearance;
use crate::settings_file::apply;
use fuxx_ui::theme::UiColors;
use fuxx_ui::theme::hsla;

/// The font dropdown, and its list (at most `FONT_MENU_ROWS` rows show, then it scrolls).
const DROPDOWN_WIDTH: f32 = 200.0;
const FONT_MENU_WIDTH: f32 = 260.0;
const FONT_MENU_ROW: f32 = 28.0;
const FONT_MENU_ROWS: f32 = 8.0;

impl PreferencesView {
    pub(super) fn current_font(&self, a: &Appearance) -> String {
        current_font(&a.font_settings.families, &self.installed)
            .unwrap_or(DEFAULT_CHOICE)
            .to_string()
    }

    /// The family a font choice is drawn in (`Default`: the one it stands for).
    pub(super) fn family_of(&self, name: &str) -> SharedString {
        if name == DEFAULT_CHOICE {
            self.default_family.clone()
        } else {
            SharedString::from(name.to_string())
        }
    }

    /// The font: a pill with the font in use (in its face); a click opens the list under it.
    pub(super) fn font_dropdown(&self, ui: UiColors, cx: &Context<Self>) -> Stateful<Div> {
        let current = self.current_font(cx.global::<Appearance>());
        div()
            .id("font-dropdown")
            .relative()
            .w(px(DROPDOWN_WIDTH))
            .h(px(SIZE_ROW + 2.0))
            .px(px(12.0))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .rounded(px(9.0))
            .bg(hsla(ui.row_active))
            .hover(|s| s.bg(hsla(ui.row_hover)))
            .cursor_pointer()
            .text_size(px(13.0))
            .child(
                div()
                    .min_w(px(0.0))
                    .truncate()
                    .font_family(self.family_of(&current))
                    .child(current),
            )
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(hsla(ui.text_dim))
                    .child("\u{2304}"),
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.font_menu = !this.font_menu;
                cx.notify();
            }))
            .when(self.font_menu, |d| {
                d.child(
                    div()
                        .absolute()
                        .top(px(SIZE_ROW + 6.0))
                        .right_0()
                        .child(popup::placed(
                            Placement::here()
                                .anchor(Anchor::TopRight)
                                .snap(px(8.0))
                                .over(),
                            self.font_menu_list(ui, cx),
                        )),
                )
            })
    }

    /// The font list: Default first, each name in its own face; a pick closes it.
    pub(super) fn font_menu_list(&self, ui: UiColors, cx: &Context<Self>) -> Stateful<Div> {
        let selected = self.current_font(cx.global::<Appearance>());
        div()
            .id("font-menu")
            .occlude()
            .w(px(FONT_MENU_WIDTH))
            .max_h(px(FONT_MENU_ROWS * FONT_MENU_ROW + 10.0))
            .overflow_y_scroll()
            .p(px(4.0))
            .rounded(px(10.0))
            .bg(hsla(ui.panel))
            .border_1()
            .border_color(hsla(ui.panel_border))
            .shadow(vec![raised(ui)])
            .text_size(px(13.0))
            .text_color(hsla(ui.text))
            .children(self.fonts.iter().enumerate().map(|(i, name)| {
                let current = name.eq_ignore_ascii_case(&selected);
                let values: Vec<String> = if name == DEFAULT_CHOICE {
                    vec![]
                } else {
                    vec![name.clone()]
                };
                div()
                    .id(("font", i))
                    .h(px(FONT_MENU_ROW))
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(10.0))
                    .rounded(px(6.0))
                    .when(current, |r| r.bg(hsla(ui.row_active)))
                    .hover(|s| s.bg(hsla(ui.row_hover)))
                    .cursor_pointer()
                    .child(
                        div()
                            .min_w(px(0.0))
                            .truncate()
                            .font_family(self.family_of(name))
                            .child(name.clone()),
                    )
                    .when(current, |r| {
                        r.child(div().text_color(hsla(ui.accent)).child("\u{2713}"))
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.font_menu = false;
                        cx.notify();
                        apply(cx, "font-family", &values);
                    }))
            }))
    }
}

/// The font family in use: the first configured one that is installed (as `fonts::gpui_font`
/// picks it), or `None` for the default.
pub(super) fn current_font<'a>(families: &'a [String], installed: &[String]) -> Option<&'a str> {
    families
        .iter()
        .find(|f| installed.contains(f))
        .map(String::as_str)
}
