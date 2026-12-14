//! Decisions on the phone, as cards with buttons: a permission ([Allow] [Deny] — never "always"), each part of an
//! agent's question (its options; several-choice parts toggle ☑ and send on [Done]), a finished plan as a file
//! ([Approve] [Keep planning]), and a list of models or modes. First answer wins: a card answered on the phone stops
//! taking taps, and one answered at the Mac (or by your typed message) is edited to say how.

use crate::remote::{Draft, NOT_REMOTE, ack};
use crate::{
    Button, CardId, Choice, OpenAsk, Out, PhoneAnswer, Pick, Place, Remote, Step, TabView, ToTab,
};
use fuxx_base::ids::TabId;

/// The choice a several-choice part's [Done] button carries.
pub(crate) const DONE: u8 = u8::MAX;
const EARLIER: &str = "This card is from an earlier run of fuxx.";
const OUT_OF_DATE: &str = "That button is out of date.";
const SEND_NOTE: &str = "Send your note.";

/// One card fuxx posted this run.
#[derive(Debug)]
pub(crate) struct Card {
    tab: TabId,
    /// The agent's id for the ask (empty for a model or mode list).
    ask: String,
    text: String,
    kind: CardKind,
    /// How it was answered, once it was.
    settled: Option<String>,
}

#[derive(Debug)]
enum CardKind {
    Permission,
    Plan,
    Part {
        index: usize,
        options: Vec<String>,
        multi: bool,
        picked: Vec<bool>,
    },
    Choices {
        models: bool,
        choices: Vec<Choice>,
    },
}

/// The ask a tab's cards stand for.
#[derive(Debug)]
pub(crate) struct AskCards {
    pub(crate) id: String,
    plan: bool,
    question: bool,
    cards: Vec<CardId>,
    /// You typed a message while it was open (so the agent took it as the answer).
    by_text: bool,
    /// Each question part's answer so far: picked labels and typed text.
    answers: Vec<Option<(Vec<String>, Option<String>)>>,
}

/// Button labels and their choices, a row each.
type Labels = Vec<Vec<(String, u8)>>;

impl Remote {
    /// Cards for a new ask, and edits for the one that went away.
    pub(crate) fn asks_changed(&mut self, tab: TabId, view: &TabView) -> Vec<Out> {
        let now = view.ask.as_ref().map(OpenAsk::id);
        let seen = self.push.seen.entry(tab).or_default();
        if seen.ask.as_ref().map(|a| a.id.as_str()) == now {
            return Vec::new();
        }
        let old = seen.ask.take();
        let mut out = Vec::new();
        if let Some(old) = old {
            let word = view
                .settled
                .iter()
                .rev()
                .find(|s| s.id == old.id)
                .map_or("Answered", |s| s.word.as_str());
            let how = if old.by_text {
                "Answered by your message"
            } else {
                "Answered at the Mac"
            };
            for card in old.cards {
                out.extend(self.settle(card, &format!("{how}: {word}"), word));
            }
        }
        if let Some(ask) = &view.ask {
            out.extend(self.card_ask(tab, ask));
        }
        out
    }

    fn card_ask(&mut self, tab: TabId, ask: &OpenAsk) -> Vec<Out> {
        let id = ask.id().to_string();
        let mut asked = AskCards {
            id: id.clone(),
            plan: false,
            question: false,
            cards: Vec::new(),
            by_text: false,
            answers: Vec::new(),
        };
        let mut out = Vec::new();
        let mut post = |r: &mut Remote,
                        text: String,
                        kind: CardKind,
                        file: Option<(String, String)>,
                        labels: Labels| {
            let card = r.new_card(Card {
                tab,
                ask: id.clone(),
                text: text.clone(),
                kind,
                settled: None,
            });
            asked.cards.push(card);
            out.extend(r.push_to(
                tab,
                Draft {
                    text,
                    file,
                    buttons: rows(card, labels),
                    card: Some(card),
                },
            ));
        };
        match ask {
            OpenAsk::Permission { what, detail, .. } => {
                let text = match detail {
                    Some(d) => format!("Permission: {what}\n\n{d}"),
                    None => format!("Permission: {what}"),
                };
                post(
                    self,
                    text,
                    CardKind::Permission,
                    None,
                    vec![vec![("Allow".into(), 0), ("Deny".into(), 1)]],
                );
            }
            OpenAsk::Plan {
                title, markdown, ..
            } => {
                asked.plan = true;
                let file = Some(("plan.md".to_string(), markdown.clone()));
                let labels = vec![vec![("Approve".into(), 0), ("Keep planning".into(), 1)]];
                post(
                    self,
                    format!("Plan ready: {title}"),
                    CardKind::Plan,
                    file,
                    labels,
                );
            }
            OpenAsk::Question { parts, .. } => {
                asked.question = true;
                asked.answers = vec![None; parts.len()];
                for (index, part) in parts.iter().enumerate() {
                    let hint = match (part.options.is_empty(), part.multi) {
                        (true, _) => "\n\nReply with your answer.",
                        (false, true) => "\n\nPick any, then Done.",
                        (false, false) => "",
                    };
                    let picked = vec![false; part.options.len()];
                    let labels = part_rows(&part.options, part.multi, &picked);
                    let kind = CardKind::Part {
                        index,
                        options: part.options.clone(),
                        multi: part.multi,
                        picked,
                    };
                    post(self, format!("{}{hint}", part.text), kind, None, labels);
                }
            }
        }
        self.push.seen.entry(tab).or_default().ask = Some(asked);
        out
    }

    /// A card listing models or modes (`now` marked), posted in `place`.
    pub(crate) fn choices_card(
        &mut self,
        tab: TabId,
        place: Place,
        text: String,
        models: bool,
        choices: Vec<Choice>,
        now: Option<&str>,
    ) -> Step {
        let labels = choices
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let mark = if Some(c.id.as_str()) == now {
                    "• "
                } else {
                    ""
                };
                vec![(
                    format!("{mark}{}", c.label),
                    u8::try_from(i).unwrap_or(DONE - 1),
                )]
            })
            .collect();
        let kind = CardKind::Choices { models, choices };
        let card = self.new_card(Card {
            tab,
            ask: String::new(),
            text: text.clone(),
            kind,
            settled: None,
        });
        let draft = Draft {
            text,
            file: None,
            buttons: rows(card, labels),
            card: Some(card),
        };
        Step {
            out: vec![draft.to(place)],
            to_tab: Vec::new(),
        }
    }

    /// A button tapped.
    pub(crate) fn tapped(&mut self, tap: String, card: CardId, choice: u8) -> Step {
        let Some(c) = self.push.cards.get(&card) else {
            return ack(tap, EARLIER);
        };
        if let Some(word) = &c.settled {
            return ack(tap, &format!("Already answered: {word}"));
        }
        let tab = c.tab;
        if !self.is_on(tab) {
            return ack(tap, NOT_REMOTE);
        }
        let ask = c.ask.clone();
        let mut step = match &c.kind {
            CardKind::Permission => {
                let (answer, word) = if choice == 0 {
                    (PhoneAnswer::Allow, "Allowed")
                } else {
                    (PhoneAnswer::Deny, "Denied")
                };
                self.answered(
                    card,
                    word,
                    ToTab::Answer {
                        tab,
                        id: ask,
                        answer,
                    },
                )
            }
            CardKind::Plan if choice == 0 => self.answered(
                card,
                "Approved",
                ToTab::Answer {
                    tab,
                    id: ask,
                    answer: PhoneAnswer::Approve,
                },
            ),
            CardKind::Plan => Step {
                out: self.push_to(tab, Draft::text(SEND_NOTE)),
                to_tab: Vec::new(),
            },
            CardKind::Part { .. } => self.part_tapped(card, choice),
            CardKind::Choices { models, choices } => {
                let Some(c) = choices.get(usize::from(choice)) else {
                    return ack(tap, OUT_OF_DATE);
                };
                let pick = if *models {
                    Pick::Model(c.id.clone())
                } else {
                    Pick::Mode(c.id.clone())
                };
                let label = c.label.clone();
                self.answered(card, &label, ToTab::Choose { tab, pick })
            }
        };
        step.out.push(Out::Ack { tap, text: None });
        step
    }

    /// Words typed in a remote tab's topic: a plan's note, a question part's answer, or a message for the agent.
    pub(crate) fn typed(&mut self, tab: TabId, text: String) -> Step {
        let Some(asked) = self.asked(tab) else {
            return send(tab, text);
        };
        if asked.plan {
            let (id, card) = (asked.id.clone(), asked.cards[0]);
            let answer = ToTab::Answer {
                tab,
                id,
                answer: PhoneAnswer::KeepPlanning(text),
            };
            return self.answered(card, "Kept planning", answer);
        }
        if let Some(index) = asked
            .answers
            .iter()
            .position(Option::is_none)
            .filter(|_| asked.question)
        {
            asked.answers[index] = Some((Vec::new(), Some(text.clone())));
            let card = asked.cards[index];
            let out = self
                .settle(card, &format!("→ {text}"), "Answered")
                .into_iter()
                .collect();
            return Step {
                out,
                to_tab: self.question_done(tab).into_iter().collect(),
            };
        }
        asked.by_text = true;
        send(tab, text)
    }

    fn part_tapped(&mut self, card: CardId, choice: u8) -> Step {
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
    fn question_done(&mut self, tab: TabId) -> Option<ToTab> {
        let asked = self.asked(tab)?;
        let answers: Option<Vec<_>> = asked.answers.iter().cloned().collect();
        Some(ToTab::AnswerQuestion {
            tab,
            id: asked.id.clone(),
            answers: answers?,
        })
    }

    /// Settles `card` as answered on the phone with `word`, and runs `then`.
    fn answered(&mut self, card: CardId, word: &str, then: ToTab) -> Step {
        let out = self.settle(card, &format!("{word} from the phone"), word);
        Step {
            out: out.into_iter().collect(),
            to_tab: vec![then],
        }
    }

    /// Marks `card` answered (`word`), editing it to end with `line` and lose its buttons; nothing when it already was.
    fn settle(&mut self, card: CardId, line: &str, word: &str) -> Option<Out> {
        let c = self
            .push
            .cards
            .get_mut(&card)
            .filter(|c| c.settled.is_none())?;
        c.settled = Some(word.to_string());
        Some(Out::EditCard {
            card,
            text: format!("{}\n\n{line}", c.text),
            buttons: Vec::new(),
        })
    }

    fn asked(&mut self, tab: TabId) -> Option<&mut AskCards> {
        self.push.seen.get_mut(&tab)?.ask.as_mut()
    }

    fn new_card(&mut self, card: Card) -> CardId {
        self.push.next_card += 1;
        let id = CardId(self.push.next_card);
        self.push.cards.insert(id, card);
        id
    }
}

fn send(tab: TabId, text: String) -> Step {
    Step {
        out: Vec::new(),
        to_tab: vec![ToTab::Send { tab, text }],
    }
}

/// Buttons, a row each, carrying `card` and their choice.
fn rows(card: CardId, labels: Labels) -> Vec<Vec<Button>> {
    labels
        .into_iter()
        .map(|row| {
            row.into_iter()
                .map(|(label, choice)| Button::Tap {
                    label,
                    card,
                    choice,
                })
                .collect()
        })
        .collect()
}

/// A question part's buttons: one per option (☑ when picked), and [Done] for a several-choice part.
fn part_rows(options: &[String], multi: bool, picked: &[bool]) -> Labels {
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

#[cfg(test)]
#[path = "cards_tests.rs"]
mod tests;
