//! An agent's question on the phone, part by part: a tap picks an option (several-choice parts toggle ☑ until
//! [Done]); once every part has an answer, the whole question goes to the tab. Typed answers fill parts too
//! (`cards::typed`).

use crate::cards::{Card, CardKind, DONE, Labels, rows};
use crate::{CardId, Out, Remote, Step, ToTab};
use fuxx_base::ids::TabId;

impl Remote {
    pub(crate) fn part_tapped(&mut self, card: CardId, choice: u8) -> Step {
        let Some(Card {
            tab,
            text,
            kind:
                CardKind::Part {
                    index,
                    options,
                    multi,
                    picked,
                },
            ..
        }) = self.push.cards.get_mut(&card)
        else {
            return Step::default();
        };
        let (tab, index) = (*tab, *index);
        if *multi && choice != DONE {
            let Some(p) = picked.get_mut(usize::from(choice)) else {
                return Step::default();
            };
            *p = !*p;
            let buttons = rows(card, part_rows(options, true, picked));
            return Step {
                out: vec![Out::EditCard {
                    card,
                    text: text.clone(),
                    buttons,
                }],
                to_tab: Vec::new(),
            };
        }
        let labels: Vec<String> = if *multi {
            options
                .iter()
                .zip(picked.iter())
                .filter(|(_, p)| **p)
                .map(|(o, _)| o.clone())
                .collect()
        } else {
            match options.get(usize::from(choice)) {
                Some(o) => vec![o.clone()],
                None => return Step::default(),
            }
        };
        let shown = labels.join(", ");
        if let Some(slot) = self.asked(tab).and_then(|a| a.answers.get_mut(index)) {
            *slot = Some((labels, None));
        }
        let out = self
            .settle(card, &format!("→ {shown}"), "Answered")
            .into_iter()
            .collect();
        Step {
            out,
            to_tab: self.question_done(tab).into_iter().collect(),
        }
    }

    /// The whole question's answer, once every part has one.
    pub(crate) fn question_done(&mut self, tab: TabId) -> Option<ToTab> {
        let asked = self.asked(tab)?;
        let answers: Option<Vec<_>> = asked.answers.iter().cloned().collect();
        Some(ToTab::AnswerQuestion {
            tab,
            id: asked.id.clone(),
            answers: answers?,
        })
    }
}

/// A question part's buttons: one per option (☑ when picked), and [Done] for a several-choice part.
pub(crate) fn part_rows(options: &[String], multi: bool, picked: &[bool]) -> Labels {
    let mut labels: Labels = options
        .iter()
        .enumerate()
        .map(|(i, o)| {
            let mark = if picked.get(i).copied().unwrap_or(false) {
                "☑ "
            } else {
                ""
            };
            vec![(format!("{mark}{o}"), u8::try_from(i).unwrap_or(DONE - 1))]
        })
        .collect();
    if multi {
        labels.push(vec![("Done".into(), DONE)]);
    }
    labels
}
