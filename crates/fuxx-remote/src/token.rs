//! A Telegram bot token (`123456:ABC…`, from @BotFather): trimmed and checked when pasted, never shown. Its
//! `Debug` prints `Token(…)`; only the curl config and the Keychain script read the secret.

use crate::RemoteError;

/// A checked bot token.
#[derive(Clone, PartialEq, Eq)]
pub struct Token(String);

impl Token {
    /// A pasted token: surrounding whitespace dropped; at least 5 digits, a colon, then at least 30 of
    /// letters, digits, `_` and `-`.
    pub fn parse(raw: &str) -> Result<Token, RemoteError> {
        let raw = raw.trim();
        let (id, secret) = raw.split_once(':').ok_or(RemoteError::BadToken)?;
        let id_ok = id.len() >= 5 && id.bytes().all(|b| b.is_ascii_digit());
        let secret_ok = secret.len() >= 30
            && secret
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
        if id_ok && secret_ok {
            Ok(Token(raw.to_string()))
        } else {
            Err(RemoteError::BadToken)
        }
    }

    /// The bot's own user id (the digits before the colon).
    pub fn bot_id(&self) -> u64 {
        self.0
            .split_once(':')
            .and_then(|(id, _)| id.parse().ok())
            .unwrap_or(0)
    }

    pub(crate) fn secret(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Token(…)")
    }
}

#[cfg(test)]
#[path = "token_tests.rs"]
mod tests;
