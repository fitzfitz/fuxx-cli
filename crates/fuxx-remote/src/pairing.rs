//! Pairing: Settings shows a one-time code (`FLY-` and four digits, live ten minutes); the first message in a
//! group that is exactly that code binds fuxx to whoever sent it, in that group. The group must have Topics on. The
//! app checks the rest (the bot is an admin there, no one else is in it) through the adapter.

use crate::{ChatId, ChatKind, Incoming, Kind, RemoteError, UserId};
use serde::{Deserialize, Serialize};

/// How long a code works, in seconds.
pub const CODE_LIFETIME: u64 = 600;

/// The one-time code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PairCode {
    digits: u16,
    made: u64,
}

impl PairCode {
    /// A code from two random bytes, made at `now` (Unix seconds).
    pub fn new(random: [u8; 2], now: u64) -> PairCode {
        PairCode {
            digits: u16::from_be_bytes(random) % 10_000,
            made: now,
        }
    }

    /// `FLY-0421`.
    pub fn text(&self) -> String {
        format!("FLY-{:04}", self.digits)
    }

    /// Whether it still works at `now`.
    pub fn live(&self, now: u64) -> bool {
        now.saturating_sub(self.made) < CODE_LIFETIME
    }
}

/// Who and where fuxx obeys.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pairing {
    pub chat: ChatId,
    pub user: UserId,
    /// The chat app (a pairing saved before M11bi is Telegram's).
    #[serde(default)]
    pub app: ChatKind,
}

/// What a message means while pairing: `None` when it isn't the live code; the code in a group without Topics is
/// refused with why.
pub fn try_pair(code: &PairCode, msg: &Incoming, now: u64) -> Option<Result<Pairing, RemoteError>> {
    let Kind::Text(text) = &msg.kind else {
        return None;
    };
    if !code.live(now) || !text.trim().eq_ignore_ascii_case(&code.text()) {
        return None;
    }
    if !msg.threads_on {
        return Some(Err(RemoteError::ThreadsOff));
    }
    Some(Ok(Pairing {
        chat: msg.chat,
        user: msg.user,
        app: ChatKind::Telegram,
    }))
}

#[cfg(test)]
#[path = "pairing_tests.rs"]
mod tests;
