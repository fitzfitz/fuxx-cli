//! The cursor's breath and sparks between paints (its rules and painting are the kit's `text_cursor`). Must not: paint.

use super::TerminalView;
use fuxx_ui::components::cursor_look;
use fuxx_ui::components::cursor_look::Frames;
use fuxx_ui::components::cursor_prefs::{CursorFun, CursorPrefs};
use fuxx_ui::components::text_cursor::{breath_redraw, breath_sleep};
use gpui::{App, Context, Window};
use std::time::Instant;

impl TerminalView {
    /// Whether this terminal's window is the key one (the breathing glow runs only there).
    pub(super) fn key_window(&self, window: &Window) -> bool {
        #[cfg(feature = "ui-shots")]
        if self.shot_key_window.get() {
            return true;
        }
        window.is_window_active()
    }

    /// Start the breathing timer unless it runs. It sleeps through the hold (`breath_sleep`),
    /// then wakes only for the breath's frames (its level crossings, trough and peak) and
    /// redraws at each, while the last paint asked for it (`Frames::Breath`) and the terminal
    /// is focused in the key window. It stops, without a redraw, as soon as any of that ends,
    /// and by itself once the breath rests (after drawing that peak); the next paint that wants
    /// the breath again (any change ends the rest) starts it anew.
    pub(super) fn breathe(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.breathing {
            return;
        }
        self.breathing = true;
        let mut wait = breath_sleep(self.motion.borrow().changed.elapsed());
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(wait).await;
                let next = this
                    .update_in(cx, |this, window, cx| {
                        let motion = this.motion.borrow();
                        let go = motion.frames == Frames::Breath
                            && this.focus_handle.is_focused(window)
                            && this.key_window(window);
                        let since = motion.changed.elapsed();
                        drop(motion);
                        if !go {
                            this.breathing = false;
                            return None;
                        }
                        if breath_redraw(since) {
                            cx.notify();
                            if cursor_look::breath_rests(since - cursor_look::HOLD) {
                                this.breathing = false;
                                return None;
                            }
                        }
                        Some(breath_sleep(since))
                    })
                    .ok()
                    .flatten();
                match next {
                    Some(next) => wait = next,
                    None => break,
                }
            }
        })
        .detach();
    }

    /// A keystroke that types text (not Enter, arrows or ctrl-keys) sends sparks off the
    /// cursor, with Fun = Sparks and motion on.
    pub(super) fn spark(&mut self, bytes: &[u8], cx: &App) {
        if CursorPrefs::get(cx).fun != CursorFun::Sparks
            || !fuxx_ui::platform::reduce_motion::Motion::get(cx).animations
            || cx.reduce_motion()
            || self.disconnected
            || !is_typed_text(bytes)
        {
            return;
        }
        let Some(layout) = self.layout.get() else {
            return;
        };
        let (cw, lh) = (f32::from(layout.cell_width), f32::from(layout.line_height));
        self.motion.borrow_mut().spark(cw, lh, Instant::now());
    }
}

/// Whether a keystroke's bytes are text you typed (they spark): printable characters only,
/// not Enter, Tab, Backspace, escape sequences or ctrl-keys.
fn is_typed_text(bytes: &[u8]) -> bool {
    std::str::from_utf8(bytes).is_ok_and(|t| !t.is_empty() && !t.chars().any(char::is_control))
}

#[cfg(test)]
#[path = "cursor_tests.rs"]
mod tests;
