//! The chat's own numbers, each its own type so one can't be passed where another is meant: the group, a person, a
//! topic, a posted message, and a card (fuxx's own count of what it asked, per run). Tabs are `fuxx_base::ids::TabId`.

use serde::{Deserialize, Serialize};

/// The paired group (Telegram's chat id; a supergroup's starts with -100).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ChatId(pub i64);

/// A person in the chat app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct UserId(pub u64);

/// A topic in the group (Telegram's `message_thread_id`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ThreadId(pub i64);

/// A message the bot posted, so it can be edited later.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MessageId(pub i64);

/// A card with buttons (a permission, a question part, a plan, a list of choices), counted per run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CardId(pub u32);
