//! Fold motion in the agent tab (chore after M11ba, 2026-12-08; the pure part is `agent_unfold`): each turn box or
//! Done card opening or folding, stepped every frame beside the glide (`latest_layer`). Only its row is laid out
//! again; while it opens the chat follows its bottom into view (never past its top); a folding's end folds it.

use super::*;
use crate::agent_unfold::{Unfold, UnfoldKind, reveal_by, unfold_key};

impl AgentTab {
    /// `kind`'s thing for your message `you` starts opening (or folding), from where it is.
    pub(super) fn unfold_start(
        &mut self,
        kind: UnfoldKind,
        you: usize,
        opening: bool,
        cx: &mut Context<Self>,
    ) {
        let now = Instant::now();
        let motion = !cx.reduce_motion();
        let current = self.unfolds.get(&(kind, you));
        let next = if opening {
            Unfold::open(now, current, motion)
        } else {
            Unfold::fold(now, current, motion)
        };
        self.unfolds.insert((kind, you), next);
        cx.notify();
    }

    /// How much of `kind`'s thing for `you` shows while it moves (0..1); None when it isn't moving.
    pub(super) fn unfold_shown(&self, kind: UnfoldKind, you: usize) -> Option<f32> {
        self.unfolds
            .get(&(kind, you))
            .map(|u| u.shown(Instant::now()))
    }

    /// Whether `kind`'s thing for `you` is folding (still drawn open until it ends).
    pub(super) fn unfold_folding(&self, kind: UnfoldKind, you: usize) -> bool {
        self.unfolds.get(&(kind, you)).is_some_and(|u| !u.opening())
    }

    /// The shown view's chat row of `kind`'s thing for `you`: a turn's line, or the row a Done card hangs under.
    fn unfold_row(&self, kind: UnfoldKind, you: usize) -> Option<usize> {
        let pane = self.pane();
        let order = pane.cache.order();
        let row = match kind {
            UnfoldKind::Turn => pane
                .turns
                .iter()
                .find(|t| t.head > 0 && order.get(t.head - 1) == Some(&you))
                .map(|t| t.head)?,
            UnfoldKind::Done => pane.card_rows.iter().find(|r| r.1 == you).map(|r| r.0)?,
        };
        Some(row + pane.head as usize)
    }

    /// One frame of every opening and folding: its row laid out again, an opening's bottom followed into view, and
    /// those over forgotten (a folding's end folds it).
    pub(super) fn unfold_step(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.unfolds.is_empty() {
            return;
        }
        let now = Instant::now();
        let list = self.pane().list.clone();
        let mut over = Vec::new();
        let mut rows = Vec::new();
        for (&(kind, you), u) in self.unfolds.iter_mut() {
            if u.step(now) {
                over.push((kind, you, u.opening()));
            }
            rows.push((kind, you, u.opening()));
        }
        for (kind, you, opening) in rows {
            if let Some(k) = self
                .unfold_row(kind, you)
                .filter(|&k| k < list.item_count())
            {
                // Measured again, not spliced: a splice drops the scroll's place inside the top row (the
                // review's finding 1: an older card under a reply that starts above the view jumped to the
                // reply's top).
                if opening && let Some(b) = list.bounds_for_item(k) {
                    let view = list.viewport_bounds();
                    // A card's row starts at the reply above it: its header is the top kept in view.
                    let top = match kind {
                        UnfoldKind::Turn => b.top(),
                        UnfoldKind::Done => self
                            .done_heads
                            .borrow()
                            .get(&you)
                            .map_or(b.top(), |h| h.top().max(b.top())),
                    };
                    let by = reveal_by(
                        (f32::from(view.top()), f32::from(view.bottom())),
                        (f32::from(top), f32::from(b.bottom())),
                    );
                    if by > 0.0 {
                        list.scroll_by(px(by));
                    }
                }
                list.remeasure_items(k..k + 1);
            }
        }
        for (kind, you, opening) in over {
            self.unfolds.remove(&(kind, you));
            if opening {
                continue;
            }
            match kind {
                UnfoldKind::Turn => self.fold_tracks(&unfold_key(UnfoldKind::Turn, you), cx),
                UnfoldKind::Done => {
                    self.done_open.remove(&you);
                    if let Some(k) = self
                        .unfold_row(kind, you)
                        .filter(|&k| k < list.item_count())
                    {
                        list.remeasure_items(k..k + 1);
                    }
                }
            }
        }
        if !self.unfolds.is_empty() {
            window.request_animation_frame();
        }
    }
}

#[cfg(feature = "ui-shots")]
impl AgentTab {
    /// Scenes: the shown view's first Done card's chat row (the row it hangs under).
    pub fn shot_card_row(&self) -> Option<usize> {
        let pane = self.pane();
        pane.card_rows.first().map(|r| r.0 + pane.head as usize)
    }

    /// Scenes: the shown view's first folding turn's line, its chat row.
    pub fn shot_turn_row(&self) -> Option<usize> {
        let pane = self.pane();
        pane.turns
            .iter()
            .find(|t| t.tail > t.head)
            .map(|t| t.head + pane.head as usize)
    }
}
