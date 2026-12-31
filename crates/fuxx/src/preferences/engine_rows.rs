//! The browser's engine in Settings (Browser 3): what fuxx says of a Chromium on its way, as every browser tab says it,
//! and which Chrome it is. Must not: decide any of it (`browser_host::engine` does).

use fuxx_ui::components::select::{Select, SelectRow, select};
use gpui::{AnyElement, App, ClickEvent, Context, div, prelude::*, px};

use super::font_menu::LOOK;
use super::own_rows::{OwnRow, Shape};
use super::rows::row_button;
use super::{Menu, PreferencesView};
use crate::browser_host::engine;
use fuxx_browser_ui::tab::engine_line_in_settings;
use fuxx_ui::theme::{UiColors, hsla};

/// The bar of every browser tab, while there is something to say.
pub(super) const CHROMIUM: OwnRow = OwnRow::new(
    "Getting Chromium",
    "",
    || vec!["chromium", "chrome", "download", "engine"],
    Shape::Whole(|_, ui, cx| line(ui, cx).unwrap_or_else(|| div().into_any_element())),
)
.shown_if(|cx| line(fuxx_ui::theme::ActiveTheme::theme(cx).ui(), cx).is_some());

pub(super) const BROWSER: OwnRow = OwnRow::new(
    "Browser",
    "Runs beside your own, without a window or your profile. A change waits until the Chromium tabs open now are closed.",
    || vec!["chromium", "chrome", "edge", "brave", "update"],
    Shape::Beside(|page, ui, cx| page.browser_dropdown(ui, cx)),
)
.named("Browser for Chromium tabs")
.shown_if(|cx| !engine::browsers(cx).is_empty());

fn line(ui: UiColors, cx: &App) -> Option<AnyElement> {
    let row = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(10.0))
        .px(px(16.0))
        .py(px(12.0));
    let line = engine_line_in_settings(row, ui, cx, |button, _, cx| engine::press(button, cx));
    line.map(IntoElement::into_any_element)
}

impl PreferencesView {
    /// The browsers' list, open (the UI screenshots).
    #[cfg(feature = "ui-shots")]
    pub(crate) fn show_browsers(&mut self, cx: &mut Context<Self>) {
        self.unfold(Menu::Browser, true, cx);
    }

    fn browser_dropdown(&self, ui: UiColors, cx: &Context<Self>) -> AnyElement {
        let browsers = engine::browsers(cx);
        let row = |label: &str| SelectRow {
            label: label.to_string().into(),
            face: None,
        };
        let chosen = browsers.iter().find(|b| b.chosen);
        let dropdown = Select {
            id: "browser-dropdown",
            chosen: row(chosen.map_or("", |b| &b.label)),
            open: self.menu == Some(Menu::Browser),
            look: LOOK,
        };
        let rows = || {
            let all = browsers.iter();
            all.map(|b| (row(&b.label), b.chosen)).collect()
        };
        let pick = cx.listener(|this, at: &usize, _, cx| {
            this.unfold(Menu::Browser, false, cx);
            engine::pick_browser(*at, cx);
        });
        let unfold = cx.listener(|this, open: &bool, _, cx| {
            this.unfold(Menu::Browser, *open, cx);
        });
        let update = engine::update_due(cx).then(|| {
            row_button("browser-update", "Update", ui)
                .cursor_pointer()
                .hover(|s| s.bg(hsla(ui.row_hover)))
                .on_click(|_: &ClickEvent, _, cx| engine::update(cx))
        });
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .children(update)
            .child(select(dropdown, ui, rows, unfold, pick))
            .into_any_element()
    }
}
