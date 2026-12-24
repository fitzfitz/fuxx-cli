//! A bot token, per app: Telegram's (`123456:ABC…`, from @BotFather) or Discord's (three `.`-separated parts, from
//! the Developer Portal). Trimmed and checked when pasted, never shown: its `Debug` prints `Token(…)`; only the curl
//! config, the Gateway's identify message and the Keychain script read the secret.

use crate::{ChatKind, RemoteError};

/// A checked bot token, and the app it is for.
#[derive(Clone, PartialEq, Eq)]
pub struct Token {
    kind: ChatKind,
    raw: String,
}

impl Token {
    /// A pasted token for `kind`: surrounding whitespace dropped. Telegram: at least 5 digits, a colon, then at least
    /// 30 of letters, digits, `_` and `-`. Discord: three non-empty parts of letters, digits, `_` and `-` joined by
    /// `.`, 50 characters or more in all.
    pub fn parse(kind: ChatKind, raw: &str) -> Result<Token, RemoteError> {
        let raw = raw.trim();
        let ok = match kind {
            ChatKind::Telegram => telegram_ok(raw),
            ChatKind::Discord => discord_ok(raw),
        };
        ok.then(|| Token {
            kind,
            raw: raw.to_string(),
        })
        .ok_or(RemoteError::BadToken)
    }

    pub fn kind(&self) -> ChatKind {
        self.kind
    }

    /// The bot's own user id: Telegram's digits before the colon; Discord's first part (its id in base64url).
    pub fn bot_id(&self) -> u64 {
        let id = match self.kind {
            ChatKind::Telegram => self.raw.split_once(':').map(|(id, _)| id.to_string()),
            ChatKind::Discord => self.raw.split('.').next().and_then(base64url),
        };
        id.and_then(|id| id.parse().ok()).unwrap_or(0)
    }

    pub(crate) fn secret(&self) -> &str {
        &self.raw
    }
}

impl std::fmt::Debug for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Token(…)")
    }
}

fn word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

fn telegram_ok(raw: &str) -> bool {
    let Some((id, secret)) = raw.split_once(':') else {
        return false;
    };
    id.len() >= 5
        && id.bytes().all(|b| b.is_ascii_digit())
        && secret.len() >= 30
        && secret.bytes().all(word_byte)
}

fn discord_ok(raw: &str) -> bool {
    let parts: Vec<&str> = raw.split('.').collect();
    raw.len() >= 50
        && parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(word_byte))
}

/// Unpadded base64url as text (Discord's first token part is the bot's id written in it).
fn base64url(s: &str) -> Option<String> {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let (mut bits, mut held, mut out) = (0_u32, 0, Vec::new());
    for c in s.bytes() {
        let value = ALPHABET.iter().position(|a| *a == c)?;
        bits = (bits << 6) | u32::try_from(value).ok()?;
        held += 6;
        if held >= 8 {
            held -= 8;
            out.push(u8::try_from((bits >> held) & 0xff).ok()?);
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
#[path = "token_tests.rs"]
mod tests;
