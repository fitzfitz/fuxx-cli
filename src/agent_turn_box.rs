//! The turn box (chore after M11ba, 2026-12-08, your pick "A with a virtualized list inside"):
//! an opened turn's steps in one box under its "Worked for" line, its own list (only the rows in
//! sight are built), at most `TURN_BOX_MAX` tall. The wheel over it scrolls the box while it can
//! move that way, then the chat: GPUI's list never stops a wheel event, and the chat's (painted
//! later) would hear it first, so the box decides in the capture phase.

use super::turn_fold::TurnFold;
use super::*;
use gpui::{DispatchPhase, ListSizingBehavior, ScrollWheelEvent};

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
    /// Turn `fold`'s box: its folding rows (`head..tail`) as `chat_row` draws them inside a box.
    pub(super) fn turn_box(&self, fold: &TurnFold, look: &Rc<Look>) -> AnyElement {
        let Some(state) = self.pane().boxes.get(&fold.you).cloned() else {
            return div().into_any_element();
        };
        let (view, look) = (look.view.clone(), look.clone());
        let first = fold.turn.head + self.pane().head as usize;
        let rows = list(state.clone(), move |j, _, cx| match view.upgrade() {
            Some(tab) => tab.read(cx).chat_row(first + j, &look, true),
            None => div().into_any_element(),
        })
        .with_sizing_behavior(ListSizingBehavior::Infer)
        .w_full()
        .max_h(px(TURN_BOX_MAX));
        let wheel = gpui::canvas(
            |bounds, window, _| window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal),
            move |_, hitbox, window, _| {
                window.on_mouse_event(move |e: &ScrollWheelEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture || !hitbox.should_handle_scroll(window) {
                        return;
                    }
                    let dy = e.delta.pixel_delta(px(20.)).y;
                    let at = -state.scroll_px_offset_for_scrollbar().y;
                    let to = (at - dy).clamp(px(0.), state.max_offset_for_scrollbar().y);
                    if to != at {
                        state.scroll_by(to - at);
                        cx.stop_propagation();
                        window.refresh();
                    }
                });
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        self.marked(
            "turn-box",
            div().relative().w_full().child(rows).child(wheel),
        )
        .into_any_element()
    }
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
