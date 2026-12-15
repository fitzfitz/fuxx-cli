//! The Telegram adapter: the core's `Out` as Bot API calls and Telegram's updates as `Incoming` (`frankenstein`'s
//! types and its blocking `TelegramApi` trait), run on the system's curl with the token kept off every command line
//! (`CurlApi`). Discord (M11bi) is a second adapter beside this one.

mod bot;
mod curl;
pub(crate) mod html;
mod wire;

pub use bot::{Bot, Clocked, Done, Polled, Sent};
pub use curl::CurlApi;
