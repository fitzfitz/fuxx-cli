//! What was done in a comment's card (`card.js`), read. Must not: hold what a card was opened on; the tab does.

use serde::Deserialize;
use serde_json::Value;

use crate::comments::Intent;
use fuxx_base::text::cut;

/// Your words are cut to this many characters.
const MAX_WORDS: usize = 10_000;

/// The card as it was when something was done in it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Card {
    /// Which card: each opened one has its own number, and its answer names it.
    #[serde(rename = "card")]
    pub id: u64,
    /// The page it is on.
    pub url: String,
    pub does: Does,
    /// The kept comment it is of; none: a new one, on what is picked.
    pub number: Option<u32>,
    pub intent: Intent,
    pub words: String,
    /// The agent tab it goes to (`Look::agents`); none: a new one.
    pub to: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Does {
    /// Keep it on the page.
    Add,
    /// Send it now.
    Send,
    /// Send every kept one, and this.
    SendAll,
    /// A kept one's words or intent changed.
    Edit,
    Delete,
    /// Nothing: a new one was let go of.
    Closed,
}

pub(super) fn parse(said: &Value) -> Option<Card> {
    let mut card = Card::deserialize(said).ok()?;
    card.url = cut(&card.url, super::MAX_URL);
    card.words = cut(&card.words, MAX_WORDS);
    Some(card)
}
