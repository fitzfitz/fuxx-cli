//! Where the list's lines are, and how far it is scrolled. Every line's height is known, so nothing waits for a draw.
//!
//! Must not: draw.

use std::ops::RangeInclusive;

use super::Line;

pub(super) const ROW: f32 = 53.0;
pub(super) const HEADING: f32 = 36.0;
/// Under the last row, and over the first where no heading is.
const FOOT: f32 = 6.0;
const HEAD: f32 = 8.0;
/// What a lit row keeps clear of the list's ends, which fade.
const ABOVE: f32 = 30.0;
const BELOW: f32 = 34.0;
/// The list's tallest, and its least.
const MOST: f32 = 404.0;
const LEAST: f32 = 120.0;
/// The window's height the list can't have: what is over the popup, its other parts and a margin.
const OTHERS: f32 = 220.0;

/// How tall the list may be in a window `window_h` tall.
pub(super) fn list_most(window_h: f32) -> f32 {
    (window_h - OTHERS).clamp(LEAST, MOST)
}

/// Each line's top, and all their height.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Heights {
    pub tops: Vec<f32>,
    pub all: f32,
}

impl Heights {
    pub(super) fn of(lines: &[Line]) -> Self {
        let head = match lines.first() {
            None => return Self::default(),
            Some(Line::Heading(_)) => 0.0,
            Some(_) => HEAD,
        };
        let mut at = head;
        let tops = lines.iter().map(|line| {
            let top = at;
            at += match line {
                Line::Heading(_) => HEADING,
                _ => ROW,
            };
            top
        });
        Self {
            tops: tops.collect(),
            all: at + FOOT,
        }
    }

    /// The lines seen when scrolled `by` in a list `view` tall.
    pub(super) fn in_view(&self, by: f32, view: f32) -> RangeInclusive<usize> {
        let first = self.tops.partition_point(|&top| top <= by);
        let after = self.tops.partition_point(|&top| top < by + view);
        first.saturating_sub(1)..=after.saturating_sub(1)
    }

    /// How far to scroll, being `by`, so row `line` is seen clear of the fades.
    pub(super) fn reveal(&self, line: usize, by: f32, view: f32) -> f32 {
        let Some(top) = self.tops.get(line) else {
            return by;
        };
        let most = (self.all - view).max(0.0);
        // The first row brings the heading over it.
        let over = if *top <= HEADING { 0.0 } else { top - ABOVE };
        by.max(top + ROW + BELOW - view).min(over).clamp(0.0, most)
    }
}

#[cfg(test)]
#[path = "measure_tests.rs"]
mod tests;
