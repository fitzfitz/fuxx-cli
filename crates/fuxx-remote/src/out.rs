//! What the core asks for: `Out` for the chat app (the adapter runs it), `ToTab` for an agent tab (the app runs
//! it), and `Look`, how the core reads a tab when a command needs it. Plain descriptions; nothing here does I/O.

use crate::{CardId, ChatId, TabView, ThreadId};
use fuxx_base::ids::TabId;

/// Where a post goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The chat's main place: Telegram's General topic, Discord's channel.
    Main,
    Thread(ThreadId),
}

/// A button under a post.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Button {
    /// Comes back as a `Kind::Tap` with this card and choice.
    Tap {
        label: String,
        card: CardId,
        choice: u8,
    },
    /// A link that opens a tab's thread (each app builds its own link).
    Thread { label: String, thread: ThreadId },
}

/// One thing to do in the chat app, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Out {
    MakeThread {
        tab: TabId,
        name: String,
    },
    RenameThread {
        thread: ThreadId,
        name: String,
    },
    CloseThread {
        thread: ThreadId,
    },
    ReopenThread {
        thread: ThreadId,
    },
    /// A post; `file` is `(name, text)` sent as an attachment with `text` as its caption; `card` when it has buttons
    /// that may be edited later.
    Post {
        to: Place,
        text: String,
        file: Option<(String, String)>,
        buttons: Vec<Vec<Button>>,
        card: Option<CardId>,
    },
    EditCard {
        card: CardId,
        text: String,
        buttons: Vec<Vec<Button>>,
    },
    /// Answer a tap (the chat app waits for it); `text` shows briefly on the phone.
    Ack {
        tap: String,
        text: Option<String>,
    },
    /// Leave a chat fuxx was added to that isn't the paired one.
    Leave {
        chat: ChatId,
    },
    /// "typing…" in a topic for a few seconds (its tab is working). Best effort: never retried.
    Typing {
        thread: ThreadId,
    },
}

/// An answer to an ask, from the phone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PhoneAnswer {
    Allow,
    Deny,
    Approve,
    KeepPlanning(String),
}

/// A model or mode picked on the phone (its id).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pick {
    Model(String),
    Mode(String),
}

/// One thing to do in an agent tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToTab {
    /// As if typed in its agent box.
    Send {
        tab: TabId,
        text: String,
    },
    Answer {
        tab: TabId,
        id: String,
        answer: PhoneAnswer,
    },
    /// Each part's picked labels and typed answer.
    AnswerQuestion {
        tab: TabId,
        id: String,
        answers: Vec<(Vec<String>, Option<String>)>,
    },
    Choose {
        tab: TabId,
        pick: Pick,
    },
    /// Remote went off for it (`/land`, someone joined): clear its mark.
    Land {
        tab: TabId,
    },
    /// The tab's own `/clear` or `/compact`, as if typed at the Mac.
    Run {
        tab: TabId,
        run: PhoneRun,
    },
}

/// A tab command the phone may run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhoneRun {
    Clear,
    Compact,
}

/// What an incoming update comes to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Step {
    pub out: Vec<Out>,
    pub to_tab: Vec<ToTab>,
}

/// How the core reads a tab: the app answers with what the tab shows now, or `None` when it is gone.
pub trait Look {
    fn view(&self, tab: TabId) -> Option<TabView>;
}
