//! The cursor between paints: the glide, the breath's clock and the sparks in flight. Must not:
//! read the clock (every `Instant` is handed in) or paint.

use std::time::{Duration, Instant};

use fuxx_term::grid::GridSnapshot;

use crate::components::cursor_look::{self, Frames, Glide, PaintShape, Spark};

/// The screen the cursor is on, as its glide tells screens apart: a move onto another one
/// (the alternate screen, the view scrolled back, a resize, a clear) appears at once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Screen {
    pub(super) alt: bool,
    pub(super) offset: usize,
    pub(super) cols: usize,
    pub(super) rows: usize,
    pub(super) clears: u64,
}

impl Screen {
    pub(super) fn of(snap: &GridSnapshot) -> Self {
        Self {
            alt: snap.alt_screen,
            offset: snap.display_offset,
            cols: snap.cols,
            rows: snap.rows,
            clears: snap.clears,
        }
    }
}

/// Whether a breathing tick redraws: not while the breath holds at full strength after a
/// change (`cursor_look::HOLD`; the cursor looks the same), so steady output or typing costs
/// no idle repaints.
pub fn breath_redraw(since_change: Duration) -> bool {
    since_change >= cursor_look::HOLD
}

/// How long the breathing timer sleeps, `since_change` after the cursor last changed: to the
/// end of the hold while it lasts (it draws nothing new before then), else to the breath's next
/// frame (`cursor_look::breath_wait`, on the breath's clock, which starts as the hold ends).
pub fn breath_sleep(since_change: Duration) -> Duration {
    match cursor_look::HOLD.checked_sub(since_change) {
        Some(left) if !left.is_zero() => left,
        _ => cursor_look::breath_wait(since_change - cursor_look::HOLD),
    }
}

/// The cursor's motion between paints (M11f): the cell and screen it was last painted on, its
/// glide, when it last changed (the breath holds after), the sparks in flight and how many
/// keystrokes sparked (each burst's seed). Shared by the view and its canvas.
pub struct CursorMotion {
    /// The cell it was last painted on; `None` while hidden.
    cell: Option<(usize, usize)>,
    /// The screen of that cell.
    screen: Screen,
    pub(super) glide: Option<Glide>,
    /// When the cursor last moved, the program wrote or you typed.
    pub changed: Instant,
    pub(super) sparks: Vec<Spark>,
    seed: u64,
    /// Where it was last drawn (cells) and its shape, while live: where sparks start.
    pub(super) drawn: Option<((f32, f32), PaintShape)>,
    /// The redraws its last paint asked for.
    pub frames: Frames,
    /// Whether the last paint was focused in the key window.
    was_live: bool,
    /// Whether the last paint's glow could breathe (glow on, a blinking cursor, motion on).
    was_glowing: bool,
}

impl CursorMotion {
    pub fn new(now: Instant) -> Self {
        Self {
            cell: None,
            screen: Screen::default(),
            glide: None,
            changed: now,
            sparks: Vec::new(),
            seed: 0,
            drawn: None,
            frames: Frames::None,
            was_live: false,
            was_glowing: false,
        }
    }

    /// A burst of sparks off where the cursor was last drawn (cells `cw` by `lh`), for a
    /// typed key; nothing while it isn't drawn.
    pub fn spark(&mut self, cw: f32, lh: f32, now: Instant) {
        let Some(((x, y), shape)) = self.drawn else {
            return;
        };
        let ox = x * cw
            + match shape {
                PaintShape::Bar => cursor_look::BAR / 2.0,
                _ => cw / 2.0,
            };
        let oy = y * lh
            + match shape {
                PaintShape::Underline => lh - cursor_look::BAR / 2.0,
                _ => lh / 2.0,
            };
        self.seed += 1;
        let seed = self.seed;
        self.sparks
            .extend(cursor_look::sparks_for_key(seed, (ox, oy), now));
    }

    /// The glide, if one was set going.
    pub fn glide(&self) -> Option<Glide> {
        self.glide
    }

    /// How many sparks fly now.
    pub fn live_sparks(&self) -> usize {
        self.sparks.len()
    }

    /// How many keystrokes have sparked.
    pub fn spark_bursts(&self) -> u64 {
        self.seed
    }

    /// Focus or the key window came back: the cursor returns solid, not mid-breath.
    pub(super) fn note_live(&mut self, live: bool, now: Instant) {
        if live && !self.was_live {
            self.changed = now;
        }
        self.was_live = live;
    }

    /// The breath may run again (the glow, Animations or Reduce motion turned back on): it
    /// starts afresh, solid at first, rather than staying at rest until the next change.
    pub(super) fn note_glowing(&mut self, glowing: bool, now: Instant) {
        if glowing && !self.was_glowing {
            self.changed = now;
        }
        self.was_glowing = glowing;
    }

    /// The cursor is on `cell` (`None`: hidden) of `screen` at `now`: start a glide from where
    /// it is drawn when it moved and `glide` allows (`cursor_look::glide_from_now`; the rows
    /// moved counted between cells), and say where to draw it, in cells.
    pub(super) fn follow(
        &mut self,
        cell: Option<(usize, usize)>,
        screen: Screen,
        glide: bool,
        now: Instant,
    ) -> Option<(f32, f32)> {
        let screen_changed = std::mem::replace(&mut self.screen, screen) != screen;
        if !glide {
            self.glide = None;
        }
        let Some(to) = cell else {
            self.cell = None;
            self.glide = None;
            return None;
        };
        match self.cell {
            Some(from) if from != to || screen_changed => {
                self.changed = now;
                if glide {
                    let drawn = self.position(from, now);
                    self.glide = cursor_look::glide_from_now(
                        self.glide.as_ref(),
                        drawn,
                        to,
                        from.1.abs_diff(to.1),
                        screen_changed,
                        now,
                    );
                }
            }
            None => self.changed = now,
            Some(_) => {}
        }
        self.cell = Some(to);
        Some(self.position(to, now))
    }

    /// Where the cursor headed for (or on) `cell` is drawn at `now`.
    fn position(&self, cell: (usize, usize), now: Instant) -> (f32, f32) {
        self.glide
            .filter(|g| g.to == cell)
            .map_or((cell.0 as f32, cell.1 as f32), |g| g.position(now))
    }

    /// Whether a glide is still on its way at `now`.
    pub(super) fn gliding(&self, now: Instant) -> bool {
        self.glide
            .is_some_and(|g| g.position(now) != (g.to.0 as f32, g.to.1 as f32))
    }
}
