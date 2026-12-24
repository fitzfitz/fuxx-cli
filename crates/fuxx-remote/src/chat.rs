//! The chat apps Flying fuxx speaks to (Telegram since M11bh, Discord since M11bi) and what each allows: how long a
//! post may be before it goes as a file, how often a typing sign is needed, how long a thread's name may be.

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

#[cfg(test)]
#[path = "chat_tests.rs"]
mod tests;
