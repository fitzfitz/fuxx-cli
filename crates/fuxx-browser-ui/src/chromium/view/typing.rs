//! A person's keys in a Chromium page: straight to it (`keys`), through an input method while a field of the page is
//! written in, to its open menu first, and with the Mac's clipboard for ⌘C, ⌘X and ⌘V (text alone).
//! Must not: decide what a key is; `keys` and `menu` do.

use std::ops::Range;

use gpui::{
    Bounds, ClipboardItem, Context, EntityInputHandler, KeyDownEvent, KeyUpEvent,
    ModifiersChangedEvent, Pixels, Point, UTF16Selection, Window,
};
use serde_json::{Map, json};

use fuxx_browser::cdp::input::{Call, composing, typed};

use super::super::keys::{self, Does};
use super::super::menu::Key;
use super::PageView;
use crate::engine::{Engine, World};

impl PageView {
    /// A key went down while the page has the keyboard; whether it was its (or its menu's).
    pub fn key_down(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let key = &event.keystroke;
        if let Some(menu) = &mut self.menu {
            let types = key.key_char.as_deref();
            match menu.key(&key.key, types) {
                Key::Moved => cx.notify(),
                Key::Chosen(option) => self.closes_menu(Some(option), cx),
                Key::Closed => self.closes_menu(None, cx),
                Key::Kept => {}
            }
            return true;
        }
        match keys::down(key, event.is_held) {
            Does::Stays => return false,
            Does::Goes(calls) => self.sends(calls),
            Does::Copies(calls) => {
                self.sends(calls);
                self.copies(false, cx);
            }
            Does::Cuts(calls) => {
                self.sends(calls);
                self.copies(true, cx);
            }
            Does::Pastes(calls) => {
                self.sends(calls);
                self.pastes(cx);
            }
        }
        true
    }

    pub fn key_up(&mut self, event: &KeyUpEvent) {
        if self.menu.is_none() {
            self.page.input(keys::up(&event.keystroke));
        }
    }

    pub fn modifiers(&mut self, event: &ModifiersChangedEvent) {
        self.sends(keys::held(self.held, event.modifiers));
        self.held = event.modifiers;
    }

    fn sends(&self, calls: Vec<Call>) {
        for call in calls {
            self.page.input(call);
        }
    }

    /// What is selected goes to the Mac's clipboard, as the page would have it there.
    fn copies(&self, cuts: bool, cx: &mut Context<Self>) {
        let args = Map::from_iter([("cuts".to_string(), json!(cuts))]);
        let text = self
            .page
            .call(World::Fuxx, "return globalThis.fuxxCopies(cuts);", &args);
        let aside = self.aside.clone();
        cx.spawn(async move |_, cx| {
            let Ok(Ok(text)) = text.await else { return };
            let Some(text) = text.as_str().filter(|text| !text.is_empty()) else {
                return;
            };
            match aside {
                Some(aside) => drop(aside.replace(text.to_string())),
                None => {
                    let item = ClipboardItem::new_string(text.to_string());
                    cx.update(|cx| cx.write_to_clipboard(item));
                }
            }
        })
        .detach();
    }

    /// The clipboard's text goes to the page: to what it does with a paste, else into its field.
    fn pastes(&self, cx: &mut Context<Self>) {
        let text = match &self.aside {
            Some(aside) => Some(aside.borrow().clone()),
            None => cx.read_from_clipboard().and_then(|item| item.text()),
        };
        let Some(text) = text else { return };
        let args = Map::from_iter([("text".to_string(), json!(text))]);
        let left = self
            .page
            .call(World::Fuxx, "return globalThis.fuxxPastes(text);", &args);
        let page = self.page.clone();
        cx.spawn(async move |_, _| {
            if let Ok(Ok(left)) = left.await
                && left == json!(true)
            {
                page.input(typed(&text));
            }
        })
        .detach();
    }

    /// How long what the input method shows is, as it counts.
    fn marked_len(&self) -> usize {
        self.marked
            .as_deref()
            .map_or(0, |m| m.encode_utf16().count())
    }
}

/// What the page's field holds isn't known here, and an input method doesn't need it: only what it shows itself.
impl EntityInputHandler for PageView {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        _: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let marked: Vec<u16> = self.marked.as_deref()?.encode_utf16().collect();
        String::from_utf16(marked.get(range)?).ok()
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let end = self.marked_len();
        Some(UTF16Selection {
            range: end..end,
            reversed: false,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.as_ref().map(|_| 0..self.marked_len())
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        // It stays as it was shown.
        if let Some(marked) = self.marked.take() {
            self.page.input(typed(&marked));
        }
    }

    fn replace_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        _: &mut Context<Self>,
    ) {
        self.marked = None;
        self.page.input(typed(text));
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) {
        self.marked = (!text.is_empty()).then(|| text.to_string());
        let end = self.marked_len();
        self.page
            .input(composing(text, selected.unwrap_or(end..end)));
    }

    /// Where the input method shows what there is to choose from: under the field, or the place in it.
    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let field = self.field?;
        let from = self.in_window((field.x, field.y));
        let to = self.in_window((field.x, field.y + field.height));
        Some(Bounds::from_corners(from, to))
    }

    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }

    fn accepts_text_input(&self, _: &mut Window, _: &mut Context<Self>) -> bool {
        self.field.is_some() && self.menu.is_none()
    }
}
