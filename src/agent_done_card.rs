//! The Done card (chore after M11ba, 2026-12-08, your picture): a finished turn ends with a card
//! in the chat, under its last row, in place of the Done line pinned over the box: "✓ Done ·
//! 9:02 · 2 files changed +41 −7", a row per changed file (a click opens its diff tab, ⌥ the
//! file) and Review (the right sidebar's Changes). Nothing changed: the header line alone. Only
//! a turn this tab saw end gets one (its ledger then), kept by your message's item.

use super::*;
use crate::agent_ledger::{Ledger, LedgerCache};
use crate::agent_status_line::{Chip, ChipKind, ChipState};
use crate::changed_files::{FileFacts, FileRow, How, files_list, total};

/// The card's sizes (the fold motion chore, your "the padding is also too much"): its header's room above and below
/// and at the sides, the file list's room above and below, a file row's height and its own side room.
const HEAD_Y: f32 = 8.0;
const HEAD_X: f32 = 10.0;
pub(super) const LIST_Y: f32 = 4.0;
pub(super) const CARD_ROW: f32 = 22.0;
const FILE_X: f32 = 6.0;

/// The opened file list's height: its rows and its room above and below (nothing when no file changed).
pub(super) fn list_height(files: usize) -> f32 {
    if files == 0 {
        return 0.0;
    }
    files as f32 * CARD_ROW + 2.0 * LIST_Y
}

/// A finished turn's card: its ledger when it ended, what git said of its files, how long it
/// took, and how many items the conversation had then (taken again when more came).
pub(super) struct DoneCard {
    ledger: Ledger,
    facts: HashMap<PathBuf, FileFacts>,
    took: Option<std::time::Duration>,
    at: usize,
}

/// The card's header: "Done · 9:02 · 2 files changed +41 −7 · checks passed".
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Head {
    pub took: Option<std::time::Duration>,
    pub files: usize,
    pub plus: u32,
    pub minus: u32,
    pub checks: Option<String>,
}

impl Head {
    /// "Done · 9:02".
    fn lead(&self) -> String {
        std::iter::once("Done".to_string())
            .chain(self.took.map(crate::agent_lanes::clock))
            .collect::<Vec<_>>()
            .join(crate::agent_ledger::SEP)
    }

    /// "2 files changed" (None: nothing changed).
    fn files_words(&self) -> Option<String> {
        match self.files {
            0 => None,
            1 => Some("1 file changed".into()),
            n => Some(format!("{n} files changed")),
        }
    }

    /// The header as one line (the tests' and the scenes' view of it).
    #[cfg(any(test, feature = "ui-shots"))]
    pub fn joined(&self) -> String {
        let sep = crate::agent_ledger::SEP;
        let mut out = self.lead();
        if let Some(files) = self.files_words() {
            out.push_str(&format!("{sep}{files}"));
            if self.plus > 0 {
                out.push_str(&format!(" +{}", self.plus));
            }
            if self.minus > 0 {
                out.push_str(&format!(" \u{2212}{}", self.minus));
            }
        }
        if let Some(checks) = &self.checks {
            out.push_str(&format!("{sep}{checks}"));
        }
        out
    }
}

/// The checks' words from the status row's checks chip: passed, ran, or what still fails.
pub(super) fn checks_words(chip: &Chip) -> String {
    match chip.state {
        ChipState::Passed => "checks passed".into(),
        ChipState::Ran | ChipState::Quiet => "checks ran".into(),
        ChipState::Running => "checks running".into(),
        ChipState::Failed => format!("{} failing", chip.text),
    }
}

/// Each Done card's place in the shown view: (its turn's last row, your message's item, how
/// many items it was taken at). Main only (`kinds` is empty in a lane's view).
pub(super) fn card_rows(
    cards: &HashMap<usize, DoneCard>,
    kinds: &[crate::agent_turns::Kind],
    order: &[usize],
) -> Vec<(usize, usize, usize)> {
    crate::agent_turns::turn_ends(kinds)
        .into_iter()
        .filter_map(|(you_row, last)| {
            let you = order[you_row];
            cards.get(&you).map(|c| (last, you, c.at))
        })
        .collect()
}

impl AgentTab {
    /// The latest turn's card, taken (again) when it is Done and the conversation moved since:
    /// Main's ledger built afresh (whichever view is shown), how long the turn took.
    pub(super) fn note_done_card(&mut self) {
        if self.status() != Status::Done {
            return;
        }
        let Some(you) = self.conversation.latest_you() else {
            return;
        };
        let at = self.conversation.items().len();
        if self.done_cards.get(&you).is_some_and(|c| c.at == at) {
            return;
        }
        let main = crate::agent_lanes::View::Main;
        let cwd = &self.start.cwd;
        let Some(Some(ledger)) =
            LedgerCache::default().sync(&self.conversation, &main, None, &self.tool_times, cwd)
        else {
            return;
        };
        let took = self
            .turn_times
            .get(&you)
            .and_then(|&(start, end)| end.map(|e| e.saturating_duration_since(start)));
        let facts = match self.done_cards.remove(&you) {
            Some(card) => card.facts,
            None => self.ledger_facts.clone(),
        };
        self.done_cards.insert(
            you,
            DoneCard {
                ledger,
                facts,
                took,
                at,
            },
        );
    }

    /// What git said of the latest turn's files, onto its card too (it may come after the card).
    pub(super) fn done_card_facts(&mut self) {
        let Some(you) = self.conversation.latest_you() else {
            return;
        };
        if let Some(card) = self.done_cards.get_mut(&you) {
            card.facts
                .extend(self.ledger_facts.iter().map(|(p, f)| (p.clone(), *f)));
        }
    }

    /// The cards of turns from item `from` on forgotten: `/clear` (all), a rewind (the cut).
    pub(super) fn forget_done_cards(&mut self, from: usize) {
        self.done_cards.retain(|&you, _| you < from);
    }

    /// Whether the chat shows Done in the latest turn's card (Main's view, the turn done): the
    /// folder tab's mark then hides, as it did for the Done line the card took over from.
    pub(super) fn done_card_shown(&self) -> bool {
        self.shown_status() == Status::Done
            && self.view == crate::agent_lanes::View::Main
            && self
                .conversation
                .latest_you()
                .is_some_and(|you| self.done_cards.contains_key(&you))
    }

    /// Row `k` drawn as nothing but its card (a row folded away that ends a turn: the review's
    /// finding 2), or nothing.
    pub(super) fn card_alone(&self, k: usize, look: &Look) -> AnyElement {
        match self.card_at(k, look) {
            Some(card) => div()
                .w_full()
                .px(px(AREA_X))
                .flex()
                .flex_col()
                .child(super::rows::centred(card))
                .into_any_element(),
            None => div().into_any_element(),
        }
    }

    /// The card under row `k`, when a turn ends on it.
    pub(super) fn card_at(&self, k: usize, look: &Look) -> Option<AnyElement> {
        let &(_, you, _) = self.pane().card_rows.iter().find(|r| r.0 == k)?;
        let card = self.done_cards.get(&you)?;
        Some(self.done_card(you, card, look))
    }

    /// A card's header and its changed files (those in the project).
    fn card_parts(&self, card: &DoneCard) -> (Head, Vec<FileRow>) {
        let roots = self.project_roots();
        let list = files_list(&card.ledger, &card.facts, &roots);
        let (files, plus, minus) = total(&list.inside);
        let checks = crate::agent_status_line::chips(&card.ledger, &roots)
            .into_iter()
            .find(|c| c.kind == ChipKind::Checks)
            .map(|c| checks_words(&c));
        let rows = list
            .inside
            .into_iter()
            .flat_map(|g| g.rows)
            .filter(|r| r.how == How::Changed)
            .collect();
        (
            Head {
                took: card.took,
                files,
                plus,
                minus,
                checks,
            },
            rows,
        )
    }

    /// The card: its header, then (when files changed, in a bordered card) Review and a row per
    /// file. Its id holds `you` (the message it answers), so each card's Review and rows are its
    /// own: two cards with the same ids share one click state, and the second never clicks.
    fn done_card(&self, you: usize, card: &DoneCard, look: &Look) -> AnyElement {
        use crate::agent_chat::chat;
        let c = &look.c;
        let (head, rows) = self.card_parts(card);
        let sep = crate::agent_ledger::SEP.trim_start().to_string();
        let header = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(text::META))
            .text_color(hsla(c.dim))
            .child(crate::status_mark::done_check(c.dim, px(12.)))
            .child(head.lead())
            .when_some(head.files_words(), |d, files| {
                d.child(format!("{sep}{files}"))
                    .when(head.plus > 0, |d| {
                        d.child(
                            div()
                                .text_color(hsla(c.tool_ok))
                                .child(format!("+{}", head.plus)),
                        )
                    })
                    .when(head.minus > 0, |d| {
                        d.child(
                            div()
                                .text_color(hsla(c.failed))
                                .child(format!("\u{2212}{}", head.minus)),
                        )
                    })
            })
            .when_some(head.checks.clone(), |d, checks| {
                d.child(format!("{sep}{checks}"))
            });
        let body = if rows.is_empty() {
            div().child(header)
        } else {
            let view = look.view.clone();
            let review = div()
                .id("agent-done-review")
                .flex_none()
                .px(px(10.))
                .py(px(3.))
                .rounded(px(6.))
                .border_1()
                .border_color(hsla(c.panel_border))
                .text_size(px(text::META))
                .text_color(hsla(c.panel_text))
                .cursor_pointer()
                .hover(|d| d.bg(hsla(c.panel_hover)))
                .child("Review")
                // Its press is its own: it never folds or opens the card.
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, _, cx| {
                    view.update(cx, |_, cx| cx.emit(AgentTabEvent::OpenChanges))
                        .ok();
                });
            // The fold motion chore: folded by default; the header opens or folds it, with motion.
            use crate::agent_unfold::UnfoldKind::Done;
            let open = self.done_open.contains(&you) && !self.unfold_folding(Done, you);
            let shown = self.unfold_shown(Done, you);
            let chevron = crate::icons::icon(
                if open {
                    crate::icons::Icon::ChevronUp
                } else {
                    crate::icons::Icon::ChevronDown
                },
                px(12.),
                hsla(c.dim),
            );
            let view = look.view.clone();
            let head = div()
                .id(("agent-done-head", you))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .px(px(HEAD_X))
                .py(px(HEAD_Y))
                .cursor_pointer()
                .child(header.child(chevron))
                .child(self.marked("done-review", review))
                .on_click(move |_, _, cx| {
                    view.update(cx, |this, cx| {
                        if open {
                            this.unfold_start(Done, you, false, cx)
                        } else {
                            this.done_open.insert(you);
                            this.unfold_start(Done, you, true, cx)
                        }
                    })
                    .ok();
                });
            let n = rows.len();
            let list = self.done_open.contains(&you).then(|| {
                // The hairline under the header, then the files; drawn at its share while it moves.
                let full = list_height(n) + 1.0;
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .child(div().w_full().h(px(1.)).bg(hsla(c.panel_border)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .px(px(HEAD_X - FILE_X))
                            .py(px(LIST_Y))
                            .children(
                                rows.into_iter()
                                    .enumerate()
                                    .map(|(i, r)| self.card_file(i, r, look)),
                            ),
                    )
                    .when_some(shown.filter(|s| *s < 1.0), |d, s| {
                        d.h(px(full * s)).overflow_hidden().opacity(s)
                    })
            });
            div()
                .flex()
                .flex_col()
                .rounded(px(8.))
                .border_1()
                .border_color(hsla(c.panel_border))
                .bg(hsla(c.panel))
                .child(head)
                .children(list)
        };
        div()
            .id(("agent-done-card", you))
            .w_full()
            .max_w(px(chat::COLUMN_MAX))
            .pt(px(chat::GAP_ITEM))
            .pl(px(chat::AVATAR + chat::AVATAR_GAP))
            .child(self.marked("done-card", body))
            .into_any_element()
    }

    /// A changed file's row: its path from the project and its +/−; a click opens its diff tab
    /// (⌥: the file). Probed as `done-file:<path>`.
    fn card_file(&self, i: usize, file: FileRow, look: &Look) -> AnyElement {
        let c = &look.c;
        let label = self
            .project_roots()
            .iter()
            .find_map(|r| file.path.strip_prefix(r).ok())
            .unwrap_or(&file.path)
            .to_string_lossy()
            .into_owned();
        let (view, path) = (look.view.clone(), file.path.clone());
        let counts = div()
            .flex_none()
            .flex()
            .gap(px(6.))
            .text_size(px(text::META))
            .when_some(file.plus.filter(|p| *p > 0), |d, p| {
                d.child(div().text_color(hsla(c.tool_ok)).child(format!("+{p}")))
            })
            .when_some(file.minus.filter(|m| *m > 0), |d, m| {
                d.child(
                    div()
                        .text_color(hsla(c.failed))
                        .child(format!("\u{2212}{m}")),
                )
            });
        let name = div()
            .min_w(px(0.))
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis_start()
            .font_family(look.mono.clone())
            .text_size(px(text::META))
            .text_color(hsla(c.panel_text))
            .child(label.clone());
        let row = div()
            .id(("agent-done-file", i))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .px(px(FILE_X))
            .h(px(CARD_ROW))
            .rounded(px(4.))
            .cursor_pointer()
            .hover(|d| d.bg(hsla(c.panel_hover)))
            .child(name)
            .child(counts)
            .on_click(move |event, _, cx| {
                let path = path.clone();
                let alt = event.modifiers().alt;
                view.update(cx, |_, cx| {
                    cx.emit(if alt {
                        AgentTabEvent::OpenFile(path)
                    } else {
                        AgentTabEvent::OpenDiff(path)
                    })
                })
                .ok();
            });
        self.marked_row(format!("done-file:{label}"), row)
            .into_any_element()
    }
}

#[cfg(feature = "ui-shots")]
impl AgentTab {
    /// Scenes: the latest Done card's header words.
    pub fn shot_done_card(&self) -> Option<String> {
        let card = self
            .done_cards
            .iter()
            .max_by_key(|(you, _)| **you)
            .map(|(_, c)| c)?;
        Some(self.card_parts(card).0.joined())
    }
}

#[cfg(test)]
#[path = "agent_done_card_tests.rs"]
mod tests;
