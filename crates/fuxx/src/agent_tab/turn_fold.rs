//! The turn fold in the agent tab (chore 52; the rule is `agent_turns`): Main's turns, found
//! after each sync of its rows; a turn's fold line on the row after your message; the rows it
//! hides laid out again when they fold or open; and each live turn's start and end, for the
//! line's "Worked for".

use super::*;
use crate::agent_turns::{Kind, Turn};

/// The folded or opened turn's line (chore 56): one plain line of words.
const TURN_LINE: f32 = 24.0;

/// A row's place in a turn fold, kept per row to lay out again only the rows whose place changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mark {
    Shown,
    Hidden,
    Head { opened: bool },
}

/// The turn a row belongs to: the turn, whether it is opened, and your message's item (its key).
pub(super) struct TurnFold {
    pub turn: Turn,
    pub opened: bool,
    pub you: usize,
}

/// What `tracks_open` holds for an opened turn: your message's item.
fn key(you: usize) -> String {
    crate::agent_unfold::unfold_key(crate::agent_unfold::UnfoldKind::Turn, you)
}

fn kind_of(item: &Item) -> Kind {
    match item {
        Item::You { .. } => Kind::You,
        Item::Agent {
            ends_turn: true, ..
        } => Kind::Answer,
        Item::Agent { .. } => Kind::Agent,
        Item::Tool { .. } => Kind::Tool,
        Item::Permission { answer: None, .. } | Item::Question { reply: None, .. } => Kind::Ask,
        Item::Permission { plan: Some(_), .. } => Kind::Plan,
        _ => Kind::Other,
    }
}

impl AgentTab {
    /// Main's turns found again (none in a lane's view), and the rows whose place in them
    /// changed laid out again: GPUI's list keeps a row's height until it is spliced.
    pub(super) fn refold(&mut self) {
        let main = self.view == fuxx_agent::agent_lanes::View::Main;
        let items = self.conversation.items();
        let Some(pane) = self.panes.get_mut(&self.view) else {
            return;
        };
        let order = pane.cache.order();
        let kinds: Vec<Kind> = if main {
            order.iter().map(|&ix| kind_of(&items[ix])).collect()
        } else {
            Vec::new()
        };
        let turns = crate::agent_turns::turns(&kinds);
        let cards = done_card::card_rows(&self.done_cards, &kinds, order);
        let mut marks = vec![Mark::Shown; order.len()];
        // Chore after M11ba: an opened turn's rows are drawn in its box (`agent_turn_box`), on
        // its line's row, so they hide here as when folded.
        let mut opened_turns = Vec::new();
        for t in &turns {
            let you = order[t.head - 1];
            let opened = self.tracks_open.contains(&key(you));
            marks[t.head] = Mark::Head { opened };
            marks[t.head + 1..t.tail].fill(Mark::Hidden);
            if opened {
                opened_turns.push((you, t));
            } else if let Some(kept) = t.kept {
                // Your turn's first answer stays shown under the folded line (your pick,
                // 2026-12-12); opened, its box draws it with the rest.
                marks[kept] = Mark::Shown;
            }
        }
        let head = pane.head as usize;
        let mut k = 0;
        let same = marks.len().min(pane.turn_marks.len());
        while k < same {
            if marks[k] == pane.turn_marks[k] {
                k += 1;
                continue;
            }
            let start = k;
            while k < same && marks[k] != pane.turn_marks[k] {
                k += 1;
            }
            pane.list.splice(start + head..k + head, k - start);
        }
        pane.turn_marks = marks;
        pane.keep_boxes(&opened_turns);
        pane.turns = turns;
        // A Done card come, gone, moved or taken again: its rows laid out again.
        let mut moved: Vec<usize> = pane
            .card_rows
            .iter()
            .filter(|r| !cards.contains(r))
            .chain(cards.iter().filter(|r| !pane.card_rows.contains(r)))
            .map(|r| r.0 + head)
            .filter(|&r| r < pane.list.item_count())
            .collect();
        moved.sort_unstable();
        moved.dedup();
        for r in moved {
            pane.list.splice(r..r + 1, 1);
        }
        pane.card_rows = cards;
    }

    /// Row `k`'s turn (its fold line, or a row it hides), if any.
    pub(super) fn turn_fold(&self, k: usize) -> Option<TurnFold> {
        let pane = self.pane();
        let turn = crate::agent_turns::turn_at(&pane.turns, k)?.clone();
        let you = *pane.cache.order().get(turn.head - 1)?;
        Some(TurnFold {
            opened: self.tracks_open.contains(&key(you)),
            turn,
            you,
        })
    }

    /// The fold line of turn `fold` (on the row of item `ix`): "Worked for 5m 41s · 9 steps"
    /// ("Working for …" while it goes on), its failed calls, a chevron; the whole line folds or
    /// opens it.
    pub(super) fn turn_line(&self, fold: &TurnFold, ix: usize, look: &Look) -> Stateful<gpui::Div> {
        let items = self.conversation.items();
        let order = self.pane().cache.order();
        let t = &fold.turn;
        let (live, took) = self.turn_clock(fold);
        let failed = order[t.head..t.end]
            .iter()
            .filter(|&&i| {
                matches!(
                    &items[i],
                    Item::Tool {
                        ok: Some(false),
                        ..
                    }
                )
            })
            .count();
        let words = crate::agent_turns::words(t.steps, took, live);
        // Chore 56 (your pick A): plain dim words and a chevron, no card; brighter on hover.
        let c = &look.c;
        let you = fold.you;
        // Folding (the fold motion chore): still drawn open, but its chevron says where it goes.
        let folding = self.unfold_folding(crate::agent_unfold::UnfoldKind::Turn, you);
        let (view, opened, key) = (look.view.clone(), fold.opened && !folding, key(you));
        div()
            .id(("agent-turn-fold", ix))
            .h(px(TURN_LINE))
            .flex()
            .items_center()
            .gap(px(6.))
            .whitespace_nowrap()
            .text_size(px(text::UI))
            .text_color(hsla(c.dim))
            .cursor_pointer()
            .hover(|d| d.text_color(hsla(c.text)))
            .children(tracks::fold_words(&words, failed, None, c))
            .child(fuxx_ui::icons::icon(
                if opened {
                    fuxx_ui::icons::Icon::ChevronUp
                } else {
                    fuxx_ui::icons::Icon::ChevronDown
                },
                px(12.),
                hsla(c.dim),
            ))
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                cx.stop_propagation();
                let key = key.clone();
                view.update(cx, |this, cx| {
                    // Folds or opens with motion (the fold motion chore); a fold ends in `unfold_step`.
                    use crate::agent_unfold::UnfoldKind::Turn;
                    if opened {
                        this.unfold_start(Turn, you, false, cx)
                    } else {
                        if !this.tracks_open.contains(&key) {
                            this.toggle_tracks_open(key, cx);
                        }
                        this.unfold_start(Turn, you, true, cx)
                    }
                })
                .ok();
            })
    }

    /// An opened turn's row hung off its rail (chore 56): a hairline down its left, `gap` above
    /// it inside the rail so the line runs on between rows.
    pub(super) fn turn_rail(&self, body: AnyElement, gap: f32, look: &Look) -> AnyElement {
        div()
            .w_full()
            .ml(px(4.))
            .pl(px(14.))
            .pt(px(gap))
            .border_l_1()
            .border_color(hsla(look.c.panel_border))
            .child(body)
            .into_any_element()
    }

    /// Whether turn `fold` goes on (the shown view's last, while it works), and how long it took
    /// or has taken so far (None for a turn only restored).
    fn turn_clock(&self, fold: &TurnFold) -> (bool, Option<std::time::Duration>) {
        let live = fold.turn.end == self.pane().cache.order().len() && self.view_busy();
        let took = self.turn_times.get(&fold.you).and_then(|&(start, end)| {
            let end = if live { Some(Instant::now()) } else { end };
            end.map(|e| e.saturating_duration_since(start))
        });
        (live, took)
    }

    /// Whether row `k` is inside an opened turn's folding part (chore 56: drawn plain on its
    /// rail, its messages quieter as the steps' headings).
    pub(super) fn in_open_turn(&self, k: usize) -> bool {
        self.turn_fold(k).is_some_and(|f| f.opened)
    }

    /// Each live turn's start and end, by your message's item (the line's "Worked for"): it
    /// starts when the tab is seen working after your message, ends when it is seen idle again.
    /// A turn only restored has none.
    pub(super) fn note_turn_times(&mut self) {
        let items = self.conversation.items();
        self.turn_times
            .retain(|&ix, _| matches!(items.get(ix), Some(Item::You { .. })));
        let Some(you) = self.conversation.latest_you() else {
            return;
        };
        let now = Instant::now();
        if self.working() {
            self.turn_times.entry(you).or_insert((now, None));
        } else if let Some((_, end)) = self.turn_times.get_mut(&you) {
            end.get_or_insert(now);
        }
        self.note_done_card();
    }
}

#[cfg(feature = "ui-shots")]
impl AgentTab {
    /// Scenes: the words of the shown view's first turn that folds, and whether it is opened.
    pub fn shot_turn_line(&self) -> Option<(String, bool)> {
        let pane = self.pane();
        let head = pane.turns.first()?.head;
        let fold = self.turn_fold(head)?;
        let (live, took) = self.turn_clock(&fold);
        Some((
            crate::agent_turns::words(fold.turn.steps, took, live),
            fold.opened,
        ))
    }
}
