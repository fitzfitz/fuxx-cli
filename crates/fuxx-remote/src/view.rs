//! What a tab shows, as the app reads it for the phone: its state, the ask waiting on you, the asks just settled,
//! its task list and subagents, and the models and modes it offers. Plain data; the app fills it from the tab, the
//! core turns it into posts and replies. Also a turn's end (its final words, or the error it ended with).

use fuxx_wire::status::Status;

/// One agent tab, now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabView {
    pub title: String,
    pub agent: String,
    /// The conversation's id; a new one after `/clear` or `/new`.
    pub conversation: String,
    pub status: Status,
    /// How long it has been in `status`, in seconds.
    pub for_secs: u64,
    /// What it is doing right now ("Running cargo test").
    pub step: Option<String>,
    /// The oldest ask waiting on you.
    pub ask: Option<OpenAsk>,
    /// Asks answered or ended lately, newest last.
    pub settled: Vec<Settled>,
    pub todos: Vec<(String, Tick)>,
    /// The subagents' one-line summary ("2 of 6 done · 3 running").
    pub lanes_header: Option<String>,
    pub lanes: Vec<String>,
    pub models: Vec<Choice>,
    pub model_now: Option<String>,
    pub modes: Vec<Choice>,
    pub mode_now: Option<String>,
}

/// A task's state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    Done,
    Active,
    Pending,
}

/// A model or mode the tab offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub id: String,
    pub label: String,
}

/// An ask that was answered or ended, and how: "Allowed", "Denied", "Approved", "Answered", "Expired", "Withdrawn".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settled {
    pub id: String,
    pub word: String,
}

/// An ask waiting on you.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpenAsk {
    Permission {
        id: String,
        what: String,
        detail: Option<String>,
    },
    Question {
        id: String,
        parts: Vec<Part>,
    },
    Plan {
        id: String,
        title: String,
        markdown: String,
    },
}

impl OpenAsk {
    /// The agent's id for it.
    pub fn id(&self) -> &str {
        match self {
            OpenAsk::Permission { id, .. }
            | OpenAsk::Question { id, .. }
            | OpenAsk::Plan { id, .. } => id,
        }
    }
}

/// One part of an agent's question.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub text: String,
    pub options: Vec<String>,
    pub multi: bool,
}

/// How a turn ended: its final words (none when it had none of its own), and the error it ended with, if any.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TurnEnd {
    pub text: Option<String>,
    pub error: Option<String>,
    /// Which item it is (the conversation and the item's place in it), so the same end is never posted twice.
    pub at: Option<(String, usize)>,
}
