//! Fold motion (chore after M11ba, 2026-12-08; design `docs/superpowers/specs/2026-12-08-fold-motion-design.md`), the
//! pure part: a turn box or a Done card opening and folding (`Unfold`), how far the chat scrolls to show what opened
//! (`reveal_by`), and where a wheel gesture over a turn box goes (`Gesture`). The agent tab steps them (`agent_unfolds`).

use std::time::{Duration, Instant};

use fuxx_ui::components::easing::ease_out_cubic;

/// How long an opening and a folding take.
pub(crate) const OPEN_MS: u64 = 200;
pub(crate) const FOLD_MS: u64 = 160;
/// A wheel gesture without phases (a mouse wheel) ends after this long with no wheel event.
pub(crate) const LATCH_GAP: Duration = Duration::from_millis(300);

/// One opening or folding under way: towards open or folded, since when, from how far shown (0..1), and how long.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Unfold {
    opening: bool,
    since: Instant,
    from: f32,
    length: Duration,
    /// Frames drawn since it landed.
    landed: u8,
}

impl Unfold {
    /// Opening from `now`, from where `current` had got to (folded without one); instant without `motion`.
    pub(crate) fn open(now: Instant, current: Option<&Unfold>, motion: bool) -> Unfold {
        Self::towards(true, now, current, motion)
    }

    /// Folding from `now`, from where `current` had got to (open without one); instant without `motion`.
    pub(crate) fn fold(now: Instant, current: Option<&Unfold>, motion: bool) -> Unfold {
        Self::towards(false, now, current, motion)
    }

    fn towards(opening: bool, now: Instant, current: Option<&Unfold>, motion: bool) -> Unfold {
        let from = current.map_or(if opening { 0.0 } else { 1.0 }, |u| u.shown(now));
        // A turn back part-way takes its share of the whole.
        let left = if opening { 1.0 - from } else { from };
        let ms = if opening { OPEN_MS } else { FOLD_MS };
        let length = if motion {
            Duration::from_nanos((ms as f64 * 1e6 * f64::from(left)).round() as u64)
        } else {
            Duration::ZERO
        };
        Unfold {
            opening,
            since: now,
            from,
            length,
            landed: 0,
        }
    }

    /// Whether it goes towards open.
    pub(crate) fn opening(&self) -> bool {
        self.opening
    }

    /// How much is shown at `now` (0 folded, 1 open), eased; exactly the end once over.
    pub(crate) fn shown(&self, now: Instant) -> f32 {
        let to = if self.opening { 1.0 } else { 0.0 };
        if self.done(now) {
            return to;
        }
        let t = now.saturating_duration_since(self.since).as_secs_f32() / self.length.as_secs_f32();
        self.from + (to - self.from) * ease_out_cubic(t.clamp(0.0, 1.0))
    }

    /// Whether it is over at `now`.
    pub(crate) fn done(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.since) >= self.length
    }

    /// One frame at `now`; whether it can be forgotten after it: a folding once over; an opening after
    /// `SETTLE_FRAMES` frames drawn once over (a row's height is measured a frame late, so the chat brings its final
    /// height into view in those; counted in frames, not time, so a late frame can't skip them).
    pub(crate) fn step(&mut self, now: Instant) -> bool {
        if !self.done(now) {
            return false;
        }
        if !self.opening {
            return true;
        }
        self.landed = self.landed.saturating_add(1);
        self.landed >= SETTLE_FRAMES
    }
}

/// Starts `key`'s opening (or folding) at `now` in `map`, from where its motion had got to; instant without `motion`.
/// The agent tab's turn boxes and Done cards and the right sidebar's session folds start theirs here.
pub(crate) fn start<K: std::hash::Hash + Eq>(
    map: &mut std::collections::HashMap<K, Unfold>,
    key: K,
    opening: bool,
    now: Instant,
    motion: bool,
) {
    let current = map.get(&key);
    let next = if opening {
        Unfold::open(now, current, motion)
    } else {
        Unfold::fold(now, current, motion)
    };
    map.insert(key, next);
}

/// How many frames an opening stays after it lands.
pub(crate) const SETTLE_FRAMES: u8 = 3;

/// How far (≥ 0) to scroll down so a row (`row`: its top and bottom) shows its bottom in a view (`view`: its top and
/// bottom, the same space), never so far that its top leaves the view.
pub(crate) fn reveal_by(view: (f32, f32), row: (f32, f32)) -> f32 {
    if row.1 <= view.1 {
        return 0.0;
    }
    (row.1 - view.1).min(row.0 - view.0).max(0.0)
}

/// Where a wheel event goes: the box scrolls, nothing scrolls (the box's gesture at its end), or on to the chat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Route {
    Scroll,
    Swallow,
    Pass,
}

/// Who a wheel gesture belongs to: the chat, or the turn box of your message's item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Owner {
    Chat,
    Box(usize),
}

/// The chat's wheel gesture under way (one per chat, so a box that wasn't drawn when it began can't take it over:
/// the review's finding 3): when its last event came, whether it has moved, and whose it is (undecided until its
/// first move). The chat notes every event first (`note`), then each drawn box asks (`route`).
#[derive(Debug, Default)]
pub(crate) struct Gesture {
    last: Option<Instant>,
    moved: bool,
    owner: Option<Owner>,
}

impl Gesture {
    /// The chat's look at a wheel event, before any box's: a new gesture at a touch (`started`) or after
    /// `LATCH_GAP` quiet (momentum comes as moves, so a lift doesn't end it); one that moved with no box claiming
    /// it is the chat's.
    pub(crate) fn note(&mut self, started: bool, now: Instant, moving: bool) {
        let new = started
            || self
                .last
                .is_none_or(|last| now.saturating_duration_since(last) >= LATCH_GAP);
        if new {
            self.moved = false;
            self.owner = None;
        } else if self.owner.is_none() && self.moved {
            self.owner = Some(Owner::Chat);
        }
        self.moved |= moving;
        self.last = Some(now);
    }

    /// Where the event goes for box `me`: `over_box` whether it is under the pointer, `box_can_move` whether it can
    /// scroll the event's way, `moving` whether the event moves at all. The box under the pointer takes an undecided
    /// gesture at its first move when it can move (a touch that doesn't move decides nothing: the review's finding
    /// 4), and keeps it to its end, stopping at its edges.
    pub(crate) fn route(
        &mut self,
        me: usize,
        over_box: bool,
        box_can_move: bool,
        moving: bool,
    ) -> Route {
        if self.owner.is_none() && moving && over_box && box_can_move {
            self.owner = Some(Owner::Box(me));
        }
        match self.owner {
            Some(Owner::Box(b)) if b == me && box_can_move => Route::Scroll,
            Some(Owner::Box(b)) if b == me => Route::Swallow,
            _ => Route::Pass,
        }
    }
}

/// What opens and folds in the chat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum UnfoldKind {
    Turn,
    Done,
}

/// The key a turn's box (`turn:<your message's item>`, as `tracks_open` holds it) or a Done card (`done:<item>`) has.
pub(crate) fn unfold_key(kind: UnfoldKind, you: usize) -> String {
    match kind {
        UnfoldKind::Turn => format!("turn:{you}"),
        UnfoldKind::Done => format!("done:{you}"),
    }
}

/// The open marks and motions of what answers items from `from` on forgotten (`/clear`: all; a rewind: the cut), so
/// a later card at the same item starts folded (the review's finding 5).
pub(crate) fn forget_from(
    open: &mut std::collections::HashSet<usize>,
    moving: &mut std::collections::HashMap<(UnfoldKind, usize), Unfold>,
    from: usize,
) {
    open.retain(|&you| you < from);
    moving.retain(|&(_, you), _| you < from);
}

#[cfg(test)]
#[path = "agent_unfold_tests.rs"]
mod tests;
