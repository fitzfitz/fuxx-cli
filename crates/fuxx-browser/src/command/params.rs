//! A `browser.*` request's parameters, each checked and in the words of what it isn't.
//! Must not: know which command they are for (`super`).

use std::path::PathBuf;
use std::time::Duration;

use serde_json::Value;

use fuxx_wire::params::{opt_str, required_str};
use fuxx_wire::scripting::ApiError;

use super::BrowserCommand;
use crate::device::Device;
use crate::dialog::Reply;
use crate::drive::{Find, Ref, Scroll};

/// `wait`'s limit when none is given, and the longest it takes.
const WAIT_DEFAULT: Duration = Duration::from_secs(30);
const WAIT_MAX: Duration = Duration::from_secs(300);
/// The farthest one scroll goes, in what is in sight.
const MAX_PAGES: f64 = 1000.0;

/// `p[key]` as text; empty counts as absent.
pub(super) fn given(p: &Value, key: &str) -> Result<Option<String>, ApiError> {
    Ok(opt_str(p, key)?
        .filter(|s| !s.is_empty())
        .map(str::to_string))
}

/// `browser.scroll`'s `ref` (into the middle, unless `pages` is given) and `pages` (times what is in sight, up below 0;
/// 1 with neither).
pub(super) fn scroll_params(p: &Value) -> Result<Scroll, ApiError> {
    let on = given(p, "ref")?
        .map(|r| r.parse::<Ref>())
        .transpose()
        .map_err(ApiError::bad_request)?;
    let pages = match p.get("pages") {
        None | Some(Value::Null) => None,
        Some(pages) => Some(
            (pages.as_f64())
                .filter(|n| n.abs() <= MAX_PAGES)
                .ok_or_else(|| {
                    ApiError::bad_request("pages must be a number, 1 for what is in sight")
                })?,
        ),
    };
    Ok(match (on, pages) {
        (Some(r), None) => Scroll::To(r),
        (on, pages) => Scroll::By {
            on,
            pages: pages.unwrap_or(1.0),
        },
    })
}

/// `browser.find`'s one of `role` (with a `name` if wanted), `text`, `label` and `testid`.
pub(super) fn find_params(p: &Value) -> Result<Find, ApiError> {
    let name = given(p, "name")?;
    let by = (
        given(p, "role")?,
        given(p, "text")?,
        given(p, "label")?,
        given(p, "testid")?,
    );
    Ok(match by {
        (Some(role), None, None, None) => return Ok(Find::Role { role, name }),
        _ if name.is_some() => {
            return Err(ApiError::bad_request("name goes with a role"));
        }
        (None, Some(text), None, None) => Find::Text(text),
        (None, None, Some(label), None) => Find::Label(label),
        (None, None, None, Some(id)) => Find::TestId(id),
        _ => {
            return Err(ApiError::bad_request(
                "find needs one of role, text, label and testid",
            ));
        }
    })
}

/// `browser.dialog`'s `accept`, and the `text` typed.
pub(super) fn dialog_reply(p: &Value) -> Result<Reply, ApiError> {
    let text = opt_str(p, "text")?.map(str::to_string);
    match (p.get("accept").and_then(Value::as_bool), text) {
        (Some(true), text) => Ok(Reply::Accept(text)),
        (Some(false), None) => Ok(Reply::Dismiss),
        (Some(false), Some(_)) => Err(ApiError::bad_request("text goes with accept")),
        (None, _) => Err(ApiError::bad_request("accept must be true or false")),
    }
}

/// `browser.tab`'s `n`, from 1.
pub(super) fn tab_number(p: &Value) -> Result<usize, ApiError> {
    p.get("n")
        .and_then(Value::as_u64)
        .and_then(|n| usize::try_from(n).ok())
        .filter(|n| *n > 0)
        .ok_or_else(|| ApiError::bad_request("n must be a tab's number, from 1 (see tabs)"))
}

/// `browser.network`'s `n`, from 1; none: the list.
pub(super) fn request_number(p: &Value) -> Result<Option<u64>, ApiError> {
    match p.get("n") {
        None | Some(Value::Null) => Ok(None),
        Some(n) => (n.as_u64().filter(|n| *n > 0)).map(Some).ok_or_else(|| {
            ApiError::bad_request("n must be a request's number, from 1 (see network)")
        }),
    }
}

/// `browser.device`'s `size`; none: `off`.
pub(super) fn device(p: &Value) -> Result<Option<Device>, ApiError> {
    match required_str(p, "size")? {
        "off" => Ok(None),
        size => size.parse().map(Some).map_err(ApiError::bad_request),
    }
}

/// The ref in `key`.
pub(super) fn reference(p: &Value, key: &str) -> Result<Ref, ApiError> {
    required_str(p, key)?.parse().map_err(ApiError::bad_request)
}

/// `browser.comments`' `resolve`: the number of the comment that is done, if one is.
pub(super) fn comment_number(p: &Value) -> Result<Option<u32>, ApiError> {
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
pub(super) fn wait_params(p: &Value) -> Result<BrowserCommand, ApiError> {
    let (text, selector) = (given(p, "text")?, given(p, "selector")?);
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

/// `path`, when it is a full one.
pub(super) fn full_path(path: &str) -> Result<PathBuf, ApiError> {
    let path = PathBuf::from(path);
    if path.is_relative() {
        return Err(ApiError::bad_request(format!(
            "path must be a full path: {}",
            path.display()
        )));
    }
    Ok(path)
}

/// `browser.screenshot`'s `path`: absent or empty is a temp file; else a full path in a
/// folder that exists (the PNG is written as is, replacing any file there).
pub(super) fn screenshot_path(p: &Value) -> Result<Option<PathBuf>, ApiError> {
    let Some(path) = opt_str(p, "path")?.filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let path = full_path(path)?;
    match path.parent() {
        Some(folder) if folder.is_dir() => Ok(Some(path)),
        Some(folder) => Err(ApiError::not_found(format!(
            "no folder {}",
            folder.display()
        ))),
        None => Err(ApiError::bad_request("path must name a file")),
    }
}
