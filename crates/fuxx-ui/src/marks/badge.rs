//! The status badge (M11r; shared 2026-12-29): a small dot in the status colour on the corner of an avatar or a tile, and
//! the same mark alone in a line of its own. Drawn still: no animation, so no redraws; what turns is `mark_view`'s.
//!
//! Must not: know whose status it is, or where its row is.

use alacritty_terminal::vte::ansi::Rgb;
use fuxx_term::status::Status;
use gpui::{Div, div, prelude::*, px};

use super::done_check;
use crate::theme::{UiColors, hsla, mix};

/// M11al §2.3: a mark this wide in a ring of the row's own fill this thick, reaching this far past the bottom-right
/// corner; Working's dot in its halo.
pub const BADGE: f32 = 10.0;
pub const BADGE_RING: f32 = 2.5;
pub const BADGE_OUT: f32 = 3.0;
const BADGE_DOT: f32 = 6.0;

/// What a row's badge shows (chore, 2026-11-17: colour means activity).
#[derive(Clone, Copy, Debug, PartialEq)]
enum BadgeLook {
    /// A dot in `color`, with a soft halo while working.
    Dot { color: Rgb, halo: bool },
    /// A small muted ✓: it finished, nothing runs.
    Check(Rgb),
}

/// A row's badge for `status` (`running`: a program other than the shell is in front).
fn badge_look(status: Status, running: bool, ui: &UiColors) -> BadgeLook {
    let color = match status {
        Status::Working => ui.ring_working,
        Status::Waiting => ui.ring_waiting,
        Status::Done => return BadgeLook::Check(ui.text_dim),
        Status::Idle if running => ui.text_dim,
        Status::Idle => ui.text_faint,
    };
    BadgeLook::Dot {
        color,
        halo: status == Status::Working,
    }
}

/// A badge's own fill for its `look` on a row of `surface`, and whether that fill is the row's
/// (it then follows the row's hover): working's soft halo of its colour; any other dot, and
/// Done's ✓, on the row's own colour, the disc that parts the mark from the avatar (part 10 of
/// the chores after M11q, as before M11al: "the dot … is too big and no gap").
fn badge_fill(look: BadgeLook, surface: Rgb) -> (Rgb, bool) {
    match look {
        BadgeLook::Dot { color, halo: true } => (mix(surface, color, 0.35), false),
        BadgeLook::Dot { halo: false, .. } | BadgeLook::Check(_) => (surface, true),
    }
}

/// `status`'s badge without its ring, for a line of its own: a `BADGE_DOT` dot in the status colour (working: in its soft
/// halo; idle: dim while a program runs, fainter at the prompt), or Done's muted ✓, in a `BADGE` box on `surface`.
pub fn badge_mark(status: Status, running: bool, ui: &UiColors, surface: Rgb) -> Div {
    let look = badge_look(status, running, ui);
    let (fill, on_row) = badge_fill(look, surface);
    let inside = match look {
        BadgeLook::Dot { color, .. } => div()
            .size(px(BADGE_DOT))
            .rounded_full()
            .bg(hsla(color))
            .into_any_element(),
        BadgeLook::Check(color) => done_check(color, px(BADGE)).into_any_element(),
    };
    div()
        .flex_none()
        .size(px(BADGE))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .when(!on_row, |mark| mark.bg(hsla(fill)))
        .child(inside)
}

/// `status`'s badge on the bottom-right corner of the avatar or tile it is a child of: `badge_mark` in a `BADGE_RING` ring
/// of the row's own fill (`surface`), set `BADGE_OUT` past the corner. `hover`: the row's group and its fill while the
/// pointer is on it.
pub fn badge(
    status: Status,
    running: bool,
    ui: &UiColors,
    surface: Rgb,
    hover: Option<(&'static str, Rgb)>,
) -> Div {
    let (fill, on_row) = badge_fill(badge_look(status, running, ui), surface);
    badge_mark(status, running, ui, surface)
        .absolute()
        .right(px(-BADGE_OUT))
        .bottom(px(-BADGE_OUT))
        .size(px(BADGE + 2.0 * BADGE_RING))
        .bg(hsla(fill))
        .border(px(BADGE_RING))
        .border_color(hsla(surface))
        .when_some(hover, |ring, (group, hover)| {
            ring.group_hover(group, move |s| {
                let s = s.border_color(hsla(hover));
                if on_row { s.bg(hsla(hover)) } else { s }
            })
        })
}

#[cfg(test)]
#[path = "badge_tests.rs"]
mod tests;
