//! What a page asks (`alert`, `confirm`, `prompt`) while it stands still for the answer, and when it asks too often.
//! Must not: answer by itself, or know who shows the question.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use fuxx_base::text::{cut, one_line};

use crate::drive::PAGES_WORDS;
use crate::scripts::quoted;

/// A question longer than this is cut.
const MAX_WORDS: usize = 2000;
/// A page that asks again so soon after an answer, so many times over, can be told to stop.
const AGAIN: Duration = Duration::from_secs(1);
const TIMES: u32 = 3;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", tag = "kind")]
pub enum Asks {
    /// Only OK.
    Alert,
    Confirm,
    /// A line of text, `text` to begin with.
    Prompt {
        text: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dialog {
    /// Who asks (`localhost:3000`): a frame of another site speaks for itself.
    pub host: String,
    pub words: String,
    #[serde(flatten)]
    pub asks: Asks,
    /// It has been asking again and again: it can be told to stop.
    #[serde(default)]
    pub insists: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reply {
    /// OK, with what was typed (none: what a prompt began with).
    Accept(Option<String>),
    Dismiss,
    /// No, to this and to all the page asks until it loads again.
    Stop,
}

impl Dialog {
    pub fn new(host: &str, words: &str, asks: Asks, insists: bool) -> Self {
        let host = one_line(host);
        Self {
            host: if host.is_empty() {
                "This page".into()
            } else {
                host
            },
            words: cut(words.trim(), MAX_WORDS),
            asks,
            insists,
        }
    }

    /// `localhost:3000 asks:`
    pub fn title(&self) -> String {
        let verb = match self.asks {
            Asks::Alert => "says",
            Asks::Confirm | Asks::Prompt { .. } => "asks",
        };
        format!("{} {verb}:", self.host)
    }

    /// As an agent reads it, on one line.
    pub fn text(&self) -> String {
        let words = quoted(&one_line(&self.words));
        let asks = match &self.asks {
            Asks::Alert => format!("alert {words}"),
            Asks::Confirm => format!("confirm {words}"),
            Asks::Prompt { text } if text.is_empty() => format!("prompt {words}"),
            Asks::Prompt { text } => format!("prompt {words}, now {}", quoted(&one_line(text))),
        };
        format!("the page asks: {asks} (answer it with dialog)")
    }

    /// Why nothing else is done meanwhile: the same, said to be the page's.
    pub fn refusal(&self) -> String {
        format!("{PAGES_WORDS}\n{}", self.text())
    }
}

/// The question each agent was told of last: it answers that one, and no other that came in its place.
#[derive(Debug, Default)]
pub struct Told(HashMap<u64, Dialog>);

impl Told {
    /// Agent `who` gets `answer` (a result, or an error's words) while the page asks `asked`.
    pub fn hears(&mut self, who: u64, asked: &Dialog, answer: Result<&Value, &str>) {
        let says = match answer {
            Ok(result) => result.get("asks") == Some(&json!(asked)),
            Err(why) => why == asked.refusal(),
        };
        if says {
            self.0.insert(who, asked.clone());
        }
    }

    pub fn knows(&self, who: u64, asked: &Dialog) -> bool {
        self.0.get(&who) == Some(asked)
    }
}

/// How a page has been asking since it loaded.
#[derive(Debug, Default)]
pub struct Insistence {
    answered: Option<Instant>,
    again: u32,
    stopped: bool,
}

impl Insistence {
    /// The page asks something `now`: whether it insists; none when it was told to stop.
    pub fn asks(&mut self, now: Instant) -> Option<bool> {
        if self.stopped {
            return None;
        }
        let soon = self
            .answered
            .is_some_and(|at| now.duration_since(at) < AGAIN);
        self.again = if soon { self.again + 1 } else { 0 };
        Some(self.again >= TIMES)
    }

    pub fn answered(&mut self, reply: &Reply, now: Instant) {
        self.answered = Some(now);
        self.stopped |= *reply == Reply::Stop;
    }
}

#[cfg(test)]
#[path = "dialog_tests.rs"]
mod tests;
