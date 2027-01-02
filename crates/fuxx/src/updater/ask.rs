//! Asking GitHub for fuxx's latest release: its API, and the release's page while GitHub takes no more questions from
//! this network (60 an hour for everyone behind one address). Must not: decide what an answer means for the app
//! (`updater` does).

use std::process::Command;
use std::time::Duration;

use fuxx_base::clock::{clock_hm, utc_offset};

use super::RELEASES_PAGE;
use crate::update_release::{self, Release, parse_version};

/// GitHub's latest release of fuxx, as JSON. Public repo: no token.
pub const API_URL: &str = "https://api.github.com/repos/fitzfitz/fuxx-cli/releases/latest";
/// Where a release's own page is, before its tag.
const TAG_PAGE: &str = "https://github.com/fitzfitz/fuxx-cli/releases/tag/";

const OFFLINE: &str = "offline or unreachable";
/// The backstop for curl's own `--max-time 20`.
const CURL_CAP: Duration = Duration::from_secs(30);

/// What GitHub's API answered.
#[derive(Clone, Debug, PartialEq)]
enum Answer {
    Json(String),
    /// It takes no more questions from this network, until then (Unix seconds) if it says so.
    Limit(Option<i64>),
    /// Another error, or none at all: why.
    Failed(String),
}

/// The latest release. Blocks for up to 40 s: call it off the UI thread.
pub fn latest() -> Result<Release, String> {
    let answer = match curl(&api_args()) {
        Some((ok, out)) => curl_answer(ok, &out),
        None => Answer::Failed(OFFLINE.into()),
    };
    let page = || curl(&page_args()).and_then(|(ok, leads_to)| ok.then_some(leads_to));
    // The next whole minute: at the one it is in, GitHub may still refuse.
    let clock = |at: i64| {
        let at = at + 59;
        clock_hm(at, utc_offset(at.max(0) as u64 * 1000))
    };
    read(answer, page, clock)
}

fn curl(args: &[&str]) -> Option<(bool, String)> {
    let mut curl = Command::new("/usr/bin/curl");
    fuxx_base::proc::run_plain(curl.args(args), CURL_CAP)
}

/// curl's arguments for the API: fail on an HTTP error, quiet but for errors, follow redirects, 20 s at most, GitHub's
/// JSON, and on a last line of its own the status code and what is left of the hour's limit (an old curl can't say).
fn api_args() -> [&'static str; 8] {
    [
        "-fsSL",
        "--max-time",
        "20",
        "-H",
        "Accept: application/vnd.github+json",
        "-w",
        "\n%{http_code} %header{x-ratelimit-remaining} %header{x-ratelimit-reset}",
        API_URL,
    ]
}

/// curl's arguments for the page of the latest release: only where it leads.
fn page_args() -> [&'static str; 8] {
    [
        "-fsSI",
        "--max-time",
        "20",
        "-o",
        "/dev/null",
        "-w",
        "%{redirect_url}",
        RELEASES_PAGE,
    ]
}

/// curl's output (`body`, a newline, the status code and the limit's headers), given whether curl succeeded. No status
/// (`000`), or a transfer curl gave up on, is "offline or unreachable".
fn curl_answer(succeeded: bool, stdout: &str) -> Answer {
    let offline = || Answer::Failed(OFFLINE.into());
    let Some((body, last)) = stdout.rsplit_once('\n') else {
        return offline();
    };
    let mut said = last.split(' ');
    let Some(code) = said.next().and_then(|code| code.parse::<u16>().ok()) else {
        return offline();
    };
    let mut number = || said.next().and_then(|n| n.parse::<i64>().ok());
    let (left, until) = (number(), number());
    match code {
        200..=299 if succeeded => Answer::Json(body.to_string()),
        403 | 429 => Answer::Limit(until.filter(|_| left == Some(0))),
        100..=599 if !(200..=299).contains(&code) => {
            Answer::Failed(format!("GitHub answered {code}"))
        }
        _ => offline(),
    }
}

/// The release `answer` tells of. At GitHub's limit, the one the `page` leads to; `clock` writes a moment's time.
fn read(
    answer: Answer,
    page: impl FnOnce() -> Option<String>,
    clock: impl Fn(i64) -> String,
) -> Result<Release, String> {
    match answer {
        Answer::Json(json) => update_release::parse_latest(&json),
        Answer::Failed(why) => Err(why),
        Answer::Limit(until) => page().as_deref().and_then(from_page).ok_or_else(|| {
            let when = until.map_or("later".into(), |at| format!("after {}", clock(at)));
            format!("GitHub's limit for your network is reached. Try again {when}.")
        }),
    }
}

/// The release whose own page is at `url`. Without its zip: the page gives no checksum to install it by.
fn from_page(url: &str) -> Option<Release> {
    let version = parse_version(url.trim().strip_prefix(TAG_PAGE)?)?;
    Some(Release {
        version,
        page_url: url.trim().to_string(),
        notes: String::new(),
        zip: None,
    })
}

#[cfg(test)]
#[path = "ask_tests.rs"]
mod tests;
