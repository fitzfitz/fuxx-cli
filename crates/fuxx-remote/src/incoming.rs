//! What arrives from the chat app, already read by its adapter: who, where, when (the app's own clock), and what —
//! words, a tap on a card's button, or something fuxx doesn't take. Also the tap's data, which the adapter puts on
//! each button (chat apps cap it, so it is just the card and the choice).

use crate::{CardId, ChatId, TopicId, UserId};

/// One update.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Incoming {
    pub chat: ChatId,
    pub user: UserId,
    /// The topic it was sent in; `None` is the group's General topic.
    pub topic: Option<TopicId>,
    /// When it was sent, by the chat app's clock (Unix seconds).
    pub date: u64,
    pub chat_is_forum: bool,
    pub kind: Kind,
}

/// What an update is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Text(String),
    /// A button tapped: the chat app's id for the tap (to answer it) and what the button carried.
    Tap {
        tap: String,
        card: CardId,
        choice: u8,
    },
    /// A photo, file, voice note, sticker…
    NotText,
    /// A message edited after it was sent.
    Edited,
    /// Someone joined the group (`user` is who added them).
    Joined,
    /// The bot was added to a chat (any chat; only another one matters).
    AddedElsewhere,
}

/// A button's data: `"{card}:{choice}"`.
pub fn tap_data(card: CardId, choice: u8) -> String {
    format!("{}:{choice}", card.0)
}

/// The card and choice back from a button's data; `None` when it isn't fuxx's.
pub fn read_tap_data(data: &str) -> Option<(CardId, u8)> {
    let (card, choice) = data.split_once(':')?;
    Some((CardId(card.parse().ok()?), choice.parse().ok()?))
}

#[cfg(test)]
#[path = "incoming_tests.rs"]
mod tests;
