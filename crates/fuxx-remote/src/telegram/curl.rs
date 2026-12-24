//! `frankenstein`'s `TelegramApi` on the system's curl. The URL (which holds the token) and the body go in curl's
//! config on its stdin (`-K -`), so no process list or log shows the token. curl prints the reply, then the HTTP
//! status and the server's `Date` header (kept, so fuxx can judge lateness on Telegram's clock). Failed calls come
//! back sorted into `RemoteError`s (token revoked, kicked, moved, polled elsewhere, topic closed or gone, too fast).

use crate::telegram::bot::Clocked;
use crate::{ChatId, RemoteError, Token};
use frankenstein::response::ErrorResponse;
use fuxx_base::proc::{self, Ran, RunOptions};
use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

pub(crate) const API: &str = "https://api.telegram.org";
const CURL: &str = "/usr/bin/curl";
/// Above curl's own `--max-time 35` (a long poll waits 25 s), so curl's limit is the one that acts.
const CAP: Duration = Duration::from_secs(40);
pub(crate) const CURL_ARGS: [&str; 7] = [
    "-sS",
    "--max-time",
    "35",
    "-K",
    "-",
    "-w",
    "\n%{http_code}\n%header{date}",
];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// The Bot API through curl.
pub struct CurlApi {
    base: String,
    token: Token,
    /// The last reply's server time (Unix seconds; 0 before any).
    server_time: AtomicU64,
}

impl CurlApi {
    pub fn new(token: Token) -> CurlApi {
        CurlApi::at(API, token)
    }

    pub(crate) fn at(base: &str, token: Token) -> CurlApi {
        CurlApi {
            base: base.to_string(),
            token,
            server_time: AtomicU64::new(0),
        }
    }

    /// Runs curl with `config` on its stdin: the status and the body.
    fn call(&self, config: &str) -> Result<(u16, String), RemoteError> {
        let mut command = Command::new(CURL);
        command.args(CURL_ARGS);
        let Ran::Exited(_, (out, _)) =
            proc::run(command, Some(config.as_bytes()), &RunOptions::git(CAP))
        else {
            return Err(RemoteError::Offline);
        };
        let out = String::from_utf8_lossy(&out);
        let (code, date, body) = read_reply(&out).ok_or(RemoteError::Offline)?;
        if let Some(date) = date {
            self.server_time.store(date, Ordering::Relaxed);
        }
        if code == 0 {
            return Err(RemoteError::Offline);
        }
        Ok((code, body.to_string()))
    }
}

impl Clocked for CurlApi {
    fn server_time(&self) -> Option<u64> {
        Some(self.server_time.load(Ordering::Relaxed)).filter(|t| *t > 0)
    }
}

impl frankenstein::TelegramApi for CurlApi {
    type Error = RemoteError;

    fn request<P, O>(&self, method: &str, params: Option<P>) -> Result<O, RemoteError>
    where
        P: serde::Serialize + std::fmt::Debug,
        O: serde::de::DeserializeOwned,
    {
        let body = params
            .map(|p| serde_json::to_string(&p))
            .transpose()
            .map_err(unwritable)?;
        let (code, reply) = self.call(&json_config(
            &self.base,
            &self.token,
            method,
            body.as_deref(),
        ))?;
        decode(code, &reply)
    }

    fn request_with_form_data<P, O>(
        &self,
        method: &str,
        params: P,
        files: Vec<(&str, PathBuf)>,
    ) -> Result<O, RemoteError>
    where
        P: serde::Serialize + std::fmt::Debug,
        O: serde::de::DeserializeOwned,
    {
        let Value::Object(map) = serde_json::to_value(&params).map_err(unwritable)? else {
            return Err(RemoteError::Api {
                code: 0,
                about: "the call's fields aren't a JSON object".into(),
            });
        };
        let fields: Vec<(String, String)> = map
            .into_iter()
            .filter(|(key, _)| files.iter().all(|(file, _)| file != key))
            .map(|(key, value)| match value {
                Value::String(s) => (key, s),
                other => (key, other.to_string()),
            })
            .collect();
        let (code, reply) = self.call(&form_config(
            &self.base,
            &self.token,
            method,
            &fields,
            &files,
        ))?;
        decode(code, &reply)
    }
}

fn unwritable(e: serde_json::Error) -> RemoteError {
    RemoteError::Api {
        code: 0,
        about: format!("the call can't be written: {e}"),
    }
}

fn decode<O: serde::de::DeserializeOwned>(code: u16, body: &str) -> Result<O, RemoteError> {
    if !(200..300).contains(&code) {
        return Err(classify(code, body));
    }
    serde_json::from_str(body).map_err(|e| RemoteError::Api {
        code,
        about: format!("an unreadable reply: {e}"),
    })
}

/// curl's config for a JSON call (`body`), or a call with no fields.
pub(crate) fn json_config(base: &str, token: &Token, method: &str, body: Option<&str>) -> String {
    let mut config = url_line(base, token, method);
    match body {
        Some(body) => {
            config.push_str("header = \"Content-Type: application/json\"\n");
            config.push_str(&format!("data-binary = \"{}\"\n", escape(body)));
        }
        None => config.push_str("request = \"POST\"\n"),
    }
    config
}

/// curl's config for a form call: text fields as they are, files by path.
pub(crate) fn form_config(
    base: &str,
    token: &Token,
    method: &str,
    fields: &[(String, String)],
    files: &[(&str, PathBuf)],
) -> String {
    let mut config = url_line(base, token, method);
    for (key, value) in fields {
        config.push_str(&format!(
            "form-string = \"{}\"\n",
            escape(&format!("{key}={value}"))
        ));
    }
    for (key, path) in files {
        config.push_str(&format!(
            "form = \"{}\"\n",
            escape(&format!("{key}=@{}", path.display()))
        ));
    }
    config
}

fn url_line(base: &str, token: &Token, method: &str) -> String {
    format!(
        "url = \"{}\"\n",
        escape(&format!("{base}/bot{}/{method}", token.secret()))
    )
}

/// A value for a quoted curl config string: `\` and `"` escaped, and the line breaks and tab curl reads back.
pub(crate) fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

/// curl's output read from the end: the status (0 when it got none), the `Date` header's time, and the body.
pub(crate) fn read_reply(out: &str) -> Option<(u16, Option<u64>, &str)> {
    let mut parts = out.rsplitn(3, '\n');
    let date = parts.next()?;
    let code = parts.next()?.trim().parse().ok()?;
    Some((code, http_date(date.trim()), parts.next().unwrap_or("")))
}

/// An HTTP date (`Mon, 14 Dec 2026 10:00:00 GMT`) as Unix seconds.
pub(crate) fn http_date(s: &str) -> Option<u64> {
    let [_, day, month, year, time, _] = s.split_whitespace().collect::<Vec<_>>()[..] else {
        return None;
    };
    let month = u32::try_from(MONTHS.iter().position(|m| *m == month)? + 1).ok()?;
    let days = fuxx_base::dates::days_from_civil(year.parse().ok()?, month, day.parse().ok()?);
    let mut hms = time.split(':').map(str::parse::<i64>);
    let (h, m, sec) = (hms.next()?.ok()?, hms.next()?.ok()?, hms.next()?.ok()?);
    u64::try_from(days * 86_400 + h * 3_600 + m * 60 + sec).ok()
}

/// A failed call, sorted.
pub(crate) fn classify(code: u16, body: &str) -> RemoteError {
    let Ok(error) = serde_json::from_str::<ErrorResponse>(body) else {
        return RemoteError::Api {
            code,
            about: body.chars().take(200).collect(),
        };
    };
    if let Some(id) = error.parameters.and_then(|p| p.migrate_to_chat_id) {
        return RemoteError::Moved(ChatId(id));
    }
    if let Some(wait) = error.parameters.and_then(|p| p.retry_after) {
        return RemoteError::TooFast { wait };
    }
    let about = error.description;
    let lower = about.to_lowercase();
    match code {
        401 => RemoteError::TokenRevoked,
        403 => RemoteError::Kicked,
        409 => RemoteError::Conflict,
        _ if lower.contains("topic_closed") => RemoteError::ThreadClosed,
        _ if ["thread not found", "topic_deleted", "topic_id_invalid"]
            .iter()
            .any(|t| lower.contains(t)) =>
        {
            RemoteError::ThreadGone
        }
        _ if lower.contains("not enough rights") => RemoteError::NotAdmin,
        _ => RemoteError::Api { code, about },
    }
}

#[cfg(test)]
#[path = "curl_tests.rs"]
mod tests;
