//! The snow, pure: the season, where each flake is at a time, the drift's outline and height, the colours. Every
//! flake's path is a function of its index and the time, so a frame is computed, never stored.

use std::f32::consts::TAU;
use std::time::{Duration, Instant};

use alacritty_terminal::vte::ansi::Rgb;

/// The season, (month, day) to (month, day), both days in: Dec 1 to Jan 6.
pub const SEASON: ((u32, u32), (u32, u32)) = ((12, 1), (1, 6));
/// The UI screenshots' date unless a scene sets one: out of season, so no scene shows snow by surprise.
#[cfg(any(test, feature = "ui-shots"))]
pub const SHOTS_DATE: (u32, u32) = (7, 1);

/// About this many flakes in a 1000 × 800 pane; the count follows the pane's area, within `FEWEST..=MOST`.
const PER_800K_PX: f32 = 60.0;
const FEWEST: usize = 8;
const MOST: usize = 160;
/// A flake's radius (px) and fall speed (px a second).
const RADIUS: (f32, f32) = (1.0, 2.2);
const SPEED: (f32, f32) = (20.0, 50.0);
/// Its sideways sway: how far (px) and how fast (radians a second).
const SWAY: (f32, f32) = (6.0, 20.0);
const SWAY_RATE: (f32, f32) = (0.3, 0.8);
/// Its opacity.
const ALPHA: (f32, f32) = (0.45, 0.9);

/// The drift's full height (px) and how long it takes to get there (seconds since snow first showed this run). Chore
/// 2026-12-08: 22, so its tallest humps only just tuck under the agent box (20 above the pane's bottom), in 30 minutes.
pub const DRIFT_FULL: f32 = 22.0;
pub const DRIFT_GROW_SECS: f32 = 1800.0;

/// One flake in a frame: its centre (px from the pane's top-left), radius and opacity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flake {
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub alpha: f32,
}

/// Whether (month, day) is in `SEASON`.
pub fn in_season(month: u32, day: u32) -> bool {
    let ((from_m, from_d), (to_m, to_d)) = SEASON;
    (month, day) >= (from_m, from_d) || (month, day) <= (to_m, to_d)
}

/// Today's (month, day) by the machine's local date. (The screenshots read `date_for_shots` instead.)
#[cfg(not(feature = "ui-shots"))]
pub fn today() -> (u32, u32) {
    let ms = fuxx_base::clock::now_unix_ms();
    month_day(ms, fuxx_base::clock::utc_offset(ms))
}

/// The (month, day) `unix_ms` falls on, `utc_offset` seconds east of UTC.
pub fn month_day(unix_ms: u64, utc_offset: i64) -> (u32, u32) {
    let day = fuxx_base::dates::local_day((unix_ms / 1000) as i64, utc_offset);
    let (_, month, day) = fuxx_base::dates::civil_date(day);
    (month, day)
}

/// The screenshots' date: the one a scene set, else `SHOTS_DATE`.
#[cfg(any(test, feature = "ui-shots"))]
pub fn date_for_shots(set: Option<(u32, u32)>) -> (u32, u32) {
    set.unwrap_or(SHOTS_DATE)
}

/// How many flakes a `w` × `h` pane holds.
pub fn flake_count(w: f32, h: f32) -> usize {
    ((w * h / 800_000.0 * PER_800K_PX).round() as usize).clamp(FEWEST, MOST)
}

/// A number in 0..1 from a flake's index and what it's for (`salt`): the same every frame.
fn unit(index: usize, salt: u64) -> f32 {
    let mut z = (index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ salt.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 40) as f32 / (1u64 << 24) as f32
}

fn between((lo, hi): (f32, f32), at: f32) -> f32 {
    lo + (hi - lo) * at
}

fn radius(index: usize) -> f32 {
    between(RADIUS, unit(index, 3))
}

fn speed(index: usize) -> f32 {
    between(SPEED, unit(index, 2))
}

/// How long flake `index` takes to fall through an `h`-tall pane, top edge to bottom edge, before it comes round.
#[cfg(test)]
pub fn fall_period(index: usize, h: f32) -> f32 {
    (h + 2.0 * radius(index)) / speed(index)
}

/// The flakes of a `w` × `h` pane `t` seconds in.
pub fn flakes(w: f32, h: f32, t: f32) -> Vec<Flake> {
    (0..flake_count(w, h))
        .map(|i| {
            let r = radius(i);
            let fall = h + 2.0 * r;
            let y = (unit(i, 8) * fall + speed(i) * t).rem_euclid(fall) - r;
            let sway = between(SWAY, unit(i, 4))
                * (between(SWAY_RATE, unit(i, 5)) * t + unit(i, 6) * TAU).sin();
            let across = w + 2.0 * r;
            let x = (unit(i, 1) * across + sway).rem_euclid(across) - r;
            Flake {
                x,
                y,
                r,
                alpha: between(ALPHA, unit(i, 7)),
            }
        })
        .collect()
}

/// The drift's height `t` seconds after snow first showed: an even rise to `DRIFT_FULL`, then held.
pub fn drift_height(t: f32) -> f32 {
    DRIFT_FULL * (t / DRIFT_GROW_SECS).clamp(0.0, 1.0)
}

/// When snow first showed this run: every tab's drift is timed from it, so all show one level (chore 2026-12-08: a
/// tab of its own clock started from nothing). Wall time, not paused: it kept snowing while you were away.
#[derive(Clone, Copy, Debug, Default)]
pub struct DriftStart(Option<Instant>);

impl DriftStart {
    /// The seconds since the first ask (the first ask, at `now`, starts it).
    pub fn secs(&mut self, now: Instant) -> f32 {
        now.saturating_duration_since(*self.0.get_or_insert(now))
            .as_secs_f32()
    }
}

/// Whether (x, y) in a `w` × `h` pane lies in one of its bottom corners' `radius` squares, where the pane's card is
/// rounded and the snow would show past it (GPUI clips to rectangles).
pub fn in_corner(x: f32, y: f32, w: f32, h: f32, radius: f32) -> bool {
    y > h - radius && (x < radius || x > w - radius)
}

/// One hump of the drift: its centre's x, how high its top is above the pane's bottom, and its radius (its centre
/// sits `r - top` below the bottom, so only a low cap shows).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mound {
    pub x: f32,
    pub top: f32,
    pub r: f32,
}

/// The humps' radii (px): wide against their low caps, so the bank's top rolls gently.
const HUMP_RADIUS: (f32, f32) = (60.0, 120.0);
/// How high a hump's top reaches, as a share of the drift's height.
const HUMP_RISE: (f32, f32) = (0.6, 1.0);
/// The step between neighbouring humps' centres (px): short against their radii, so the dips between them stay
/// shallow (a dip is about `D² / 8r` below the lower top).
const HUMP_STEP: (f32, f32) = (28.0, 48.0);

/// The drift across a `w`-wide pane at `height`: overlapping wide humps from the left inset to the right one (the last
/// set flush right), each wholly `inset` clear of both sides (the card's rounded corners). Each low cap fades to
/// nothing at its edges, so the bank tapers at the ends by itself. None before it grows.
pub fn drift(w: f32, height: f32, inset: f32) -> Vec<Mound> {
    let room = w - 2.0 * inset;
    let mut humps: Vec<Mound> = Vec::new();
    if height <= 0.0 || room <= 0.0 {
        return humps;
    }
    for i in 0.. {
        let r = between(HUMP_RADIUS, unit(i, 11)).min(room / 2.0);
        let rise = height * between(HUMP_RISE, unit(i, 12));
        let x = match humps.last() {
            None => inset + r,
            Some(m) => m.x + between(HUMP_STEP, unit(i, 13)),
        };
        if x + r > w - inset {
            // The last one, flush right; narrower if it would reach back past the one before.
            let before = humps.last().map_or(inset, |m| m.x);
            let r = r.min(w - inset - before - 1.0);
            if r > 1.0 {
                humps.push(Mound {
                    x: w - inset - r,
                    top: rise.min(r),
                    r,
                });
            }
            break;
        }
        let r = r.min(x - inset);
        humps.push(Mound {
            x,
            top: rise.min(r),
            r,
        });
    }
    humps
}

/// The flakes' and the drift's colour: near-white on a dark page, a pale grey-blue on a light one (white wouldn't
/// show).
pub fn flake_rgb(dark_page: bool) -> Rgb {
    if dark_page {
        Rgb {
            r: 0xF4,
            g: 0xF7,
            b: 0xFB,
        }
    } else {
        Rgb {
            r: 0xB9,
            g: 0xC8,
            b: 0xDA,
        }
    }
}

/// How often the snow moves while it runs: 20 frames a second (30 cost 3.8 CPU points; the user chose 20).
pub const TICK_MS: u64 = 50;

/// The snow's own time: it counts only while running, so after a pause the flakes go on from where they stopped.
#[derive(Clone, Copy, Debug, Default)]
pub struct Clock {
    elapsed: Duration,
    since: Option<Instant>,
}

impl Clock {
    /// A stopped clock at 0.
    pub fn new() -> Self {
        Self::default()
    }

    /// Start counting from `now` (already running: nothing changes).
    pub fn run(&mut self, now: Instant) {
        self.since.get_or_insert(now);
    }

    /// Stop counting at `now`, keeping what was counted.
    pub fn stop(&mut self, now: Instant) {
        if let Some(since) = self.since.take() {
            self.elapsed += now.saturating_duration_since(since);
        }
    }

    /// The seconds counted up to `now`.
    pub fn secs(&self, now: Instant) -> f32 {
        let running = self
            .since
            .map_or(Duration::ZERO, |since| now.saturating_duration_since(since));
        (self.elapsed + running).as_secs_f32()
    }
}

/// Whether the snow's showing flipped since the last look; `was` remembers this one. (The agent tab is cached and
/// drops its page colour while it snows, so whoever draws the snow layer tells it when that changes.)
pub fn flipped(was: &mut bool, now: bool) -> bool {
    std::mem::replace(was, now) != now
}

/// Whether the snow moves on at a tick: it shows, motion is allowed, the window is in front, and it was drawn since
/// the last tick (a hidden or closed tab's snow isn't).
pub fn keeps_ticking(
    showing: bool,
    motion: bool,
    window_active: bool,
    drawn_since_last_tick: bool,
) -> bool {
    showing && motion && window_active && drawn_since_last_tick
}

#[cfg(test)]
#[path = "snow_tests.rs"]
mod tests;
