//! A `browser.*` request read into a command, and the words of what one answers: a click's error, a
//! screenshot's file. Must not: reach a page (`browser_host` runs a command on the tab's page).

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

use fuxx_wire::params::{opt_str, required_str};
use fuxx_wire::scripting::ApiError;

use crate::drive::Ref;

/// `wait`'s limit when none is given, and the longest it takes.
const WAIT_DEFAULT: Duration = Duration::from_secs(30);
const WAIT_MAX: Duration = Duration::from_secs(300);

/// A `browser.*` request, its parameters checked.
#[derive(Debug, Clone, PartialEq)]
pub enum BrowserCommand {
    Open {
        url: String,
    },
    Snapshot,
    Click {
        r#ref: Ref,
    },
    Fill {
        r#ref: Ref,
        text: String,
    },
    Press {
        key: String,
    },
    Read,
    Eval {
        js: String,
    },
    /// Until the page shows `text` and has an element matching `selector` (at least one is
    /// given), for at most `limit`.
    Wait {
        text: Option<String>,
        selector: Option<String>,
        limit: Duration,
    },
    /// To `path`, or a new file in the temp folder.
    Screenshot {
        path: Option<PathBuf>,
    },
    Url,
    Back,
    Reload,
    Close,
    /// The comments of the page shown, after `resolve` is taken away.
    Comments {
        resolve: Option<u32>,
    },
}

impl BrowserCommand {
    /// The command `method` asks for, with its parameters from `p`.
    pub fn parse(method: &str, p: &Value) -> Result<Self, ApiError> {
        let text = |key: &str| required_str(p, key).map(str::to_string);
        Ok(match method {
            "browser.open" => Self::Open { url: text("url")? },
            "browser.snapshot" => Self::Snapshot,
            "browser.click" => Self::Click {
                r#ref: reference(p, "ref")?,
            },
            "browser.fill" => Self::Fill {
                r#ref: reference(p, "ref")?,
                text: text("text")?,
            },
            "browser.press" => Self::Press { key: text("key")? },
            "browser.read" => Self::Read,
            "browser.eval" => Self::Eval { js: text("js")? },
            "browser.wait" => wait_params(p)?,
            "browser.screenshot" => Self::Screenshot {
                path: screenshot_path(p)?,
            },
            "browser.url" => Self::Url,
            "browser.back" => Self::Back,
            "browser.reload" => Self::Reload,
            "browser.close" => Self::Close,
            "browser.comments" => Self::Comments {
                resolve: comment_number(p)?,
            },
            other => {
                return Err(ApiError::unknown_method(format!(
                    "unknown method \"{other}\" (see system.version)"
                )));
            }
        })
    }
}

/// The ref in `key`.
fn reference(p: &Value, key: &str) -> Result<Ref, ApiError> {
    required_str(p, key)?.parse().map_err(ApiError::bad_request)
}

/// `browser.comments`' `resolve`: the number of the comment that is done, if one is.
fn comment_number(p: &Value) -> Result<Option<u32>, ApiError> {
    match p.get("resolve") {
        None | Some(Value::Null) => Ok(None),
        Some(number) => (number.as_u64())
            .and_then(|n| u32::try_from(n).ok())
            .map(Some)
            .ok_or_else(|| ApiError::bad_request("resolve must be a comment's number")),
    }
}

/// `browser.wait`'s `text` and `selector` (empty counts as absent; one is needed) and its
/// `timeout_ms` (30 s when absent, at most 300 s).
fn wait_params(p: &Value) -> Result<BrowserCommand, ApiError> {
    let given = |key: &str| -> Result<Option<String>, ApiError> {
        Ok(opt_str(p, key)?
            .filter(|s| !s.is_empty())
            .map(str::to_string))
    };
    let (text, selector) = (given("text")?, given("selector")?);
    if text.is_none() && selector.is_none() {
        return Err(ApiError::bad_request("wait needs text or selector"));
    }
    let limit = match p.get("timeout_ms") {
        None | Some(Value::Null) => WAIT_DEFAULT,
        Some(ms) => ms
            .as_u64()
            .map(Duration::from_millis)
            .ok_or_else(|| {
                ApiError::bad_request("timeout_ms must be a whole number of milliseconds")
            })?
            .min(WAIT_MAX),
    };
    Ok(BrowserCommand::Wait {
        text,
        selector,
        limit,
    })
}

/// `browser.screenshot`'s `path`: absent or empty is a temp file; else a full path in a
/// folder that exists (the PNG is written as is, replacing any file there).
fn screenshot_path(p: &Value) -> Result<Option<PathBuf>, ApiError> {
    let Some(path) = opt_str(p, "path")?.filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let path = PathBuf::from(path);
    if path.is_relative() {
        return Err(ApiError::bad_request(format!(
            "path must be a full path: {}",
            path.display()
        )));
    }
    match path.parent() {
        Some(folder) if folder.is_dir() => Ok(Some(path)),
        Some(folder) => Err(ApiError::not_found(format!(
            "no folder {}",
            folder.display()
        ))),
        None => Err(ApiError::bad_request("path must name a file")),
    }
}

/// What a click, fill or press script answered: `{ok: true}`, or its error as it is, but an
/// unknown ref says to take a new snapshot.
pub fn action_answer(answer: &Value) -> Result<(), String> {
    match answer.get("error") {
        Some(error) => {
            let error = error
                .as_str()
                .map_or_else(|| error.to_string(), str::to_string);
            if error.starts_with("unknown ref ") {
                Err(format!("{error} (take a new snapshot)"))
            } else {
                Err(error)
            }
        }
        None if answer.get("ok") == Some(&Value::Bool(true)) => Ok(()),
        None => Err(format!("the page's answer isn't ok or an error: {answer}")),
    }
}

/// A screenshot's file when none is named: `fuxx-browser-s<N>-<unix ms>.png` in `dir`.
pub fn screenshot_file(dir: &Path, session: u64, ms: u64) -> PathBuf {
    dir.join(format!("fuxx-browser-s{session}-{ms}.png"))
}

#[cfg(test)]
#[path = "command_tests.rs"]
mod tests;
