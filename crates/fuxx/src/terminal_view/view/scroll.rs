//! The wheel and the page keys: the scrollback, the cards' column, or the program. Must not: select.

use super::TerminalView;
use super::mouse::mods;
use crate::terminal_view::actions::{ScrollPageDown, ScrollPageUp};
use alacritty_terminal::grid::Scroll;
use alacritty_terminal::term::TermMode;
use fuxx_term::mouse;
use fuxx_term::mouse::{Button, MouseAction};
use gpui::{Context, ScrollWheelEvent, TouchPhase, Window, px};

impl TerminalView {
    pub(super) fn on_scroll_wheel(
        &mut self,
        e: &ScrollWheelEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // M11ab: in card view the wheel scrolls the column (points; up is positive), unless the
        // program in the live box asked for the wheel and the pointer is over the box.
        let over_live = self.cards_on.get()
            && self
                .card_point_at(e.position)
                .is_some_and(|(_, _, live)| live);
        if self.cards_on.get()
            && !(over_live && mouse::wants_mouse(self.core.mode(), e.modifiers.shift))
        {
            let line_h = self.card_line_h.get();
            if line_h > 0.0 {
                let delta = f32::from(e.delta.pixel_delta(px(line_h)).y);
                let mut cards = self.cards.borrow_mut();
                cards.scroll = (cards.scroll + delta).clamp(0.0, cards.max_scroll);
                cx.notify();
            }
            return;
        }
        let line_height = match self.layout.get() {
            Some(layout) => f32::from(layout.line_height),
            None if self.cards_on.get() => self.card_line_h.get(),
            None => return,
        };
        if line_height <= 0.0 {
            return;
        }
        if e.touch_phase == TouchPhase::Started {
            self.scroll.reset();
        }
        let delta = f32::from(e.delta.pixel_delta(px(line_height)).y);
        let lines = self.scroll.push(delta, line_height);
        if lines == 0 {
            return;
        }
        // The blocks move (or the program has the wheel): the chip closes.
        self.hide_chip();
        let mode = self.core.mode();
        let shift = e.modifiers.shift;
        if mouse::wants_mouse(mode, shift) {
            let Some((_, _, col, row)) = self.point_at(e.position) else {
                return;
            };
            let wheel = if lines > 0 {
                Button::WheelUp
            } else {
                Button::WheelDown
            };
            for _ in 0..lines.unsigned_abs() {
                if let Some(bytes) = mouse::report(
                    wheel,
                    MouseAction::Press,
                    mods(&e.modifiers),
                    col,
                    row,
                    mode,
                ) {
                    self.report(&bytes);
                }
            }
        } else if mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) && !shift {
            self.report(&mouse::alt_scroll(lines));
        } else {
            self.core.scroll(Scroll::Delta(lines));
        }
        cx.notify();
    }

    pub(super) fn scroll_page_up(
        &mut self,
        _: &ScrollPageUp,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.scroll_page(Scroll::PageUp, cx);
    }

    pub(super) fn scroll_page_down(
        &mut self,
        _: &ScrollPageDown,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.scroll_page(Scroll::PageDown, cx);
    }

    /// Full-screen programs have no scrollback: let the key through to them instead.
    fn scroll_page(&mut self, scroll: Scroll, cx: &mut Context<Self>) {
        if self.core.mode().contains(TermMode::ALT_SCREEN) {
            cx.propagate();
            return;
        }
        // In card view the column scrolls, by a view's height (final review #6).
        if self.cards_on.get() {
            let mut cards = self.cards.borrow_mut();
            let up = matches!(scroll, Scroll::PageUp);
            cards.scroll =
                fuxx_terminal_ui::cards::page(cards.scroll, cards.view, cards.max_scroll, up);
            drop(cards);
            cx.notify();
            return;
        }
        self.core.scroll(scroll);
        cx.notify();
    }
}
