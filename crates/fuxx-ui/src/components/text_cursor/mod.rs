//! The text cursor a terminal and the message box share (M11f): its settings and where it is
//! brought up to date before a paint. Its motion between paints is in `motion`, its shape and
//! painting in `paint`, the pure rules in `cursor_look`. Must not: know what the cells hold, or
//! read a setting itself (`CursorSettings` carries them).

mod motion;
mod paint;

use std::time::Instant;

use alacritty_terminal::vte::ansi::{CursorStyle, Rgb};

use fuxx_term::grid::{CellView, GridSnapshot};

pub use motion::{CursorMotion, breath_redraw, breath_sleep};
pub use paint::{CursorLook, paint_cursor_over, paint_cursor_under};

use crate::components::cursor_look::{self, PaintShape};
use crate::components::cursor_prefs::{CursorFun, CursorShapeSetting};
use crate::theme::Theme;
use motion::Screen;

/// What the canvas knows of the cursor before it paints (read in `render`).
#[derive(Clone, Copy)]
pub struct CursorSettings {
    pub setting: CursorShapeSetting,
    pub focused: bool,
    pub key_window: bool,
    /// The `animations` setting on and macOS Reduce motion off.
    pub motion: bool,
    pub glide: bool,
    pub glow: bool,
    pub fun: CursorFun,
    /// `cursor_look::cursor_color` for the session's status.
    pub color: Rgb,
}

impl CursorSettings {
    /// The cursor to paint over `snap` at `now`, with `motion` brought up to date (where it
    /// is, its glide, its sparks, the frames it needs next). `None` when there's no cursor.
    pub fn look(
        &self,
        snap: &GridSnapshot,
        theme: &Theme,
        motion: &mut CursorMotion,
        now: Instant,
    ) -> Option<CursorLook> {
        let live = self.focused && self.key_window;
        motion.note_live(live, now);
        let moving = live && self.motion;
        let c = snap
            .cursor
            .filter(|c| c.row < snap.rows && c.col < snap.cols);
        let style = c.map(|c| {
            cursor_look::effective_style(
                CursorStyle {
                    shape: c.shape,
                    blinking: c.blinking,
                },
                self.setting,
            )
        });
        let cell = c
            .filter(|_| style.is_some_and(|s| s.shape != PaintShape::Hidden))
            .map(|c| (c.col, c.row));
        let at = motion.follow(cell, Screen::of(snap), moving && self.glide, now);
        if !moving {
            motion.sparks.clear();
        }
        motion
            .sparks
            .retain(|s| cursor_look::spark_at(s, now).is_some());
        let trail = match motion.glide {
            Some(g) if moving && self.fun == CursorFun::Trail => cursor_look::trail(&g, now),
            _ => Vec::new(),
        };
        let animating = motion.gliding(now) || !trail.is_empty() || !motion.sparks.is_empty();
        if !animating {
            motion.glide = None;
        }
        let glowing = self.glow && style.is_some_and(|s| s.blinking) && at.is_some();
        motion.note_glowing(glowing && self.motion, now);
        // At rest (five minutes with no change, M11n) the glow stays, solid, with no frames.
        let since = now.saturating_duration_since(motion.changed);
        let resting = cursor_look::breath_rests(since.saturating_sub(cursor_look::HOLD));
        motion.frames = cursor_look::needs_frames(
            self.focused,
            self.key_window,
            self.motion,
            glowing && !resting,
            animating,
        );
        let (Some(c), Some(style), Some(at)) = (c, style, at) else {
            motion.drawn = None;
            return None;
        };
        let cells = cursor_cells(&snap.lines[c.row], c.col);
        if !live {
            motion.drawn = None;
            return Some(CursorLook::outline(c, cells, theme));
        }
        motion.drawn = Some((at, style.shape));
        let glow = glowing && self.motion;
        let alpha = if glow {
            cursor_look::breath_alpha(since, since.saturating_sub(cursor_look::HOLD))
        } else {
            1.0
        };
        let own = theme.cursor.unwrap_or(theme.foreground);
        Some(CursorLook {
            cell: (c.col, c.row),
            cells,
            at,
            shape: style.shape,
            color: self.color,
            text: if self.color == own {
                theme.cursor_text.unwrap_or(theme.background)
            } else {
                theme.background
            },
            alpha,
            glow,
            trail,
            sparks: motion
                .sparks
                .iter()
                .filter_map(|s| cursor_look::spark_at(s, now))
                .collect(),
        })
    }
}

/// How many cells the cursor at `col` of `line` covers: 2 on a wide character's left half
/// (the next cell its spacer), else 1.
pub fn cursor_cells(line: &[CellView], col: usize) -> usize {
    match (line.get(col), line.get(col + 1)) {
        (Some(c), Some(next)) if c.wide && next.spacer => 2,
        _ => 1,
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
