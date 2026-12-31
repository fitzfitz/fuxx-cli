//! The browser tab's bar: back, forward, reload or stop, the address field (or the page's title), and Point or draw a box. Must not: decide
//! what a press does; the tab does.

use gpui::{
    AnyElement, AnyView, ClickEvent, Context, SharedString, Window, canvas, div, prelude::*, px,
};

use alacritty_terminal::vte::ansi::Rgb;

use crate::settings::BrowserSettings;
use fuxx_ui::components::tip::Tip;
use fuxx_ui::icons::{Icon, glyph};
use fuxx_ui::theme::UiColors;
use fuxx_ui::theme::hsla;
use fuxx_ui::theme::tokens::size::TOOLBAR;
use fuxx_ui::theme::tokens::text;

use super::{BrowserTab, SuggestNext, SuggestPrev};

/// The bar's buttons, the field's height and its rounding.
const BUTTON: f32 = 24.0;
const BUTTON_GAP: f32 = 2.0;
const FIELD: f32 = 24.0;
const FIELD_RADIUS: f32 = 7.0;
const BAR_PAD: f32 = 6.0;
const PLACEHOLDER: &str = "Search or enter an address";

/// The bar's buttons' colours: (usable, not usable). A usable one is the text colour; one that
/// can't be used is that faint colour taken halfway to the bar's own, so the two can't be
/// mistaken (in a light theme the faint text is nearly as dark as the text). A control that
/// can't be used has no contrast floor; a usable one keeps well over the marks' 3:1.
pub(crate) fn button_colors(ui: &UiColors) -> (Rgb, Rgb) {
    (ui.text, fuxx_ui::theme::mix(ui.text_faint, ui.panel, 0.5))
}

/// One of the bar's buttons: its element id, glyph, tooltip and whether it can be used.
pub(super) struct BarButton {
    pub(super) id: &'static str,
    pub(super) kind: Icon,
    pub(super) tip: &'static str,
    pub(super) enabled: bool,
    /// What it does is going on.
    pub(super) on: bool,
}

impl BrowserTab {
    /// A button of the bar: its icon in the text colour, faint when it can't be used (so Back
    /// that works and Back that doesn't are told apart at a glance).
    fn button(
        &self,
        BarButton {
            id,
            kind,
            tip,
            enabled,
            on,
        }: BarButton,
        ui: UiColors,
        on_click: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (usable, unusable) = button_colors(&ui);
        let color = if enabled { usable } else { unusable };
        div()
            .id(id)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(BUTTON))
            .rounded(px(5.0))
            .child(glyph(kind, if on { ui.on_accent } else { color }))
            .when(on, |b| b.bg(hsla(ui.accent)))
            .when(enabled, |b| {
                b.cursor_pointer()
                    .when(!on, |b| b.hover(move |s| s.bg(hsla(ui.panel_hover))))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        on_click(this, window, cx)
                    }))
            })
            .tooltip(move |_, cx| -> AnyView { cx.new(|_| Tip(tip.into())).into() })
            .into_any_element()
    }

    /// The address field: the page's address (or the placeholder) until clicked, then the box
    /// being typed in.
    fn field(&self, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        let bounds = self.field_bounds.clone();
        let editing = self.editing.as_ref();
        let error = editing.and_then(|e| e.error.clone());
        let edge = match (editing.is_some(), error.is_some()) {
            (_, true) => ui.ring_waiting,
            (true, false) => ui.focus_ring,
            (false, false) => ui.panel_border,
        };
        let content: AnyElement = match editing {
            Some(editing) => {
                let empty = editing.input.read(cx).text().is_empty();
                div()
                    .relative()
                    .flex()
                    .flex_1()
                    .min_w(px(0.0))
                    .child(editing.input.clone())
                    .when(empty, |d| {
                        d.child(
                            div()
                                .absolute()
                                // Clear of the caret at the start (its width and 1 pt).
                                .left(px(fuxx_ui::components::cursor_look::PLACEHOLDER_IN))
                                .text_color(hsla(ui.text_dim))
                                .child(PLACEHOLDER),
                        )
                    })
                    .into_any_element()
            }
            None => {
                let (text, color) = match self.shown.url.as_str() {
                    "" | "about:blank" => (PLACEHOLDER.to_string(), ui.text_dim),
                    url => (url.to_string(), ui.text),
                };
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .truncate()
                    .text_color(hsla(color))
                    .child(text)
                    .into_any_element()
            }
        };
        let field = div()
            .id("address-field")
            .flex()
            .w_full()
            .items_center()
            .h(px(FIELD))
            .px(px(10.0))
            .gap(px(8.0))
            .rounded(px(FIELD_RADIUS))
            .border_1()
            .border_color(hsla(edge))
            .bg(hsla(ui.sidebar_background))
            .text_size(px(text::NAME))
            // What is typed and the caret are drawn in it (`NameInput` takes the inherited
            // colour, which nothing above a browser tab sets).
            .text_color(hsla(ui.text))
            .key_context("AddressField")
            .when(editing.is_none(), |f| f.cursor_text())
            .on_click(
                cx.listener(|this, _: &ClickEvent, window, cx| this.start_editing(window, cx)),
            )
            .child(content)
            .when_some(error, |f, why| {
                f.child(
                    div()
                        .flex_none()
                        .max_w(px(260.0))
                        .truncate()
                        .text_size(px(text::META))
                        .text_color(hsla(ui.ring_waiting))
                        .child(why),
                )
            })
            .on_action(cx.listener(|this, _: &SuggestPrev, _, cx| this.choose(-1, cx)))
            .on_action(cx.listener(|this, _: &SuggestNext, _, cx| this.choose(1, cx)));
        // The field's own bounds (its edge included): the suggestions line up under them.
        div()
            .relative()
            .flex()
            .flex_1()
            .min_w(px(0.0))
            .child(field)
            .child(
                canvas(move |b, _, _| bounds.set(Some(b)), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            .into_any_element()
    }

    /// The bar: the buttons, then the field (or the page's title with the address bar off).
    pub(super) fn bar(&self, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        let address_bar = cx.global::<BrowserSettings>().address_bar;
        let s = self.shown.clone();
        let has_page = self.surface.is_some();
        let back = self.button(
            BarButton {
                id: "browser-back",
                kind: Icon::Back,
                tip: "Back",
                enabled: s.can_back,
                on: false,
            },
            ui,
            |this, _, cx| this.go(|p| p.back(), true, cx),
            cx,
        );
        let forward = self.button(
            BarButton {
                id: "browser-forward",
                kind: Icon::Forward,
                tip: "Forward",
                enabled: s.can_forward,
                on: false,
            },
            ui,
            |this, _, cx| this.go(|p| p.forward(), true, cx),
            cx,
        );
        let reload = if s.loading {
            self.button(
                BarButton {
                    id: "browser-stop",
                    kind: Icon::Stop,
                    tip: "Stop loading this page",
                    enabled: true,
                    on: false,
                },
                ui,
                |this, _, cx| this.go(|p| p.stop(), false, cx),
                cx,
            )
        } else {
            self.button(
                BarButton {
                    id: "browser-reload",
                    kind: Icon::Reload,
                    tip: "Reload this page",
                    enabled: has_page && !s.url.is_empty(),
                    on: false,
                },
                ui,
                |this, _, cx| this.go(|p| p.reload(), true, cx),
                cx,
            )
        };
        let middle: AnyElement = if address_bar {
            self.field(ui, cx)
        } else {
            div()
                .flex_1()
                .min_w(px(0.0))
                .px(px(6.0))
                .truncate()
                .text_size(px(text::NAME))
                .text_color(hsla(ui.text_dim))
                .child(SharedString::from(self.title()))
                .into_any_element()
        };
        let pick = self.button(self.pick_button(), ui, Self::toggle_pick, cx);
        div()
            .flex()
            .flex_none()
            .flex_row()
            .items_center()
            .w_full()
            .h(px(TOOLBAR))
            .px(px(BAR_PAD))
            .gap(px(BUTTON_GAP))
            .bg(hsla(ui.card))
            .border_b_1()
            .border_color(hsla(ui.card_border))
            .child(back)
            .child(forward)
            .child(reload)
            .child(div().w(px(4.0)).flex_none())
            .child(middle)
            .child(div().w(px(4.0)).flex_none())
            .child(pick)
            .into_any_element()
    }
}

#[cfg(test)]
#[path = "bar_tests.rs"]
mod tests;
