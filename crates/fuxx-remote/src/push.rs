//! What is sent by itself: a turn's final words (long ones as a file), a turn that ended in an error, a line when
//! the conversation starts over; plus the app's own replies (`told`) and what to do when a post can't go because
//! you closed or deleted the topic in the chat app (reopen it, or make a new one, and send it again — once).

use crate::cards::AskCards;
use crate::remote::Draft;
use crate::{CardId, Out, Place, Remote, TabView, TurnEnd};
use fuxx_base::ids::TabId;
use std::collections::BTreeMap;

/// How much of a long output shows as the file's caption.
pub(crate) const CAPTION: usize = 300;
const NEW_CONVERSATION: &str = "— new conversation —";
/// How many retried posts are remembered (so each is retried once).
const RETRIED_KEPT: usize = 32;

/// Why a post to a topic failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThreadState {
    /// Closed in the chat app.
    Closed,
    /// Deleted in the chat app.
    Gone,
}

/// The push side's memory.
#[derive(Debug, Default)]
pub(crate) struct PushState {
    pub(crate) cards: BTreeMap<CardId, crate::cards::Card>,
    pub(crate) next_card: u32,
    pub(crate) seen: BTreeMap<TabId, Seen>,
    /// Each tab's last turn end posted.
    last_end: BTreeMap<TabId, (String, usize)>,
    /// Posts sent again once already, by text and card.
    retried: Vec<(String, Option<CardId>)>,
    /// When each tab's last typing sign went (`typing`'s clock, ms).
    pub(crate) typed: BTreeMap<TabId, u64>,
}

/// What a tab showed last time it was observed.
#[derive(Debug, Default)]
pub(crate) struct Seen {
    pub(crate) conversation: Option<String>,
    /// The ask carded on the phone, until the tab shows it gone.
    pub(crate) ask: Option<AskCards>,
    /// Working, with nothing waiting on you (its topic shows "typing…").
    pub(crate) working: bool,
}

impl Remote {
    /// A turn ended in `tab`: its final words, or the error it ended with.
    pub fn turn_ended(&mut self, tab: TabId, end: TurnEnd) -> Vec<Out> {
        if let Some(at) = end.at.clone() {
            if self.push.last_end.get(&tab) == Some(&at) {
                return Vec::new();
            }
            self.push.last_end.insert(tab, at);
        }
        let mut drafts = Vec::new();
        if let Some(error) = end.error {
            drafts.push(Draft::text(format!(
                "⚠ The turn ended with an error: {error}"
            )));
        }
        if let Some(text) = end.text.filter(|t| !t.trim().is_empty()) {
            drafts.push(output(text, self.limits().long_output));
        }
        drafts
            .into_iter()
            .flat_map(|d| self.push_to(tab, d))
            .collect()
    }

    /// What `tab` shows now: a new conversation, a new ask (cards), an ask settled at the Mac (its cards edited).
    pub fn observe(&mut self, tab: TabId, view: &TabView) -> Vec<Out> {
        if !self.is_on(tab) {
            return Vec::new();
        }
        let seen = self.push.seen.entry(tab).or_default();
        let new = seen
            .conversation
            .as_ref()
            .is_some_and(|c| *c != view.conversation);
        seen.conversation = Some(view.conversation.clone());
        seen.working = view.status == fuxx_wire::status::Status::Working && view.ask.is_none();
        let mut out = Vec::new();
        if new {
            out.extend(self.push_to(tab, Draft::text(NEW_CONVERSATION)));
        }
        out.extend(self.asks_changed(tab, view));
        out
    }

    /// A plain reply in `tab`'s topic (the app's own answers, such as a model switch).
    pub fn told(&mut self, tab: TabId, text: String) -> Vec<Out> {
        self.push_to(tab, Draft::text(text))
    }

    /// A post failed because its topic was closed or deleted in the chat app: reopen it or make a new one, and send
    /// it again; a post that fails a second time is dropped.
    pub fn post_failed(&mut self, out: Out, why: ThreadState) -> Vec<Out> {
        let Out::Post {
            to: Place::Thread(thread),
            text,
            file,
            buttons,
            card,
        } = out
        else {
            return Vec::new();
        };
        let key = (text.clone(), card);
        if let Some(i) = self.push.retried.iter().position(|k| *k == key) {
            self.push.retried.remove(i);
            return Vec::new();
        }
        self.push.retried.push(key);
        if self.push.retried.len() > RETRIED_KEPT {
            self.push.retried.remove(0);
        }
        let draft = Draft {
            text,
            file,
            buttons,
            card,
        };
        let Some(tab) = self.tab_of(thread) else {
            return Vec::new();
        };
        match why {
            ThreadState::Closed => vec![
                Out::ReopenThread { thread },
                draft.to(Place::Thread(thread)),
            ],
            ThreadState::Gone => {
                let Some(t) = self.tabs.get_mut(&tab).filter(|t| t.on) else {
                    return Vec::new();
                };
                t.thread = None;
                t.named = t.name.clone();
                t.queued.push(draft);
                vec![Out::MakeThread {
                    tab,
                    name: t.name.clone(),
                }]
            }
        }
    }

    pub(crate) fn is_on(&self, tab: TabId) -> bool {
        self.tabs.get(&tab).is_some_and(|t| t.on)
    }

    /// Posts `draft` in `tab`'s topic, or keeps it until the topic exists; nothing for a tab that isn't remote.
    pub(crate) fn push_to(&mut self, tab: TabId, draft: Draft) -> Vec<Out> {
        let Some(t) = self.tabs.get_mut(&tab).filter(|t| t.on) else {
            return Vec::new();
        };
        match t.thread {
            Some(thread) => vec![draft.to(Place::Thread(thread))],
            None => {
                t.queued.push(draft);
                Vec::new()
            }
        }
    }
}

/// A final output: as it is, or (over `long` characters) as `output.md` with its start as the caption.
fn output(text: String, long: usize) -> Draft {
    if text.chars().count() <= long {
        return Draft::markdown(text);
    }
    let mut caption: String = text.chars().take(CAPTION).collect();
    caption.push('…');
    Draft {
        text: caption,
        file: Some(("output.md".into(), text)),
        buttons: Vec::new(),
        card: None,
    }
}

#[cfg(test)]
#[path = "push_tests.rs"]
mod tests;
