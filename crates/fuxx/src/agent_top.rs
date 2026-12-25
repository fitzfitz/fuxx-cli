//! The agent tab's top bar (chores after M11ab, the lead designer's spec A §C): the status pill,
//! the conversation's cost and its live context meter. Pure: the words, colours and sizes the
//! bar draws with; `agent_tab::top_line` draws them.

use std::time::Instant;

use alacritty_terminal::vte::ansi::Rgb;

use fuxx_term::status::Status;
use fuxx_ui::theme::tokens::{TEXT_MIN, ensure_contrast};
use fuxx_ui::theme::{Theme, mix};

/// Whether a change made `at` is still within its animation's `duration` at `now` (else it is
/// drawn at its end).
pub fn animating(at: Option<Instant>, now: Instant, duration: std::time::Duration) -> bool {
    at.is_some_and(|at| now.saturating_duration_since(at) < duration)
}

/// Cubic ease-out: fast, then settling (the bar's blends and the meter's glide).
pub fn ease_out_cubic(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// The meter's size (spec A §C): 56 × 4, radius 2.
pub const METER_W: f32 = 56.0;
pub const METER_H: f32 = 4.0;

/// How strongly a pill takes its state's colour over the page: lighter on a light page, so the
/// word keeps its hue there.
fn pill_tint(theme: &Theme) -> f32 {
    if theme.is_dark() { 0.16 } else { 0.12 }
}

/// How full the context is, as the meter colours it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Band {
    /// Under 70 %: the accent.
    Ok,
    /// 70–89 %.
    Caution,
    /// 90 % and up.
    Critical,
}

pub fn band(pct: u8) -> Band {
    match pct {
        0..70 => Band::Ok,
        70..90 => Band::Caution,
        _ => Band::Critical,
    }
}

/// The meter's filled width for `pct` of `width`: at least 2 px once any is used.
pub fn meter_fill(pct: u8, width: f32) -> f32 {
    if pct == 0 {
        return 0.0;
    }
    (width * f32::from(pct.min(100)) / 100.0).max(2.0)
}

/// What the last finished turn added to the cost (`+$0.42`): only a rise from a known cost.
pub fn cost_delta(before: Option<f64>, now: Option<f64>) -> Option<String> {
    let (before, now) = (before?, now?);
    let cents = ((now - before) * 100.0).round();
    (cents >= 1.0).then(|| format!("+${:.2}", cents / 100.0))
}

/// What a narrow bar keeps (spec A §C): the delta from 480 px, the word "Context" from 420, the
/// meter from 320; the percent always.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trim {
    pub delta: bool,
    pub label: bool,
    pub meter: bool,
}

pub fn trim(width: f32) -> Trim {
    Trim {
        delta: width >= 480.0,
        label: width >= 420.0,
        meter: width >= 320.0,
    }
}

/// The pill's mark: a status mark on the shared clock, or Done's still check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PillMark {
    Status(Status),
    DoneCheck,
}

/// The status pill: its word, fill (none: Idle) and the word's colour, and its mark's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pill {
    pub word: &'static str,
    pub fill: Option<Rgb>,
    pub word_ink: Rgb,
    pub mark: PillMark,
    /// The check's colour (Done); the moving marks colour themselves from the theme.
    pub mark_ink: Rgb,
}

/// The pill for `status` (`stopping`: a stop asked and not done yet), per spec A §C's table.
pub fn pill(status: Status, stopping: bool, theme: &Theme) -> Pill {
    let ui = theme.ui();
    let page = theme.background;
    let neutral = mix(page, theme.foreground, 0.06);
    let quiet = |fill: Rgb| ensure_contrast(ui.text_dim, fill, TEXT_MIN);
    let tinted = |ring: Rgb| {
        let fill = mix(page, ring, pill_tint(theme));
        (Some(fill), ensure_contrast(ring, fill, TEXT_MIN))
    };
    let (word, (fill, word_ink), mark) = match (status, stopping) {
        (Status::Working | Status::Waiting, true) => (
            "Stopping…",
            (Some(neutral), quiet(neutral)),
            PillMark::Status(Status::Working),
        ),
        // Your word (2026-11-21): "working change to cultivating…".
        (Status::Working, false) => (
            "Cultivating…",
            tinted(ui.ring_working),
            PillMark::Status(Status::Working),
        ),
        (Status::Waiting, false) => (
            "Needs input",
            tinted(ui.ring_waiting),
            PillMark::Status(Status::Waiting),
        ),
        (Status::Done, _) => ("Done", (Some(neutral), quiet(neutral)), PillMark::DoneCheck),
        (Status::Idle, _) => ("Idle", (None, quiet(page)), PillMark::Status(Status::Idle)),
    };
    Pill {
        word,
        fill,
        word_ink,
        mark,
        mark_ink: quiet(fill.unwrap_or(page)),
    }
}

/// What the bar remembers between draws to animate its changes (spec A §C): each animation is
/// keyed by a counter of its changes, so the tab's 1 s redraw never starts one again.
#[derive(Clone, Debug, Default)]
pub struct TopState {
    /// The pill's state (status, stopping) and the one before it, which its blend starts from.
    pill_now: Option<(Status, bool)>,
    pub pill_from: Option<(Status, bool)>,
    pub pill_key: u64,
    /// When each last changed: its animation plays only while it is new (`animating`), so a
    /// tab shown again draws them at their ends (the review's finding 4).
    pub pill_at: Option<Instant>,
    pub delta_at: Option<Instant>,
    pub context_at: Option<Instant>,
    /// When the cost and the context first showed (their groups fade in then).
    pub cost_shown_at: Option<Instant>,
    pub context_shown_at: Option<Instant>,
    /// The cost last seen, and what the last turn added (cleared when the next starts working).
    cost_seen: Option<f64>,
    pub delta: Option<String>,
    pub delta_key: u64,
    /// The context last seen and the one before it, which the meter glides from.
    context_now: Option<u8>,
    pub context_from: Option<u8>,
    pub context_key: u64,
    /// When the current Working stretch began, and how long the last one took (the status
    /// line's `✓ Done · 0:42`).
    work_began: Option<Instant>,
    pub took: Option<std::time::Duration>,
}

/// The clock's warning dot (the 2026-11-24 chores): the context is past 80 %.
pub fn context_warning(pct: Option<u8>) -> bool {
    pct.is_some_and(|p| p > 80)
}

impl TopState {
    /// The tab's state now: `status`, a stop asked (`stopping`), its cost and context.
    pub fn observe(
        &mut self,
        status: Status,
        stopping: bool,
        cost: Option<f64>,
        context: Option<u8>,
    ) {
        self.observe_at(status, stopping, cost, context, Instant::now());
    }

    /// `observe`, the changes stamped `now`.
    pub fn observe_at(
        &mut self,
        status: Status,
        stopping: bool,
        cost: Option<f64>,
        context: Option<u8>,
        now: Instant,
    ) {
        let state = (status, stopping);
        if self.pill_now != Some(state) {
            if self.pill_now.is_some() {
                self.pill_from = self.pill_now;
                self.pill_key += 1;
                self.pill_at = Some(now);
            }
            let was_working = self.pill_now.is_some_and(|(s, _)| s == Status::Working);
            if status == Status::Working && !was_working {
                self.delta = None;
                self.work_began = Some(now);
                self.took = None;
            }
            if status != Status::Working && was_working {
                self.took = self
                    .work_began
                    .take()
                    .map(|t| now.saturating_duration_since(t));
            }
            self.pill_now = Some(state);
        }
        if cost != self.cost_seen {
            if cost.is_none() {
                self.delta = None;
            }
            if self.cost_seen.is_none() {
                self.cost_shown_at = Some(now);
            }
            if let Some(delta) = cost_delta(self.cost_seen, cost) {
                self.delta = Some(delta);
                self.delta_key += 1;
                self.delta_at = Some(now);
            }
            self.cost_seen = cost;
        }
        if context != self.context_now {
            if self.context_now.is_none() {
                self.context_shown_at = Some(now);
            }
            self.context_from = self.context_now;
            self.context_now = context;
            self.context_key += 1;
            self.context_at = Some(now);
        }
    }
}

#[cfg(test)]
#[path = "agent_top_tests.rs"]
mod tests;
