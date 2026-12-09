//! The gap a drag opens (M11b Task 7b): a dragged pane tab or sidebar row leaves its own place
//! empty (the copy under the pointer *is* it), and the others slide aside to open a gap as big
//! as it where a drop would put it, as in Ghostty; there is no insertion line.
//!
//! `landing_slot`, `gap_offsets` and `slide_at` are the pure rules, along one line (a bar's x, the
//! sidebar's y); `Slides` keeps each item's slide between frames.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::layout_model::{TabId, WorkspaceId};

/// How long an item takes to slide to its new place.
pub const SLIDE: Duration = Duration::from_millis(150);

/// The slot a dragged item lands in among the others, from its copy's `centre`: the gap nearest
/// it. `spans` are every item's `(start, end)` along the line as laid out (scrolled), the dragged
/// one at `own` among them (none: it comes from elsewhere); `size` is the room it takes (the gap's
/// size). The others are taken as closed up (those after it moved back by `size`), not as they
/// slide, so a pointer resting on a boundary decides the same way every frame; the gap passes one
/// once the copy's centre is past that one's centre by half the gap: half way between the gap's
/// centre before it and after it. So a copy a little either side of its own place stays there,
/// and one over a gap lands in it, whatever the items' sizes. NaN: the first slot.
pub fn landing_slot(centre: f32, spans: &[(f32, f32)], own: Option<usize>, size: f32) -> usize {
    spans
        .iter()
        .enumerate()
        .filter(|(i, _)| Some(*i) != own)
        .map(|(i, (start, end))| {
            let back = if own.is_some_and(|own| i > own) {
                size
            } else {
                0.0
            };
            (start + end) / 2.0 - back + size / 2.0
        })
        .take_while(|passed_at| *passed_at < centre)
        .count()
}

/// How far each of `count` items is drawn from its place along the line, with the dragged one
/// at `own` among them (none: it comes from elsewhere) and the gap at slot `gap` among the others
/// (none: no gap here, so the others close up over its place). `size`: the gap's size.
pub fn gap_offsets(count: usize, own: Option<usize>, gap: Option<usize>, size: f32) -> Vec<f32> {
    (0..count)
        .map(|i| {
            if Some(i) == own {
                return 0.0; // it isn't drawn: its copy is under the pointer
            }
            // Its place among the others, and how far its own place is from that (closed up).
            let (slot, closed) = match own {
                Some(own) if i > own => (i - 1, -size),
                _ => (i, 0.0),
            };
            let gap_opened = gap.is_some_and(|gap| slot >= gap);
            closed + if gap_opened { size } else { 0.0 }
        })
        .collect()
}

/// Where an item sliding from `from` to `to` is `elapsed` into its slide: easing out over
/// `SLIDE` (fast at first, settling at the end).
pub fn slide_at(from: f32, to: f32, elapsed: Duration) -> f32 {
    let t = (elapsed.as_secs_f32() / SLIDE.as_secs_f32()).clamp(0.0, 1.0);
    let eased = 1.0 - (1.0 - t).powi(3);
    from + (to - from) * eased
}

/// What slides: a pane tab or a sidebar row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slid {
    Tab(TabId),
    Row(WorkspaceId),
    /// A sidebar group's header (by its key's hash), which slides when a row is dragged past it
    /// into another group (2026-11-10).
    Header(u64),
}

/// One item's slide: from where, to where, since when.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Slide {
    from: f32,
    to: f32,
    start: Instant,
}

/// Each item's slide while a drag is on (dropped with the drag: by then the real layout matches
/// the gap).
#[derive(Debug, Default)]
pub struct Slides {
    items: HashMap<Slid, Slide>,
}

impl Slides {
    /// Where to draw `key` at `now`, on its way to `target`: a new target starts a slide from
    /// where it is now (no jump); `animate` off, it is there at once.
    pub fn offset(&mut self, key: Slid, target: f32, now: Instant, animate: bool) -> f32 {
        if !animate {
            self.items.remove(&key);
            return target;
        }
        match self.items.get_mut(&key) {
            Some(slide) => {
                let at = slide_at(
                    slide.from,
                    slide.to,
                    now.saturating_duration_since(slide.start),
                );
                if slide.to != target {
                    *slide = Slide {
                        from: at,
                        to: target,
                        start: now,
                    };
                }
                at
            }
            None if target == 0.0 => 0.0,
            None => {
                let slide = Slide {
                    from: 0.0,
                    to: target,
                    start: now,
                };
                self.items.insert(key, slide);
                0.0
            }
        }
    }

    /// Whether any item is still on its way at `now` (so another frame is wanted).
    pub fn moving(&self, now: Instant) -> bool {
        self.items
            .values()
            .any(|s| s.from != s.to && now.saturating_duration_since(s.start) < SLIDE)
    }

    /// Whether no slide is kept (none has started since the last `clear`).
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Forget every slide (the drag ended).
    pub fn clear(&mut self) {
        self.items.clear();
    }
}

#[cfg(test)]
#[path = "drag_gap_tests.rs"]
mod tests;
