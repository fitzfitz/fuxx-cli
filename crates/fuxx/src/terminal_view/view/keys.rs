//! Typing and pasting: keystrokes to bytes, and the bytes to the program. Must not: decide what a mouse press does.

use super::{TerminalEvent, TerminalView};
use crate::terminal_view::actions::Paste;
use alacritty_terminal::term::TermMode;
use fuxx_term::keys;
use fuxx_workspace::actions::Copy;
use gpui::{ClipboardItem, Context, KeyDownEvent, Window};
use std::time::Instant;

impl TerminalView {
    /// Your own key or paste (not a script's, nor Rerun's paste): the chip closes and the picked
    /// block is dropped (M11l §4).
    pub(super) fn user_typed(&mut self) {
        self.hide_chip();
        self.chosen_block = None;
        // In card view the column goes back to its bottom, where the typing shows (M11ab).
        self.cards.borrow_mut().typed();
    }

    /// Type bytes as if from the keyboard: snaps to the bottom and counts as typing.
    pub fn type_bytes(&mut self, bytes: &[u8], cx: &mut Context<Self>) {
        self.input_bytes(bytes, cx);
    }

    /// Paste text, bracketed when the program asked for it.
    pub fn paste(&mut self, text: &str, cx: &mut Context<Self>) {
        let bracketed = self.core.mode().contains(TermMode::BRACKETED_PASTE);
        self.paste_with(text, bracketed, cx);
    }

    /// Paste text, bracketed exactly when `bracketed` (the mode as the caller read it).
    pub fn paste_with(&mut self, text: &str, bracketed: bool, cx: &mut Context<Self>) {
        self.send_paste(&keys::paste_bytes(text, bracketed), cx);
    }

    /// Send pasted bytes as input (a paste by script or Rerun: the chip and the picked block
    /// stay).
    pub(super) fn send_paste(&mut self, bytes: &[u8], cx: &mut Context<Self>) {
        self.input_bytes(bytes, cx);
        cx.notify();
    }

    pub(super) fn on_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keystroke = &event.keystroke;
        let m = &keystroke.modifiers;
        // A press (not a held key's repeats) of a key with a sound plays it (M11s).
        let pressed = !event.is_held;
        // ⌘Z / ⇧⌘Z at the shell's prompt: its own undo and redo (the 2026-11-24 chores).
        // (The prompt is asked only for a ⌘ key: it takes the terminal's lock.)
        if let Some(bytes) = keys::undo_key(
            &keystroke.key,
            m.platform,
            m.shift,
            m.alt,
            m.control,
            m.platform && self.core.prompt_ready(),
        ) {
            self.send_key_bytes(bytes, cx);
            return;
        }
        if let Some(bytes) =
            keys::mac_shortcut(&keystroke.key, m.platform, m.alt, m.control, m.shift)
        {
            if pressed {
                fuxx_ui::platform::sounds::press(bytes, cx);
            }
            self.send_key_bytes(bytes, cx);
            return;
        }
        if m.platform {
            return; // cmd-shortcuts belong to the app (cmd-q, cmd-t, ...)
        }
        // Option on a *character* key already composed a character into key_char (option-s = ß);
        // only named keys (arrows, backspace, enter, ...) get Alt-as-Meta treatment.
        let named_key = keystroke.key.chars().count() > 1;
        let app_cursor = self.core.mode().contains(TermMode::APP_CURSOR);
        let key_char = keystroke
            .key_char
            .as_deref()
            .map(|t| keys::with_capslock(t, window.capslock().on));
        if let Some(bytes) = keys::key_to_bytes(
            &keystroke.key,
            key_char.as_deref(),
            m.control,
            m.alt && named_key,
            m.shift,
            app_cursor,
        ) {
            if pressed {
                fuxx_ui::platform::sounds::press(&bytes, cx);
            }
            self.spark(&bytes, cx);
            self.send_key_bytes(&bytes, cx);
        }
    }

    /// What a keystroke does once it has bytes: write to the pty, tell the tracker, swallow the
    /// event. Held (disconnected): Enter asks for a reconnect, anything else is dropped.
    fn send_key_bytes(&mut self, bytes: &[u8], cx: &mut Context<Self>) {
        if self.disconnected && bytes == b"\r" {
            cx.emit(TerminalEvent::Reconnect);
        }
        self.user_typed();
        self.input_bytes(bytes, cx);
        cx.stop_propagation();
    }

    /// Input from the user or a script: write to the pty and tell the tracker it was typing.
    /// Held (disconnected): dropped, there is no program to take it.
    fn input_bytes(&mut self, bytes: &[u8], cx: &mut Context<Self>) {
        if self.disconnected {
            return;
        }
        #[cfg(feature = "ui-shots")]
        self.sent.extend_from_slice(bytes);
        self.core.input(bytes);
        // You typed: the breath holds.
        self.motion.borrow_mut().changed = Instant::now();
        self.hear_of_resize();
        if self.tracks_status()
            && let Some(status) = self.tracker.on_input(Instant::now())
        {
            self.status_changed(status, cx);
        }
        // Input snaps the view to the bottom and drops the selection: repaint even if the
        // program echoes nothing (the pane is cached, see `Workspace::render_panes`).
        cx.notify();
    }

    /// A mouse report (or wheel as arrows) for the program; dropped once disconnected.
    pub(super) fn report(&mut self, bytes: &[u8]) {
        if !self.disconnected {
            // (The scenes read the mouse reports with what was typed.)
            #[cfg(feature = "ui-shots")]
            self.sent.extend_from_slice(bytes);
            self.core.write(bytes);
        }
    }

    /// The menu's Paste: as ⌘V.
    pub fn paste_from_clipboard(&mut self, cx: &mut Context<Self>) {
        let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            return;
        };
        self.user_typed();
        self.paste(&text, cx);
    }

    /// The menu's Select All: the history and the screen.
    pub fn select_all(&mut self, cx: &mut Context<Self>) {
        self.core.select_all();
        cx.notify();
    }

    /// cmd-c: copy the selection; it stays selected.
    pub(super) fn copy(&mut self, _: &Copy, _window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = self.core.selection_text() {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    /// cmd-v: paste as user input (snaps to the bottom, clears the selection, counts as typing).
    pub(super) fn paste_clipboard(
        &mut self,
        _: &Paste,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            return;
        };
        self.user_typed();
        self.paste(&text, cx);
    }
}
