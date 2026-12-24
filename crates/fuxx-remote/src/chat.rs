//! The chat apps Flying fuxx speaks to (Telegram since M11bh, Discord since M11bi): what each allows (how long a
//! post may be before it goes as a file, how often a typing sign is needed, how long a thread's name may be), and
//! `ChatApp`, the one shape both adapters have for the app's host.

use crate::{CardId, ChatId, Incoming, MessageId, Out, Pairing, Place, RemoteError, ThreadId};
use serde::{Deserialize, Serialize};

/// A chat app. One is paired at a time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChatKind {
    #[default]
    Telegram,
    Discord,
}

impl ChatKind {
    /// Its name, as Settings shows it.
    pub fn label(self) -> &'static str {
        match self {
            ChatKind::Telegram => "Telegram",
            ChatKind::Discord => "Discord",
        }
    }
}

/// What a chat app allows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// A final output longer than this (characters) goes as a file.
    pub long_output: usize,
    /// How often a working tab's thread gets a typing sign (the app shows one for a little longer).
    pub typing_every_ms: u64,
    /// A thread's longest name (characters).
    pub name_max: usize,
}

impl Limits {
    /// Telegram: 4096-character messages, a 5 s typing sign, 128-character topic names. Discord: 2000-character
    /// messages, a 10 s typing sign, 100-character thread names.
    pub fn of(kind: ChatKind) -> Limits {
        match kind {
            ChatKind::Telegram => Limits {
                long_output: 3500,
                typing_every_ms: 4_000,
                name_max: 128,
            },
            ChatKind::Discord => Limits {
                long_output: 1900,
                typing_every_ms: 8_000,
                name_max: 100,
            },
        }
    }
}

/// One chat app's bot, as the app's host drives it (from its receive and send threads).
pub trait ChatApp: Send + Sync {
    fn kind(&self) -> ChatKind;
    /// The bot's id and name.
    fn me(&self) -> Result<(u64, String), RemoteError>;
    /// Who is paired, for an adapter that checks it itself (Discord's Gateway); Telegram's needs nothing.
    fn set_pairing(&self, pairing: Option<Pairing>) -> Result<(), RemoteError>;
    /// The place is fit to pair: the bot can do what it needs, and nobody else is there.
    fn check_place(&self, chat: ChatId) -> Result<(), RemoteError>;
    /// The place's name, for Settings.
    fn place_name(&self, chat: ChatId) -> Result<String, RemoteError>;
    fn leave(&self, chat: ChatId) -> Result<(), RemoteError>;
    /// The phone commands as the app's `/` menu, in `chat` only.
    fn set_commands(&self, chat: ChatId) -> Result<(), RemoteError>;
    fn clear_commands(&self, chat: ChatId) -> Result<(), RemoteError>;
    /// Drops what waited while fuxx wasn't running.
    fn drop_waiting(&self) -> Result<(), RemoteError>;
    /// Waits a while for what came in after `cursor`.
    fn poll(&self, cursor: i64, paired: Option<ChatId>) -> Result<Polled, RemoteError>;
    /// What a poll read for a link that was replaced before it heard it: given back, to come with the next poll.
    /// (Telegram needs nothing: what isn't confirmed comes again.)
    fn unread(&self, _incoming: Vec<Incoming>) {}
    /// Runs one `Out` in `chat`; `sent_of` finds a card's message (for edits).
    fn run(
        &self,
        chat: ChatId,
        out: &Out,
        sent_of: &dyn Fn(CardId) -> Option<Sent>,
    ) -> Result<Done, RemoteError>;
}

/// A post as sent: its message, and whether it was a file (edited through its caption).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sent {
    pub message: MessageId,
    pub file: bool,
    /// Where it went (Discord edits a message by its channel).
    pub to: Place,
}

/// What running an `Out` gave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Done {
    ThreadMade(ThreadId),
    Posted(Option<CardId>, Sent),
    Nothing,
}

/// A poll's updates, the cursor for the next poll, and how far the server's clock is ahead of the Mac's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Polled {
    pub incoming: Vec<Incoming>,
    pub next: i64,
    pub clock_offset: Option<i64>,
}

#[cfg(test)]
#[path = "chat_tests.rs"]
mod tests;
