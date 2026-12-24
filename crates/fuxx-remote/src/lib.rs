//! Flying fuxx (M11bh, design 2026-12-10): agent tabs reached from a chat app. This crate decides; it does no I/O
//! but the adapter's own (`telegram`, from Task 3). The core (`Remote`) knows the paired chat and person, which tab
//! has which topic, what to post when a tab turns remote, lands, closes or finishes a turn, and what an incoming
//! message or tap means (a message for a tab, an answer, a command, or something to drop). The app feeds it what its
//! tabs show (`TabView`) and runs what it returns (`Out` to the chat, `ToTab` to a tab). Must not: depend on GPUI or
//! the app; reach a tab that isn't remote; obey anyone but the paired person in the paired chat.

mod cards;
mod chat;
mod commands;
mod curl;
mod discord;
mod error;
mod error_words;
mod ids;
mod incoming;
pub mod keychain;
mod md;
mod out;
mod outgoing;
mod pairing;
mod push;
mod questions;
mod remote;
mod replies;
mod telegram;
mod token;
mod typing;
mod view;

pub use chat::{ChatApp, ChatKind, Done, Limits, Polled, Sent};
pub use commands::{MENU, Phone, parse};
pub use discord::{CurlRest, DiscordBot, Rest};
pub use error::RemoteError;
pub use ids::{CardId, ChatId, MessageId, ThreadId, UserId};
pub use incoming::{Incoming, Kind, read_tap_data, tap_data};
pub use md::plain;
pub use out::{Button, Look, Out, PhoneAnswer, PhoneRun, Pick, Place, Step, ToTab};
pub use pairing::{CODE_LIFETIME, PairCode, Pairing, try_pair};
pub use push::ThreadState;
pub use remote::{LATE_AFTER, Remote, thread_name};
pub use telegram::{Bot, Clocked, CurlApi};
pub use token::Token;
pub use view::{Choice, OpenAsk, Part, Settled, TabView, Tick, TurnEnd};

#[cfg(test)]
#[path = "fixture_tests.rs"]
mod fixture;
