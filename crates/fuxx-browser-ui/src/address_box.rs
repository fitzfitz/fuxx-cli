//! File → Open Browser… (⇧⌘B): a box over the window for an address, with a line for why the last one couldn't be opened.
//! Must not: open the address; it tells who made it (`AddressBoxEvent`).

use fuxx_ui::components::name_input::{NameInput, NameInputEvent};
use fuxx_ui::components::overlay_panel;
use fuxx_ui::theme::tokens::text;
use fuxx_ui::theme::{ActiveTheme, hsla};
use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, MouseDownEvent, Subscription,
    Window, div, prelude::*, px,
};

const PANEL_WIDTH: f32 = 480.0;
const PLACEHOLDER: &str = "Address \u{2014} localhost:3000 or a URL";
const HINT: &str = "Enter open \u{b7} Esc close";

pub enum AddressBoxEvent {
    /// Enter: the address as typed (trimmed).
    Open(String),
    /// Escape, a click outside, or the box lost focus.
    Cancel,
}

/// The address box: a `NameInput` (so typing, accents and IME work as in the rename box) with
/// a line under it for why the last address couldn't be opened.
pub struct AddressBox {
    input: Entity<NameInput>,
    /// Why the address last entered was refused; cleared by the next edit.
    error: Option<String>,
    _input_events: Subscription,
    _input_changes: Subscription,
}

impl EventEmitter<AddressBoxEvent> for AddressBox {}

impl Focusable for AddressBox {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl AddressBox {
    /// `address`: the browser's current one (all of it selected, so typing replaces it), or
    /// empty.
    pub fn new(address: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| {
            let mut input = NameInput::new(address, window, cx);
            input.select_all();
            input
        });
        let input_events = cx.subscribe_in(&input, window, |_, _, event, _, cx| match event {
            NameInputEvent::Confirm(text) => cx.emit(AddressBoxEvent::Open(text.clone())),
            NameInputEvent::Cancel => cx.emit(AddressBoxEvent::Cancel),
        });
        let input_changes = cx.observe(&input, |this, _, cx| {
            if this.error.take().is_some() {
                cx.notify();
            }
        });
        Self {
            input,
            error: None,
            _input_events: input_events,
            _input_changes: input_changes,
        }
    }

    /// Say why the address can't be opened; the box stays for another try.
    pub fn show_error(&mut self, why: String, cx: &mut Context<Self>) {
        self.error = Some(why);
        cx.notify();
    }
}

impl Render for AddressBox {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = cx.theme().ui();
        let empty = self.input.read(cx).text().is_empty();
        let field = overlay_panel::filter_box(&ui, &self.input, empty, PLACEHOLDER);
        let line = match &self.error {
            // The waiting ring's colour: the theme's red.
            Some(why) => div().text_color(hsla(ui.ring_waiting)).child(why.clone()),
            None => div().text_color(hsla(ui.text_dim)).child(HINT),
        };
        overlay_panel::shell(&ui, PANEL_WIDTH)
            .key_context("AddressBox")
            // The terminal under the panel gets neither its clicks nor its hover.
            .occlude()
            .on_mouse_down_out(
                cx.listener(|_, _: &MouseDownEvent, _, cx| cx.emit(AddressBoxEvent::Cancel)),
            )
            .child(field)
            .child(line.px_1().text_size(px(text::META)))
    }
}
