//! What a page's recorder kept, read back: the lines of its console and its scripts' requests. It is the page's word, from the
//! page's world, so the limits are kept here too, a line stays one line, and secrets in it are hidden.
//! Must not: trust a level, a number or a length because the recorder would have written it so.

use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use fuxx_base::text::{cut, one_line};

use crate::pick::redact;

const KEPT: usize = 200;
const LONG: usize = 500;

/// What was kept since a number: `last` is the one to ask from next.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Recorded {
    pub last: u64,
    pub console: Vec<Line>,
    pub requests: Vec<Request>,
}

/// A line of the console. `level`: `log`, `info`, `warn`, `error` or `debug`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub level: String,
    pub text: String,
}

/// A request a script of the page made. `ms` is there once it has ended, `status` when it had one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Request {
    pub method: String,
    pub url: String,
    pub status: Option<u16>,
    pub error: Option<String>,
    pub ms: Option<u64>,
}

const LEVELS: [&str; 5] = ["log", "info", "warn", "error", "debug"];

impl Recorded {
    /// `value` as the recorder answered it; what isn't as it writes it is left out.
    pub fn read(value: &Value) -> Self {
        Self {
            last: value["last"].as_u64().unwrap_or_default(),
            console: newest(&value["console"], line),
            requests: newest(&value["requests"], request),
        }
    }
}

impl Request {
    pub fn ended(&self) -> bool {
        self.ms.is_some()
    }
}

impl Line {
    pub fn is_error(&self) -> bool {
        self.level == "error"
    }
}

fn newest<T>(list: &Value, read: impl Fn(&Value) -> Option<T>) -> Vec<T> {
    let list = list.as_array().map_or(&[][..], Vec::as_slice);
    let from = list.len().saturating_sub(KEPT);
    list[from..].iter().filter_map(read).collect()
}

fn line(value: &Value) -> Option<Line> {
    let said = redact::tokens(value["text"].as_str()?);
    let text = match value["url"].as_str() {
        Some(url) => format!("{said} {}", redact::address(url)),
        None => said,
    };
    let level = value["level"].as_str().unwrap_or_default();
    Some(Line {
        level: LEVELS
            .into_iter()
            .find(|l| *l == level)
            .unwrap_or("log")
            .to_string(),
        text: short(&text),
    })
}

fn request(value: &Value) -> Option<Request> {
    Some(Request {
        method: short(value["method"].as_str()?),
        url: short(&redact::address(value["url"].as_str()?)),
        status: (value["status"].as_u64())
            .and_then(|s| u16::try_from(s).ok())
            .filter(|s| *s > 0),
        error: value["error"].as_str().map(short),
        ms: value["ms"].as_u64(),
    })
}

fn short(text: &str) -> String {
    cut(&one_line(text), LONG)
}

impl fmt::Display for Line {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.level, self.text)
    }
}

impl fmt::Display for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.method, self.url)?;
        match (self.ms, &self.error, self.status) {
            (None, ..) => f.write_str(" still going"),
            (Some(ms), Some(error), _) => write!(f, " failed: {error} ({ms} ms)"),
            (Some(ms), None, Some(status)) => write!(f, " {status} ({ms} ms)"),
            (Some(ms), None, None) => write!(f, " answered ({ms} ms)"),
        }
    }
}
