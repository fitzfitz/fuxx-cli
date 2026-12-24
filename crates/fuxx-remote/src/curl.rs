//! The system's curl, shared by the adapters: the request (its URL and headers, which may hold the token, and its
//! body) goes in curl's config on stdin (`-K -`), so no process list or log shows a secret. curl prints the reply,
//! then the HTTP status and the server's `Date` header; a call that got no status is `Offline`.

use crate::RemoteError;
use fuxx_base::proc::{self, Ran, RunOptions};
use std::process::Command;
use std::time::Duration;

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

/// A reply: its HTTP status, body, and the server's clock from its `Date` header (Unix seconds).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Curled {
    pub(crate) status: u16,
    pub(crate) body: String,
    pub(crate) date: Option<u64>,
}

/// Runs curl with `config` on its stdin.
pub(crate) fn run(config: &str) -> Result<Curled, RemoteError> {
    let mut command = Command::new(CURL);
    command.args(CURL_ARGS);
    let Ran::Exited(_, (out, _)) =
        proc::run(command, Some(config.as_bytes()), &RunOptions::git(CAP))
    else {
        return Err(RemoteError::Offline);
    };
    let out = String::from_utf8_lossy(&out);
    let (status, date, body) = read_reply(&out).ok_or(RemoteError::Offline)?;
    if status == 0 {
        return Err(RemoteError::Offline);
    }
    Ok(Curled {
        status,
        body: body.to_string(),
        date,
    })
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

#[cfg(test)]
#[path = "curl_tests.rs"]
mod tests;
