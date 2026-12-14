//! An agent tab as the phone sees and drives it (Flying fuxx, M11bh): what it shows (`remote_view`: its state, the
//! ask waiting, the asks just settled, the task list read from the conversation itself — not the plan the tab only
//! refreshes while drawn — its subagents, and the models and modes it offers), how its last turn ended, and the phone's
//! answers, messages, picks and `/clear` / `/compact`, each going the way the box's own would. Must not: answer an ask other than the one
//! the phone was shown; take the box's own attachments or move the view you are looking at.

use super::AgentTab;
use super::shared::{COMPACT_IN_CLASSIC, CompactStep};
use crate::agent_box::{Change, chip_effort, effort_on_switch};
use crate::agent_catalog::Lookup;
use crate::shared_commands::Shared;
use fuxx_agent::agent_conversation::{Answer, Conversation, Item, LaneStatus, Reply};
use fuxx_agent::agent_lanes::View;
use fuxx_agent::providers::{Action, QAnswer, TodoState};
use fuxx_remote::{
    Choice, OpenAsk, Part, PhoneAnswer, PhoneRun, Pick, Settled, TabView, Tick, TurnEnd,
};
use gpui::{App, Context};

/// How many asks just settled the view carries (each card on the phone needs only its own).
const SETTLED_KEPT: usize = 8;
const ANSWERED_FROM_PHONE: &str = "Answered from Telegram";

impl AgentTab {
    /// What the phone sees of this tab now. Its title and how long it has been in its state are the Workspace's.
    pub(crate) fn remote_view(&self, cx: &App) -> TabView {
        let provider = self.provider;
        let lanes = self.conversation.lanes();
        let (models, model_now) = match self.catalog_lookup(cx) {
            Lookup::Ready(catalog) => (
                catalog
                    .models
                    .iter()
                    .map(|m| Choice {
                        id: m.id.clone(),
                        label: m.label.clone(),
                    })
                    .collect(),
                self.shown_start(cx).model,
            ),
            _ => (Vec::new(), None),
        };
        // The running step is the shown view's ledger's: Main's while Main is shown (a lane's is its own).
        let step = (self.view == View::Main)
            .then(|| {
                self.ledger
                    .as_ref()?
                    .running
                    .as_ref()
                    .map(|r| r.title.clone())
            })
            .flatten();
        TabView {
            title: String::new(),
            agent: provider.map_or_else(String::new, |p| p.info().name.to_string()),
            conversation: self
                .conversation
                .conversation()
                .unwrap_or_default()
                .to_string(),
            status: self.shown_status(),
            for_secs: 0,
            step,
            ask: open_ask_of(&self.conversation),
            settled: settled_of(&self.conversation),
            todos: todos_of(&self.conversation),
            lanes_header: (!lanes.is_empty()).then(|| crate::agent_subagents::header(lanes)),
            lanes: lanes
                .iter()
                .map(|lane| format!("{} {} — {}", lane_mark(&lane.status), lane.label, lane.task))
                .collect(),
            models,
            model_now,
            modes: provider.map_or_else(Vec::new, |p| {
                p.info()
                    .modes
                    .iter()
                    .map(|m| Choice {
                        id: m.id.into(),
                        label: m.label.into(),
                    })
                    .collect()
            }),
            mode_now: self.mode_now(cx).map(str::to_string),
        }
    }

    /// How the last turn ended: its final words, or the error it ended with.
    pub(crate) fn turn_end(&self) -> TurnEnd {
        turn_end_of(&self.conversation)
    }

    /// The phone's answer to ask `id`, only while that ask is the one waiting.
    pub(crate) fn answer_from_phone(
        &mut self,
        id: &str,
        answer: PhoneAnswer,
        cx: &mut Context<Self>,
    ) -> Result<(), &'static str> {
        if !ask_is(&self.conversation, id) {
            return Err("already answered");
        }
        self.answer(phone_answer(answer), cx)?;
        self.notice(ANSWERED_FROM_PHONE.into(), cx);
        Ok(())
    }

    /// The phone's answers to question `id`, only while it is the one waiting (as the card's Send would).
    pub(crate) fn answer_question_from_phone(
        &mut self,
        id: &str,
        answers: Vec<(Vec<String>, Option<String>)>,
        cx: &mut Context<Self>,
    ) -> Result<(), &'static str> {
        let Some(Item::Question {
            id: open,
            questions,
            ..
        }) = self
            .conversation
            .pending_ask()
            .map(|ix| &self.conversation.items()[ix])
        else {
            return Err("already answered");
        };
        if open != id {
            return Err("already answered");
        }
        let answers: Vec<QAnswer> = answers
            .into_iter()
            .map(|(labels, other)| QAnswer { labels, other })
            .collect();
        if self.conversation.questions_by_message() {
            let text = fuxx_agent::providers::answers::answer_message(questions, &answers)
                .ok_or("nothing picked")?;
            self.conversation.reply(id, Reply::Answered(answers));
            self.send_from_phone(text, cx);
        } else {
            self.write(&Action::Answer {
                id: id.to_string(),
                answers: answers.clone(),
            });
            self.conversation.reply(id, Reply::Answered(answers));
            self.after_change(true, cx);
        }
        self.notice(ANSWERED_FROM_PHONE.into(), cx);
        Ok(())
    }

    /// A message typed on the phone, as typed in the box: a waiting permission takes it as why it's denied; else it
    /// goes to the agent. The box's own attachments stay in the box, and the view you look at stays.
    pub(crate) fn send_from_phone(&mut self, text: String, cx: &mut Context<Self>) {
        if self.conversation.pending_permission().is_some() || self.waiting_plan().is_some() {
            let _ = self.answer(Answer::Denied(Some(text.trim().to_string())), cx);
            return;
        }
        if self.asking() {
            self.ask_submit(&text, cx);
            return;
        }
        let kept = std::mem::take(&mut self.attachments);
        let view = self.view.clone();
        self.send(text, cx);
        let mut attachments = kept;
        attachments.append(&mut self.attachments);
        self.attachments = attachments;
        if self.view != view {
            self.show_view(view, cx);
        }
    }

    /// The phone's `/clear` or `/compact`: the tab's own command when it offers it now; what the topic hears.
    pub(crate) fn run_from_phone(&mut self, run: PhoneRun, cx: &mut Context<Self>) -> String {
        let which = match run {
            PhoneRun::Clear => Shared::Clear,
            PhoneRun::Compact => Shared::Compact,
        };
        let offered = self.offered_now(cx).contains(&which);
        let in_classic =
            which == Shared::Compact && self.compact_now(cx) == Some(CompactStep::InClassic);
        if offered && !in_classic {
            self.run_shared(which, cx);
        }
        phone_run_line(run, offered, in_classic).into()
    }

    /// A model or mode picked on the phone, chosen as its menu would; the reply line for the phone.
    pub(crate) fn choose_from_phone(&mut self, pick: Pick, cx: &mut Context<Self>) -> String {
        let Some(provider) = self.provider else {
            return "This tab has no agent.".into();
        };
        match pick {
            Pick::Model(id) => {
                let Lookup::Ready(catalog) = self.catalog_lookup(cx) else {
                    return "The model list isn't loaded yet. Try again in a moment.".into();
                };
                let Some(model) = catalog.models.iter().find(|m| m.id == id) else {
                    return format!("This agent has no model {id}.");
                };
                let current = chip_effort(Some(&catalog), &self.shown_start(cx));
                let (label, effort) = (
                    model.label.clone(),
                    effort_on_switch(model, current.as_deref()),
                );
                self.choose(Change::Model { id, effort }, cx);
                chose_line("Model", &label, self.waiting_model().is_some())
            }
            Pick::Mode(id) => {
                let label = provider
                    .info()
                    .modes
                    .iter()
                    .find(|m| m.id == id)
                    .map_or(id.clone(), |m| m.label.into());
                self.choose(Change::Mode(id), cx);
                chose_line("Mode", &label, self.waiting_mode().is_some())
            }
        }
    }
}

/// The last turn's final words (the agent's last reply marked as ending it, since your latest message), or the error
/// it ended with (an error the turn went on past isn't how it ended), and where that is, so it is posted once.
pub(super) fn turn_end_of(c: &Conversation) -> TurnEnd {
    let from = c.latest_you().unwrap_or(0);
    let items = c.items();
    let reply = (from..items.len()).rev().find(|&i| {
        matches!(&items[i], Item::Agent { parent: None, ends_turn: true, text, .. } if !text.trim().is_empty())
    });
    let error = (from..items.len())
        .rev()
        .find(|&i| matches!(items[i], Item::Error(_)))
        .filter(|&e| reply.is_none_or(|r| e > r));
    let text = reply.and_then(|i| match &items[i] {
        Item::Agent { text, .. } => Some(text.clone()),
        _ => None,
    });
    let error_text = error.and_then(|i| match &items[i] {
        Item::Error(why) => Some(why.clone()),
        _ => None,
    });
    let place = error
        .or(reply)
        .map(|i| (c.conversation().unwrap_or_default().to_string(), i));
    TurnEnd {
        text,
        error: error_text,
        at: place,
    }
}

/// The oldest ask waiting, as the phone shows it.
pub(super) fn open_ask_of(c: &Conversation) -> Option<OpenAsk> {
    match &c.items()[c.oldest_ask()?] {
        Item::Permission {
            id,
            plan: Some(plan),
            ..
        } => Some(OpenAsk::Plan {
            id: id.clone(),
            title: plan.title.clone(),
            markdown: plan.markdown.clone(),
        }),
        Item::Permission {
            id, what, detail, ..
        } => Some(OpenAsk::Permission {
            id: id.clone(),
            what: what.clone(),
            detail: (!detail.trim().is_empty()).then(|| detail.clone()),
        }),
        Item::Question { id, questions, .. } => Some(OpenAsk::Question {
            id: id.clone(),
            parts: questions
                .iter()
                .map(|q| Part {
                    text: if q.header.trim().is_empty() {
                        q.text.clone()
                    } else {
                        format!("{}: {}", q.header, q.text)
                    },
                    options: q.options.iter().map(|o| o.label.clone()).collect(),
                    multi: q.multi,
                })
                .collect(),
        }),
        _ => None,
    }
}

/// The asks answered or ended lately, oldest first, each with how.
pub(super) fn settled_of(c: &Conversation) -> Vec<Settled> {
    let mut settled: Vec<Settled> = c
        .items()
        .iter()
        .rev()
        .filter_map(|item| {
            let (id, word) = match item {
                Item::Permission {
                    id,
                    answer: Some(answer),
                    plan,
                    ..
                } => (id, answer_word(answer, plan.is_some())),
                Item::Question {
                    id,
                    reply: Some(reply),
                    ..
                } => (id, reply_word(reply)),
                _ => return None,
            };
            Some(Settled {
                id: id.clone(),
                word: word.into(),
            })
        })
        .take(SETTLED_KEPT)
        .collect();
    settled.reverse();
    settled
}

fn answer_word(answer: &Answer, plan: bool) -> &'static str {
    match answer {
        Answer::Allowed | Answer::AlwaysAllowed if plan => "Approved",
        Answer::Allowed | Answer::AlwaysAllowed => "Allowed",
        Answer::ApprovedInto { .. } => "Approved",
        Answer::Denied(_) if plan => "Kept planning",
        Answer::Denied(_) => "Denied",
        Answer::Expired => "Expired",
        Answer::Withdrawn => "Withdrawn",
    }
}

fn reply_word(reply: &Reply) -> &'static str {
    match reply {
        Reply::Answered(_) => "Answered",
        Reply::Skipped => "Skipped",
        Reply::Expired => "Expired",
    }
}

/// The agent's own task list.
pub(super) fn todos_of(c: &Conversation) -> Vec<(String, Tick)> {
    c.todos()
        .unwrap_or_default()
        .iter()
        .map(|t| {
            let tick = match t.state {
                TodoState::Done => Tick::Done,
                TodoState::Active => Tick::Active,
                TodoState::Pending => Tick::Pending,
            };
            (t.text.clone(), tick)
        })
        .collect()
}

/// Whether `id` is the ask waiting now (the one the phone may answer).
pub(super) fn ask_is(c: &Conversation, id: &str) -> bool {
    match c.oldest_ask().map(|ix| &c.items()[ix]) {
        Some(
            Item::Permission {
                id: open,
                answer: None,
                ..
            }
            | Item::Question {
                id: open,
                reply: None,
                ..
            },
        ) => open == id,
        _ => false,
    }
}

/// A phone answer as the box's: Approve is the plain Approve, Keep planning is a denial with your note.
pub(super) fn phone_answer(answer: PhoneAnswer) -> Answer {
    match answer {
        PhoneAnswer::Allow | PhoneAnswer::Approve => Answer::Allowed,
        PhoneAnswer::Deny => Answer::Denied(None),
        PhoneAnswer::KeepPlanning(note) => Answer::Denied(Some(note)),
    }
}

/// "Model: Opus", and when it waits for your next message (or the turn's end), saying so.
pub(super) fn chose_line(what: &str, label: &str, held: bool) -> String {
    if held {
        format!("{what}: {label} — from your next message")
    } else {
        format!("{what}: {label}")
    }
}

fn lane_mark(status: &LaneStatus) -> &'static str {
    match status {
        LaneStatus::Working => "●",
        LaneStatus::Waiting => "◐",
        LaneStatus::Done | LaneStatus::Ended => "✓",
        LaneStatus::Failed(_) => "✕",
        LaneStatus::Stopped => "■",
    }
}

/// What the topic hears after the phone's `/clear` or `/compact`; `in_classic`: the classic view has the conversation,
/// so nothing compacts.
pub(crate) fn phone_run_line(run: PhoneRun, offered: bool, in_classic: bool) -> &'static str {
    if offered && in_classic {
        return COMPACT_IN_CLASSIC;
    }
    match (run, offered) {
        (PhoneRun::Clear, true) => "Starting a fresh conversation.",
        (PhoneRun::Compact, true) => "Compacting the conversation.",
        (PhoneRun::Clear, false) => "/clear isn't available in this tab right now.",
        (PhoneRun::Compact, false) => "/compact isn't available in this tab right now.",
    }
}

#[cfg(test)]
#[path = "remote_tests.rs"]
mod tests;
