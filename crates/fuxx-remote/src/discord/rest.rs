//! Discord's REST API on the system's curl (`crate::curl`): the method, URL, headers and body go in curl's config on
//! its stdin, so the token (in the `Authorization` header) never reaches a command line. A file goes as multipart
//! (`payload_json` and `files[0]`). Failures are sorted into `RemoteError`s, naming the permission a refused call
//! needed.

use crate::curl::{self, escape};
use crate::{RemoteError, Token};
use serde_json::Value;
use std::path::Path;
use std::sync::Mutex;

pub(crate) const API: &str = "https://discord.com/api/v10";
/// Discord's error code for a post into an archived thread.
pub(crate) const ARCHIVED: u64 = 50_083;
const UNKNOWN_CHANNEL: u64 = 10_003;
const UNKNOWN_GUILD: u64 = 10_004;
const MISSING_ACCESS: u64 = 50_001;
const MISSING_PERMISSIONS: u64 = 50_013;

/// One REST call: the HTTP status and body (any status), or `Offline` when there was no answer.
pub trait Rest: Send + Sync {
    fn call(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
        file: Option<(&str, &Path)>,
    ) -> Result<(u16, String), RemoteError>;
    /// How far Discord's clock is ahead of the Mac's (seconds), as of the last answer.
    fn clock_offset(&self) -> Option<i64>;
}

/// The REST API through curl.
pub struct CurlRest {
    base: String,
    token: Token,
    offset: Mutex<Option<i64>>,
}

impl CurlRest {
    pub fn new(token: Token) -> CurlRest {
        CurlRest {
            base: API.into(),
            token,
            offset: Mutex::new(None),
        }
    }

    /// An answer dated `date` (Discord's clock) arrived at `local` (the Mac's).
    pub(crate) fn record(&self, date: u64, local: u64) {
        let offset =
            i64::try_from(date).unwrap_or(i64::MAX) - i64::try_from(local).unwrap_or(i64::MAX);
        if let Ok(mut kept) = self.offset.lock() {
            *kept = Some(offset);
        }
    }
}

impl Rest for CurlRest {
    fn call(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
        file: Option<(&str, &Path)>,
    ) -> Result<(u16, String), RemoteError> {
        let curled = curl::run(&config(&self.base, &self.token, method, path, body, file))?;
        if let Some(date) = curled.date {
            self.record(date, fuxx_base::clock::now_unix());
        }
        Ok((curled.status, curled.body))
    }

    fn clock_offset(&self) -> Option<i64> {
        self.offset.lock().ok().and_then(|o| *o)
    }
}

/// curl's config for one call.
pub(crate) fn config(
    base: &str,
    token: &Token,
    method: &str,
    path: &str,
    body: Option<&Value>,
    file: Option<(&str, &Path)>,
) -> String {
    let line = |key: &str, value: &str| format!("{key} = \"{}\"\n", escape(value));
    let mut config = line("url", &format!("{base}{path}"));
    config.push_str(&line("request", method));
    config.push_str(&line(
        "header",
        &format!("Authorization: Bot {}", token.secret()),
    ));
    let agent = format!(
        "User-Agent: DiscordBot (https://fuxx.fitzfitz.site, {})",
        env!("CARGO_PKG_VERSION")
    );
    config.push_str(&line("header", &agent));
    match (body, file) {
        (body, Some((name, at))) => {
            let payload = body.map_or_else(|| "{}".into(), Value::to_string);
            config.push_str(&line("form-string", &format!("payload_json={payload}")));
            config.push_str(&line(
                "form",
                &format!("files[0]=@{};filename={name}", at.display()),
            ));
        }
        (Some(body), None) => {
            config.push_str(&line("header", "Content-Type: application/json"));
            config.push_str(&line("data-binary", &body.to_string()));
        }
        // An empty body still says `Content-Length: 0` (Discord answers a PUT or POST without one with 411).
        (None, None) if matches!(method, "PUT" | "POST" | "PATCH") => {
            config.push_str(&line("data-binary", ""));
        }
        (None, None) => {}
    }
    config
}

/// Discord's error code in a failed answer.
pub(crate) fn code_of(body: &str) -> Option<u64> {
    serde_json::from_str::<Value>(body).ok()?["code"].as_u64()
}

/// A failed call, sorted; `needs` is the permission the call needed (named when Discord refuses it).
pub(crate) fn classify(status: u16, body: &str, needs: &str) -> RemoteError {
    let json: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    match (status, json["code"].as_u64()) {
        (401, _) => RemoteError::TokenRevoked,
        (403, Some(MISSING_PERMISSIONS)) => RemoteError::MissingPermission(needs.into()),
        (403, Some(MISSING_ACCESS)) => RemoteError::MissingPermission("View Channel".into()),
        // Any other 403 (an edge block, a code fuxx doesn't know) isn't a removal: that forgets the pairing.
        (404, Some(UNKNOWN_GUILD)) => RemoteError::Kicked,
        (404, Some(UNKNOWN_CHANNEL)) => RemoteError::ThreadGone,
        (429, _) => {
            let wait = json["retry_after"]
                .as_f64()
                .unwrap_or(1.0)
                .ceil()
                .clamp(1.0, 600.0);
            RemoteError::TooFast { wait: wait as u16 }
        }
        (500.., _) => RemoteError::Offline,
        _ => RemoteError::Api {
            code: status,
            about: json["message"]
                .as_str()
                .map_or_else(|| body.chars().take(200).collect(), str::to_string),
        },
    }
}

/// An answer's JSON (`Null` for an empty one), or its failure sorted.
pub(crate) fn json_of((status, body): (u16, String), needs: &str) -> Result<Value, RemoteError> {
    if !(200..300).contains(&status) {
        return Err(classify(status, &body, needs));
    }
    if body.trim().is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(&body).map_err(|e| RemoteError::Api {
        code: status,
        about: format!("an unreadable answer: {e}"),
    })
}

#[cfg(test)]
#[path = "rest_tests.rs"]
mod tests;
