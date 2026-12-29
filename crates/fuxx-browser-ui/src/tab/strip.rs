//! The strip under a browser tab's bar: what its page asks, and the buttons that answer (`Return` and `Esc` too, while the
//! strip has the keyboard; it takes that only from the page). Must not: answer by itself, or move the person's focus from
//! anything but the page.

use std::ops::Range;

use gpui::{
    AnyElement, ClickEvent, Context, Div, Entity, FocusHandle, Focusable, FontWeight,
    HighlightStyle, KeyDownEvent, SharedString, Stateful, StyledText, Subscription, Window, div,
    prelude::*, px,
};

use fuxx_base::text::one_line;
use fuxx_browser::dialog::{Asks, Dialog, Reply};
use fuxx_ui::components::name_input::{NameInput, NameInputEvent};
use fuxx_ui::theme::tokens::text;
use fuxx_ui::theme::{UiColors, hsla};

use super::BrowserTab;

const MIN_H: f32 = 36.0;
const GAP: f32 = 9.0;
const BUTTON_H: f32 = 24.0;
const RADIUS: f32 = 6.0;
const INPUT_W: f32 = 200.0;
/// What the words get at least: with less beside them, the buttons go under them.
const WORDS_W: f32 = 280.0;
/// The most a question shows of its words.
const LINES: usize = 3;

/// A prompt's box.
struct Typed {
    input: Entity<NameInput>,
    _events: Subscription,
}

pub(super) struct Strip {
    /// What the page asks, as last heard.
    asked: Option<Dialog>,
    typed: Option<Typed>,
    focus: FocusHandle,
    /// The page had the keyboard when it asked: the strip takes it with the next frame, and the page has it back once
    /// answered.
    from_page: bool,
    moves: bool,
}

impl Strip {
    pub(super) fn new(focus: FocusHandle) -> Self {
        Self {
            asked: None,
            typed: None,
            focus,
            from_page: false,
            moves: false,
        }
    }
}

impl BrowserTab {
    /// The page asks something, or what it asked has been answered.
    pub(super) fn on_asked(&mut self, cx: &mut Context<Self>) {
        let asked = self.page().and_then(|p| p.dialog());
        let had = self.web.as_ref().is_some_and(|w| w.has_keyboard());
        self.set_asked(asked, had, cx);
    }

    fn set_asked(&mut self, asked: Option<Dialog>, page_had: bool, cx: &mut Context<Self>) {
        let strip = &mut self.strip;
        strip.from_page |= page_had && asked.is_some();
        strip.moves = strip.from_page;
        strip.asked = asked;
        strip.typed = None;
        cx.notify();
    }

    /// As if its page asked this (the UI screenshots).
    #[cfg(feature = "ui-shots")]
    pub fn show_asked(&mut self, asked: Option<Dialog>, cx: &mut Context<Self>) {
        self.set_asked(asked, true, cx);
    }

    /// What is typed in a prompt (the UI screenshots).
    #[cfg(feature = "ui-shots")]
    pub fn typed(&self, cx: &gpui::App) -> Option<String> {
        let typed = self.strip.typed.as_ref()?;
        Some(typed.input.read(cx).text().to_string())
    }

    pub fn asked(&self) -> Option<&Dialog> {
        self.strip.asked.as_ref()
    }

    fn answer(&mut self, reply: Reply) {
        // Only what is shown is answered: another question may be there already.
        if let Some(page) = self.page()
            && page.dialog() == self.strip.asked
        {
            page.reply(reply);
        }
    }

    /// OK: with what is typed, in a prompt.
    fn accept(&mut self, cx: &mut Context<Self>) {
        let typed = self.strip.typed.as_ref();
        let text = typed.map(|t| t.input.read(cx).text().to_string());
        self.answer(Reply::Accept(text));
    }

    /// The keyboard goes from the page to the strip, and back once the page asks nothing more.
    fn move_keyboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.strip.moves) {
            return;
        }
        if self.strip.asked.is_none() {
            self.strip.from_page = false;
        }
        let asks = self.strip.asked.is_some();
        cx.on_next_frame(window, move |this, window, cx| {
            let typed = this.strip.typed.as_ref().map(|t| t.input.focus_handle(cx));
            let strip = typed.unwrap_or_else(|| this.strip.focus.clone());
            if asks {
                if let Some(web) = &this.web {
                    web.give_keyboard_back();
                }
                strip.focus(window, cx);
            } else if this.strip.focus.contains_focused(window, cx) || window.focused(cx).is_none()
            {
                this.focus.focus(window, cx);
                this.wants_keyboard.set(true);
                cx.notify();
            }
        });
    }

    fn prompt_box(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.strip.typed.is_some() {
            return;
        }
        let input = cx.new(|cx| {
            let mut input = NameInput::new(text.to_string(), window, cx);
            input.bare();
            input.select_all();
            input
        });
        let events = cx.subscribe_in(&input, window, |this, input, event, window, cx| {
            match event {
                NameInputEvent::Confirm(_) => this.accept(cx),
                // Esc, and not a click somewhere else.
                NameInputEvent::Cancel if input.focus_handle(cx).is_focused(window) => {
                    this.answer(Reply::Dismiss);
                }
                NameInputEvent::Cancel => {}
            }
        });
        self.strip.typed = Some(Typed {
            input,
            _events: events,
        });
    }

    pub(super) fn strip(
        &mut self,
        ui: UiColors,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        self.move_keyboard(window, cx);
        let dialog = self.strip.asked.clone()?;
        if let Asks::Prompt { text } = &dialog.asks {
            self.prompt_box(text, window, cx);
        }
        let (words, bold) = said(&dialog);
        let semibold = HighlightStyle {
            font_weight: Some(FontWeight::SEMIBOLD),
            ..HighlightStyle::default()
        };
        let input = self.strip.typed.as_ref().map(|t| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .w(px(INPUT_W))
                .h(px(BUTTON_H))
                .px(px(8.0))
                .rounded(px(RADIUS))
                .border_1()
                .border_color(hsla(ui.focus_ring))
                .bg(hsla(ui.sidebar_background))
                .child(t.input.clone())
        });
        let answers = |reply: Reply| {
            cx.listener(move |this, _: &ClickEvent, _, _| this.answer(reply.clone()))
        };
        let stop = dialog.insists.then(|| {
            choice("dialog-stop", "Stop asking", false, ui).on_click(answers(Reply::Stop))
        });
        let cancel = (dialog.asks != Asks::Alert).then(|| {
            choice("dialog-cancel", "Cancel", false, ui).on_click(answers(Reply::Dismiss))
        });
        let ok = choice("dialog-ok", "OK", true, ui)
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.accept(cx)));
        Some(
            strip_row(ui)
                .track_focus(&self.strip.focus)
                .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| {
                    match e.keystroke.key.as_str() {
                        "enter" => this.accept(cx),
                        "escape" => this.answer(Reply::Dismiss),
                        _ => return,
                    }
                    cx.stop_propagation();
                }))
                .child(
                    div()
                        .flex_grow(1.0)
                        .flex_basis(px(WORDS_W))
                        .min_w(px(0.0))
                        .line_clamp(LINES)
                        .text_ellipsis()
                        .child(StyledText::new(words).with_highlights([(bold, semibold)])),
                )
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(px(GAP))
                        .ml_auto()
                        .children(input)
                        .children(stop)
                        .children(cancel)
                        .child(ok),
                )
                .into_any_element(),
        )
    }
}

/// A strip's row, for what is put in it.
pub(super) fn strip_row(ui: UiColors) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .flex_wrap()
        .gap(px(GAP))
        .min_h(px(MIN_H))
        .py(px(5.0))
        .pl(px(12.0))
        .pr(px(8.0))
        .bg(hsla(ui.panel))
        .border_b_1()
        .border_color(hsla(ui.panel_border))
        .text_size(px(text::NAME))
        .text_color(hsla(ui.text))
}

/// A strip's button; `main` is the one `Return` presses.
pub(super) fn choice(
    id: &'static str,
    label: &'static str,
    main: bool,
    ui: UiColors,
) -> Stateful<Div> {
    let (ink, fill, edge, hover) = if main {
        (ui.on_accent, ui.accent, ui.accent, ui.accent)
    } else {
        (ui.text, ui.panel, ui.panel_border, ui.panel_hover)
    };
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .h(px(BUTTON_H))
        .px(px(10.0))
        .rounded(px(RADIUS))
        .border_1()
        .border_color(hsla(edge))
        .bg(hsla(fill))
        .text_color(hsla(ink))
        .cursor_pointer()
        .hover(move |s| s.bg(hsla(hover)))
        .child(label)
}

/// What the strip says, and which part of it is who asks.
fn said(dialog: &Dialog) -> (SharedString, Range<usize>) {
    let title = dialog.title();
    let who = 0..title.len();
    (format!("{title} {}", one_line(&dialog.words)).into(), who)
}

#[cfg(test)]
#[path = "strip_tests.rs"]
mod tests;
