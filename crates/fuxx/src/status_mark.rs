//! Status marks (M11): the shape in front of every session, so its state reads by shape and
//! motion as well as by colour (also to colour-blind eyes):
//! - **Idle:** a hollow ring. In a sidebar row (M11i, `idle_mark`) it says one thing more: a
//!   filled dot while a program runs there but is quiet, a hollow ring at the shell's prompt.
//! - **Working:** a 270° arc that turns once every 1.2 s.
//! - **Waiting:** a solid dot with a halo that breathes, once every 1.6 s.
//! - **Done:** a solid dot with a check, which pops once when the agent finishes.
//!
//! Every mark reads one shared clock, `phase`: 0 to 1 over a 4.8 s beat, so the arc's four turns
//! and the halo's three breaths both fit it exactly and every spinner on screen turns together.
//! The Workspace's ticker advances it (`advance`) every `TICK` while `should_tick`, in a
//! `mark_view::MarkClock` that only the moving marks' own views (and the open palette) watch
//! (M11p); that ticker is the only continuous redraw in fuxx.
//!
//! With motion off (`App::reduce_motion`, which fuxx sets from the `animations` setting and
//! macOS Reduce motion, see `reduce_motion`) the marks are drawn still: the arc doesn't turn, the
//! halo holds at its middle strength and Done doesn't pop.

use std::f32::consts::TAU;
use std::time::Duration;

use alacritty_terminal::vte::ansi::Rgb;
use gpui::{
    AnyElement, App, Hsla, IntoElement, Pixels, Transformation, Window, div, prelude::*, px,
    radians,
};

use crate::icons::{Icon, icon};
use crate::terminal_view::hsla;
use crate::theme::UiColors;
use fuxx_term::status::Status;

/// The ticker's interval: 10 frames a second.
pub const TICK: Duration = Duration::from_millis(100);
/// Ticks in one beat of `phase` (4.8 s).
const BEAT_TICKS: f32 = 48.0;
/// Working turns once per 1.2 s: four times a beat.
pub const TURNS_PER_BEAT: f32 = 4.0;
/// Waiting's halo breathes once per 1.6 s: three times a beat.
pub const BREATHS_PER_BEAT: f32 = 3.0;
/// The halo's alpha, faintest and strongest; drawn still, it holds halfway between.
const HALO_MIN: f32 = 0.15;
const HALO_MAX: f32 = 0.45;
/// The beat's phase at which the moving marks look as they do drawn still (Reduce motion):
/// Working's arc from the top (four turns a beat: a whole turn) and Waiting's halo halfway
/// (three breaths a beat: three-quarters of one, where the breath is at its middle). (The
/// Activity panel drew its still marks at it until M11v part 4 gave it dots; the tests keep it;
/// a question the agent didn't wait on draws its Waiting mark still at it, 2026-11-24.)
pub const STILL_PHASE: f32 = 0.25;
/// How long the Done pop lasts.
pub const POP: Duration = Duration::from_millis(350);

/// Whether the marks' 100 ms ticker should run: only with animations on, macOS Reduce motion
/// off, the window visible (not hidden, minimised or covered), and a mark that moves (Working or
/// Waiting) on screen.
pub fn should_tick(animations: bool, reduce: bool, window_visible: bool, marks: &[Status]) -> bool {
    animations
        && !reduce
        && window_visible
        && marks
            .iter()
            .any(|s| matches!(s, Status::Working | Status::Waiting))
}

/// The clock one tick later: a whole number of ticks into the beat, wrapping at 1.
pub fn advance(phase: f32) -> f32 {
    let tick = (phase * BEAT_TICKS).round() + 1.0;
    (tick % BEAT_TICKS) / BEAT_TICKS
}

/// The Done mark's scale `t` (0-1) of the way through its pop: from 0.6 it eases out past its
/// size to 1.15, then settles back to 1 (an ease-out-back feel). From 1 on it's at rest.
pub fn pop_curve(t: f32) -> f32 {
    const FROM: f32 = 0.6;
    const PEAK: f32 = 1.15;
    // Where in the pop it peaks.
    const TURN: f32 = 0.6;
    if t >= 1.0 {
        return 1.0;
    }
    let t = t.max(0.0);
    if t < TURN {
        let x = t / TURN;
        FROM + (PEAK - FROM) * (1.0 - (1.0 - x).powi(3))
    } else {
        let x = (t - TURN) / (1.0 - TURN);
        PEAK + (1.0 - PEAK) * x * x * (3.0 - 2.0 * x)
    }
}

/// The halo's alpha `phase` into the beat: a smooth breath between `HALO_MIN` and `HALO_MAX`.
fn halo_alpha(phase: f32) -> f32 {
    let breath = (phase * BREATHS_PER_BEAT).fract();
    let mid = (HALO_MIN + HALO_MAX) / 2.0;
    mid - (HALO_MAX - HALO_MIN) / 2.0 * (breath * TAU).cos()
}

/// `status`'s mark in a `size` box (12 px in the chrome; it scales with the box), on a surface
/// of colour `fill` (the sidebar, a filled or tinted row): Done's check is cut out of its dot in
/// that colour, so it reads as a hole whatever the row is. `phase` is the shared clock (see the
/// module); `popping`, how far (0-1) through its pop a Done mark is.
pub fn mark_on(
    status: Status,
    ui: &UiColors,
    phase: f32,
    popping: Option<f32>,
    size: Pixels,
    fill: Rgb,
) -> impl IntoElement {
    Mark {
        status,
        ui: *ui,
        phase,
        popping,
        size,
        fill,
    }
}

/// A mark, laid out when it renders (so it reads `App::reduce_motion` then).
#[derive(IntoElement)]
struct Mark {
    status: Status,
    ui: UiColors,
    phase: f32,
    popping: Option<f32>,
    size: Pixels,
    fill: Rgb,
}

impl RenderOnce for Mark {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let still = cx.reduce_motion();
        let box_ = f32::from(self.size);
        let pieces = layers(
            self.status,
            &self.ui,
            self.phase,
            self.popping,
            still,
            self.fill,
            box_,
        );
        div()
            .flex_none()
            .relative()
            .size(self.size)
            .children(pieces.into_iter().map(|l| l.into_element(box_)))
    }
}

/// A sidebar row's Idle mark (M11i): 6 pt across; the ring's line as wide as the other marks'.
const IDLE_MARK: f32 = 6.0;
const IDLE_RING: f32 = 1.5;

/// A sidebar row's Idle mark (M11i): a filled 6 pt dot in `text_dim` while a program other than
/// the shell runs there but is quiet (a server, an idle agent); a hollow 6 pt ring in
/// `text_faint` when the shell is at its prompt, or what runs isn't known.
pub fn idle_mark(running: bool, ui: &UiColors) -> impl IntoElement {
    let mark = div().flex_none().size(px(IDLE_MARK)).rounded_full();
    if running {
        mark.bg(hsla(ui.text_dim))
    } else {
        mark.border(px(IDLE_RING)).border_color(hsla(ui.text_faint))
    }
}

/// The sidebar's Done (chore, 2026-11-17: colour means activity, so a finished one isn't a
/// bright dot): the check alone in `color` (a muted one), in a `size` box. Drawn still.
pub fn done_check(color: Rgb, size: Pixels) -> impl IntoElement {
    icon(Icon::MarkCheck, size, hsla(color))
}

/// A failed subagent's mark (the lanes review, fix 4: a dot read as Waiting's): a small ✕ in
/// `color`, in a `size` box, its line the check's. Drawn still.
pub fn failed_cross(color: Rgb, size: Pixels) -> impl IntoElement {
    icon(Icon::MarkCross, size, hsla(color))
}

/// Line width, in a 12 px box.
const STROKE: f32 = 1.5;
/// The ring's and the arc's radius to the middle of the line, in a 12 px box (so 10 px across).
const RING: f32 = 4.25;
/// Waiting's dot and halo, and Done's dot, in a 12 px box.
const WAITING_DOT: f32 = 3.5;
const HALO: f32 = 6.0;
const DONE_DOT: f32 = 5.0;
/// The check's glyph box, in a 12 px box (its SVG is 8 units across, as `done_check`'s box).
const CHECK_BOX: f32 = 8.0;

/// One piece of a mark, centred in its box, `d` px across. Discs and rings are rounded quads and
/// the arc and the check SVG sprites (the scroll-lag chore, 2026-11-25): each painted path cost
/// the GPU a whole-window pass, and a long chat drew one per finished step, every frame.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Layer {
    Disc {
        d: f32,
        color: Hsla,
    },
    /// A ring `d` across on its outside, its line `width`.
    Ring {
        d: f32,
        width: f32,
        color: Hsla,
    },
    /// An SVG glyph in a `d` box, turned `turn` radians clockwise about its middle.
    Glyph {
        icon: Icon,
        d: f32,
        turn: f32,
        color: Hsla,
    },
}

impl Layer {
    pub(crate) fn d(&self) -> f32 {
        match self {
            Layer::Disc { d, .. } | Layer::Ring { d, .. } | Layer::Glyph { d, .. } => *d,
        }
    }

    /// This piece centred in a `box_` px square.
    fn into_element(self, box_: f32) -> AnyElement {
        let at = (box_ - self.d()) / 2.0;
        match self {
            Layer::Disc { d, color } => centred(at, d).rounded_full().bg(color).into_any_element(),
            Layer::Ring { d, width, color } => centred(at, d)
                .rounded_full()
                .border(px(width))
                .border_color(color)
                .into_any_element(),
            Layer::Glyph {
                icon: glyph,
                d,
                turn,
                color,
            } => {
                let sprite = icon(glyph, px(d), color)
                    .absolute()
                    .left(px(at))
                    .top(px(at));
                if turn == 0.0 {
                    sprite.into_any_element()
                } else {
                    sprite
                        .with_transformation(Transformation::rotate(radians(turn)))
                        .into_any_element()
                }
            }
        }
    }
}

/// An absolutely placed `d` px square, `at` px in from its box's top-left.
fn centred(at: f32, d: f32) -> gpui::Div {
    div().absolute().left(px(at)).top(px(at)).size(px(d))
}

/// What `status`'s mark is made of in a `box_` px box (see `mark_on`); `still` is motion off.
pub(crate) fn layers(
    status: Status,
    ui: &UiColors,
    phase: f32,
    popping: Option<f32>,
    still: bool,
    fill: Rgb,
    box_: f32,
) -> Vec<Layer> {
    // One unit is a pixel of a 12 px box.
    let unit = box_ / 12.0;
    match status {
        Status::Idle => vec![Layer::Ring {
            d: 2.0 * (RING + STROKE / 2.0) * unit,
            width: STROKE * unit,
            color: hsla(ui.ring_idle),
        }],
        Status::Working => {
            // From the top, clockwise, leaving a quarter open (the glyph's own start).
            let turn = if still {
                0.0
            } else {
                (phase * TURNS_PER_BEAT).fract() * TAU
            };
            vec![Layer::Glyph {
                icon: Icon::MarkArc,
                d: 12.0 * unit,
                turn,
                color: hsla(ui.ring_working),
            }]
        }
        Status::Waiting => {
            let alpha = if still {
                (HALO_MIN + HALO_MAX) / 2.0
            } else {
                halo_alpha(phase)
            };
            vec![
                Layer::Disc {
                    d: 2.0 * HALO * unit,
                    color: Hsla {
                        a: alpha,
                        ..hsla(ui.ring_waiting)
                    },
                },
                Layer::Disc {
                    d: 2.0 * WAITING_DOT * unit,
                    color: hsla(ui.ring_waiting),
                },
            ]
        }
        Status::Done => {
            let scale = match popping {
                Some(t) if !still => pop_curve(t),
                _ => 1.0,
            };
            let u = unit * scale;
            vec![
                Layer::Disc {
                    d: 2.0 * DONE_DOT * u,
                    color: hsla(ui.ring_done),
                },
                Layer::Glyph {
                    icon: Icon::MarkCheck,
                    d: CHECK_BOX * u,
                    turn: 0.0,
                    color: hsla(fill),
                },
            ]
        }
    }
}

#[cfg(test)]
#[path = "status_mark_tests.rs"]
mod tests;
