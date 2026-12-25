//! The terminal cursor's rules (M11f, spec note 58): which shape to draw, its colour, the
//! breathing glow, the glide between cells, the trail behind a glide and the sparks off a
//! keystroke. Pure: every function takes its `Instant`s and `Duration`s as arguments and never
//! reads the clock, so each rule is unit-tested. Drawing lives in the terminal view.

use std::f32::consts::TAU;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use alacritty_terminal::vte::ansi::{CursorShape, CursorStyle, Rgb};

use crate::components::cursor_prefs::CursorShapeSetting;
use crate::theme::{Theme, UiColors};
use fuxx_term::status::Status;

/// What the view paints. Not alacritty's `CursorShape`: the user's "Hollow" shape must not
/// collide with `CursorShape::HollowBlock`, which fuxx uses as the "no program has chosen"
/// marker (`CURSOR_UNSET`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaintShape {
    Bar,
    Underline,
    /// A 1 px outline of the cell.
    Hollow,
    Block,
    Hidden,
}

/// A bar's and an underline's thickness, pixels.
pub const BAR: f32 = 2.0;

/// How far a placeholder starts right of a beam caret at a field's start: the beam's width and
/// 1 pt, so the beam sits just before the words, never over the first letter (as a macOS
/// field's caret does; the lead designer, 2026-11-23).
pub const PLACEHOLDER_IN: f32 = BAR + 1.0;

/// A shape to paint and whether it breathes (the blinking flag of the program's choice, or
/// true for the user's setting; the Breathing glow setting still has the last word).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PaintStyle {
    pub shape: PaintShape,
    pub blinking: bool,
}

/// The style to paint. Any `HollowBlock` means no program chose a shape (programs cannot ask
/// for one; curses' `ESC [ ? 12 l` may clear its blinking flag but leaves the shape), so the
/// setting's shape is drawn, blinking. A real choice (`ESC [ n q`) is kept, flag included.
pub fn effective_style(term_style: CursorStyle, setting: CursorShapeSetting) -> PaintStyle {
    let shape = match term_style.shape {
        CursorShape::HollowBlock => {
            return PaintStyle {
                shape: match setting {
                    CursorShapeSetting::Bar => PaintShape::Bar,
                    CursorShapeSetting::Underline => PaintShape::Underline,
                    CursorShapeSetting::Hollow => PaintShape::Hollow,
                    CursorShapeSetting::Block => PaintShape::Block,
                },
                blinking: true,
            };
        }
        CursorShape::Beam => PaintShape::Bar,
        CursorShape::Underline => PaintShape::Underline,
        CursorShape::Block => PaintShape::Block,
        CursorShape::Hidden => PaintShape::Hidden,
    };
    PaintStyle {
        shape,
        blinking: term_style.blinking,
    }
}

/// The cursor's colour: the pane's status colour when it follows, else the theme's cursor.
pub fn cursor_color(status: Status, follows: bool, ui: &UiColors, theme: &Theme) -> Rgb {
    let own = theme.cursor.unwrap_or(theme.foreground);
    if !follows {
        return own;
    }
    match status {
        Status::Working => ui.ring_working,
        Status::Waiting => ui.ring_waiting,
        Status::Done => ui.ring_done,
        Status::Idle => own,
    }
}

/// How long the breath holds at full strength after the cursor changes.
pub const HOLD: Duration = Duration::from_millis(600);
/// The breath's period in milliseconds (1.6 s); `PERIOD`, `BREATH_PERIOD` and `BREATH_REST_AT`
/// all come from it.
const PERIOD_MS: u64 = 1600;
/// The breath's period in seconds, for the cosine (1600 / 1000, the same `f32` as `1.6`).
const BREATH_PERIOD: f32 = PERIOD_MS as f32 / 1000.0;
const BREATH_LOW: f32 = 0.35;

/// The breathing opacity: 1.0 while the cursor changed less than 0.6 s ago, then a cosine
/// between 1.0 and 0.35 with a 1.6 s period. `clock` is the time since the breath began, so
/// 0 is full, 0.8 s is the trough and 1.6 s is full again. The caller passes `clock` measured
/// from the end of the hold (`since_change - 600 ms`) so the breath starts smoothly at full.
/// 1.0 again once the breath rests (`breath_rests`).
pub fn breath_alpha(since_change: Duration, clock: Duration) -> f32 {
    if since_change < HOLD || breath_rests(clock) {
        return 1.0;
    }
    // Whole nanoseconds into the breath: exact however long the clock has run.
    let phase = breath_phase(clock) as f32 / BREATH_PERIOD;
    let mid = (1.0 + BREATH_LOW) / 2.0;
    mid + (1.0 - mid) * (TAU * phase).cos()
}

const GLIDE: Duration = Duration::from_millis(90);
const TRAIL_TAIL: Duration = Duration::from_millis(150);
const TRAIL_COPIES: usize = 5;
const MAX_GLIDE_ROWS: usize = 20;

/// A glide of the drawn cursor to a new cell. Positions are `(column, row)` in cells.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glide {
    pub from: (f32, f32),
    pub to: (usize, usize),
    pub start: Instant,
}

fn ease_out_cubic(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

impl Glide {
    /// Where the cursor is drawn at `now`: 90 ms, cubic ease-out, from `from` to `to`.
    pub fn position(&self, now: Instant) -> (f32, f32) {
        let t = now.saturating_duration_since(self.start).as_secs_f32() / GLIDE.as_secs_f32();
        let e = ease_out_cubic(t);
        (
            self.from.0 + (self.to.0 as f32 - self.from.0) * e,
            self.from.1 + (self.to.1 as f32 - self.from.1) * e,
        )
    }

    fn length(&self) -> f32 {
        let dx = self.to.0 as f32 - self.from.0;
        let dy = self.to.1 as f32 - self.from.1;
        (dx * dx + dy * dy).sqrt()
    }
}

/// The glide to a new cell, from where the cursor is drawn now (so a retarget mid-glide does
/// not jump). `None` means jump: more than 20 rows, a screen switch, or nowhere to go.
/// A glide already heading to `to` is kept as it is.
pub fn glide_from_now(
    current: Option<&Glide>,
    drawn: (f32, f32),
    to: (usize, usize),
    rows_moved: usize,
    screen_changed: bool,
    now: Instant,
) -> Option<Glide> {
    if screen_changed || rows_moved > MAX_GLIDE_ROWS {
        return None;
    }
    if let Some(g) = current.filter(|g| g.to == to) {
        return Some(*g);
    }
    if drawn == (to.0 as f32, to.1 as f32) {
        return None;
    }
    Some(Glide {
        from: drawn,
        to,
        start: now,
    })
}

/// The trail: 5 copies lagging behind the head along the path, each smaller and fainter,
/// as `(column, row, scale, alpha)`. They fade out over 150 ms once the glide ends, then the
/// list is empty. Empty too for a glide of 1 cell or less.
pub fn trail(glide: &Glide, now: Instant) -> Vec<(f32, f32, f32, f32)> {
    if glide.length() <= 1.0 {
        return Vec::new();
    }
    let elapsed = now.saturating_duration_since(glide.start);
    if elapsed >= GLIDE + TRAIL_TAIL {
        return Vec::new();
    }
    let fade = 1.0 - elapsed.saturating_sub(GLIDE).as_secs_f32() / TRAIL_TAIL.as_secs_f32();
    (1..=TRAIL_COPIES)
        .map(|i| {
            let lag = Duration::from_millis(12 * i as u64);
            let at = glide.start + elapsed.saturating_sub(lag);
            let (x, y) = glide.position(at);
            let k = i as f32 / (TRAIL_COPIES as f32 + 1.0);
            (x, y, 1.0 - 0.5 * k, (1.0 - k) * fade)
        })
        .collect()
}

const SPARK_LIFE: Duration = Duration::from_millis(350);
const SPARKS: usize = 6;

/// One spark: a dot flying out from `origin` (pixels) at `angle` radians for `reach` pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spark {
    pub origin: (f32, f32),
    pub angle: f32,
    pub reach: f32,
    pub start: Instant,
}

/// splitmix64: a small integer hash, so sparks are deterministic from a seed without `rand`.
fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Six sparks for a keystroke: angles spread round the circle (each nudged a little), reach
/// 6 to 14 px. The same seed gives the same sparks.
pub fn sparks_for_key(seed: u64, origin: (f32, f32), now: Instant) -> [Spark; SPARKS] {
    std::array::from_fn(|i| {
        let h = mix(seed ^ mix(i as u64 + 1));
        let jitter = ((h & 0xFFFF) as f32 / 65535.0 - 0.5) * 0.4;
        let reach = 6.0 + ((h >> 16) & 0xFFFF) as f32 / 65535.0 * 8.0;
        Spark {
            origin,
            angle: TAU * i as f32 / SPARKS as f32 + jitter,
            reach,
            start: now,
        }
    })
}

/// A spark's position (pixels) and alpha at `now`; `None` once its 350 ms are over.
pub fn spark_at(s: &Spark, now: Instant) -> Option<((f32, f32), f32)> {
    let elapsed = now.saturating_duration_since(s.start);
    if elapsed >= SPARK_LIFE {
        return None;
    }
    let t = elapsed.as_secs_f32() / SPARK_LIFE.as_secs_f32();
    let d = s.reach * ease_out_cubic(t);
    Some((
        (
            s.origin.0 + s.angle.cos() * d,
            s.origin.1 + s.angle.sin() * d,
        ),
        1.0 - t,
    ))
}

/// The opacity step between two breath frames (M11n): the largest one M11f's 20 fps took, at
/// the cosine's steepest point (0.325 · 2π / 1.6 s · 50 ms ≈ 0.0638).
pub const BREATH_STEP: f32 = 0.064;
/// The least time between two breath frames.
pub const BREATH_MIN: Duration = Duration::from_millis(50);
/// When the breath rests, on its own clock (after the hold): 188 breaths of 1.6 s, so at a
/// peak. From then on the cursor stays at full strength and nothing redraws.
pub const BREATH_REST_AT: Duration = Duration::from_millis(PERIOD_MS * 188);

/// The breath's period, for the schedule.
const PERIOD: Duration = Duration::from_millis(PERIOD_MS);
/// A frame due less than this ahead counts as reached (a timer that fires a little early
/// draws it, and the next wait aims at the frame after).
const BREATH_SLACK: f64 = 0.001;

/// Where `clock` is within its breath, in seconds from the breath's peak (0 to 1.6).
fn breath_phase(clock: Duration) -> f64 {
    (clock.as_nanos() % PERIOD.as_nanos()) as f64 / 1e9
}

/// The 22 times within a breath, in seconds from its peak, at which it is drawn: on the way
/// down each level `1.0 - k·BREATH_STEP` (k = 1..=10), the trough at 0.8 s, on the way up the
/// same levels the other way round, and the next peak at 1.6 s. Closed form of `breath_alpha`
/// solved for its clock: `P/(2π)·acos((α - mid)/amp)` falling, `P` minus that rising.
/// Worked out once: the breathing timer asks on every wake.
fn breath_marks() -> &'static [f64] {
    static MARKS: OnceLock<Vec<f64>> = OnceLock::new();
    MARKS.get_or_init(work_out_breath_marks)
}

fn work_out_breath_marks() -> Vec<f64> {
    let p = PERIOD.as_secs_f64();
    let low = f64::from(BREATH_LOW);
    let (mid, amp) = ((1.0 + low) / 2.0, (1.0 - low) / 2.0);
    let falling: Vec<f64> = (1..)
        .map(|k| 1.0 - f64::from(k) * f64::from(BREATH_STEP))
        .take_while(|level| *level > low)
        .map(|level| p / std::f64::consts::TAU * ((level - mid) / amp).acos())
        .collect();
    let mut marks = falling.clone();
    marks.push(p / 2.0);
    marks.extend(falling.iter().rev().map(|t| p - t));
    marks.push(p);
    marks
}

/// The time from `clock` (the breath's own clock, as `breath_alpha` takes it) to the next
/// frame: the next level crossing, trough or peak (`breath_marks`) in its direction of
/// travel, but at least `BREATH_MIN`. Rounded up to the nanosecond, so the timer lands on or
/// just after the crossing.
pub fn breath_wait(clock: Duration) -> Duration {
    let at = breath_phase(clock);
    let marks = breath_marks();
    let next = marks
        .iter()
        .copied()
        .chain([PERIOD.as_secs_f64() + marks[0]])
        .find(|m| *m > at + BREATH_SLACK)
        .expect("the next breath's first level is always ahead");
    Duration::from_nanos(((next - at) * 1e9).ceil() as u64).max(BREATH_MIN)
}

/// Whether the breath is at rest: `BREATH_REST_AT` or more on its clock with no change.
pub fn breath_rests(clock: Duration) -> bool {
    clock >= BREATH_REST_AT
}

/// How often the cursor needs a redraw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Frames {
    None,
    Breath,
    EveryFrame,
}

/// Frames are wanted only for a focused pane in the key window with motion allowed:
/// every frame while something moves, the breath's timer (`breath_wait`) for the breathing
/// glow alone. The view passes `glowing` false once the breath rests.
pub fn needs_frames(
    focused: bool,
    key_window: bool,
    motion: bool,
    glowing: bool,
    animating: bool,
) -> Frames {
    if !(focused && key_window && motion) {
        Frames::None
    } else if animating {
        Frames::EveryFrame
    } else if glowing {
        Frames::Breath
    } else {
        Frames::None
    }
}

#[cfg(test)]
#[path = "cursor_look_tests.rs"]
mod tests;
