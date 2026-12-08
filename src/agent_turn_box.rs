//! The turn box (chore after M11ba, 2026-12-08, your pick "A with a virtualized list inside"):
//! an opened turn's steps in one box under its "Worked for" line, its own list (only the rows in
//! sight are built), at most `TURN_BOX_MAX` tall. The wheel over it scrolls the box while it can
//! move that way, then the chat: GPUI's list never stops a wheel event, and the chat's (painted
//! later) would hear it first, so the box decides in the capture phase. Its height is its rows'
//! as last laid out at the box's width (the list's own `Infer` measures them unwrapped: the
//! review's finding 1), again the next frame when that changed.

use super::turn_fold::TurnFold;
use super::*;
use crate::agent_unfold::{Route, UnfoldKind};
use gpui::{DispatchPhase, Pixels, ScrollWheelEvent, TouchPhase};

/// The box's most height; past it the box scrolls.
pub(super) const TURN_BOX_MAX: f32 = 320.0;

impl Pane {
    /// Row `k` laid out again (its height may have changed), in the box it sits in too, and
    /// that box's row in the chat (the box's height may follow).
    pub(super) fn relayout(&self, k: usize) {
        self.list.splice(k..k + 1, 1);
        let Some(j) = k.checked_sub(self.head as usize) else {
            return;
        };
        let Some(t) = crate::agent_turns::turn_at(&self.turns, j) else {
            return;
        };
        let you = self.cache.order().get(t.head - 1);
        if let Some(b) = you.and_then(|you| self.boxes.get(you)) {
            b.splice(j - t.head..j - t.head + 1, 1);
            let head = t.head + self.head as usize;
            self.list.splice(head..head + 1, 1);
        }
    }

    /// Each opened turn's box kept (made on open, dropped on fold), its rows as many as the
    /// turn's folding part; the chat's row of a box whose rows came or went laid out again.
    pub(super) fn keep_boxes(&mut self, opened: &[(usize, &crate::agent_turns::Turn)]) {
        let mut was = std::mem::take(&mut self.boxes);
        let mut latches = std::mem::take(&mut self.latches);
        for &(you, _) in opened {
            self.latches
                .insert(you, latches.remove(&you).unwrap_or_default());
        }
        for &(you, t) in opened {
            let n = t.tail - t.head;
            let b = was
                .remove(&you)
                .unwrap_or_else(|| ListState::new(0, ListAlignment::Top, px(200.)));
            let old = b.item_count();
            if n != old {
                if n > old {
                    b.splice(old..old, n - old);
                } else {
                    b.splice(n..old, 0);
                }
                let head = t.head + self.head as usize;
                if head < self.list.item_count() {
                    self.list.splice(head..head + 1, 1);
                }
            }
            self.boxes.insert(you, b);
        }
    }
}

impl AgentTab {
    /// Item `ix`'s row laid out again in every view showing it (its height changed), in its turn's
    /// box too (`Pane::relayout`).
    pub(super) fn relayout_item(&self, ix: usize) {
        for pane in self.panes.values() {
            if let Ok(k) = pane.cache.order().binary_search(&ix) {
                let k = k + pane.head as usize;
                if k < pane.list.item_count() {
                    pane.relayout(k);
                }
            }
        }
    }

    /// Turn `fold`'s box: its folding rows (`head..tail`) as `chat_row` draws them inside a box.
    pub(super) fn turn_box(&self, fold: &TurnFold, look: &Rc<Look>) -> AnyElement {
        let Some(state) = self.pane().boxes.get(&fold.you).cloned() else {
            return div().into_any_element();
        };
        let (view, look) = (look.view.clone(), look.clone());
        let first = fold.turn.head + self.pane().head as usize;
        let height = box_height(&state);
        // Opening or folding (the fold motion chore): its share of the height, clipped, faded in as much.
        let shown = self.unfold_shown(UnfoldKind::Turn, fold.you).unwrap_or(1.0);
        let latch = self
            .pane()
            .latches
            .get(&fold.you)
            .cloned()
            .unwrap_or_default();
        let rows = list(state.clone(), move |j, _, cx| match view.upgrade() {
            Some(tab) => tab.read(cx).chat_row(first + j, &look, true),
            None => div().into_any_element(),
        })
        .w_full()
        .h(height);
        let measured = state.clone();
        let wheel = gpui::canvas(
            move |bounds, window, _| {
                // Laid out again this frame: another height next frame if it moved.
                if (box_height(&measured) - height).abs() > px(0.5) {
                    window.refresh();
                }
                window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal)
            },
            move |_, hitbox, window, _| {
                window.on_mouse_event(move |e: &ScrollWheelEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    let dy = e.delta.pixel_delta(px(20.)).y;
                    let at = -state.scroll_px_offset_for_scrollbar().y;
                    let to = (at - dy).clamp(px(0.), state.max_offset_for_scrollbar().y);
                    // A gesture stays where it started (the fold motion chore): the box's stops at its end.
                    let route = latch.borrow_mut().route(
                        hitbox.should_handle_scroll(window),
                        e.touch_phase == TouchPhase::Started,
                        Instant::now(),
                        to != at,
                    );
                    match route {
                        Route::Scroll => {
                            state.scroll_by(to - at);
                            cx.stop_propagation();
                            window.refresh();
                        }
                        Route::Swallow => cx.stop_propagation(),
                        Route::Pass => {}
                    }
                });
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        let drawn = div()
            .relative()
            .w_full()
            .child(rows)
            .child(wheel)
            .when(shown < 1.0, |d| {
                d.h(height * shown).overflow_hidden().opacity(shown)
            });
        self.marked("turn-box", drawn).into_any_element()
    }
}

/// The box's height: its rows' as last laid out (all of them are while they fit), at most
/// `TURN_BOX_MAX`; the most until it was laid out once.
fn box_height(state: &ListState) -> Pixels {
    let most = px(TURN_BOX_MAX);
    let view = state.viewport_bounds();
    let past = state.max_offset_for_scrollbar().y;
    let rows = if past > px(0.) {
        Some(past + view.size.height)
    } else {
        match state.item_count() {
            0 => Some(px(0.)),
            n => state
                .bounds_for_item(n - 1)
                .map(|b| b.bottom() - view.top()),
        }
    };
    rows.map_or(most, |h| h.min(most))
}

#[cfg(feature = "ui-shots")]
impl AgentTab {
    /// Scenes: the shown view's first opened turn's box.
    pub fn shot_turn_box(&self) -> Option<ListState> {
        let pane = self.pane();
        pane.turns
            .iter()
            .filter_map(|t| pane.cache.order().get(t.head - 1))
            .find_map(|you| pane.boxes.get(you).cloned())
    }
}
