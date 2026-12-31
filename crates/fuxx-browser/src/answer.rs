//! A `browser.*` answer as an agent or a person reads it: the shell command and the agents' tools print the same.
//! Must not: print a page's words without saying whose they are, but for what is asked for as data (`eval`), or an address
//! as it is (`redact`).

use serde::de::DeserializeOwned;
use serde_json::Value;

use fuxx_base::text::one_line;

use crate::comments::render_list;
use crate::device::Device;
use crate::drive::{Caused, Exchange, Line, PAGES_WORDS, Request};
use crate::pick::redact;
use crate::scripts::{node_line, quoted, render_outline};

/// `result`, the answer to `method`, as text (empty: nothing to say). An answer that isn't what `method` gives is shown as
/// it is.
pub fn text(method: &str, result: &Value) -> String {
    let words = match method {
        "browser.open" | "browser.back" | "browser.reload" | "browser.url" | "browser.tab"
        | "browser.new_tab" => Some(page_lines(result)),
        "browser.snapshot" => read(result).map(|s| pages(&render_outline(&s))),
        "browser.read" => result["text"].as_str().map(pages),
        "browser.eval" => serde_json::to_string_pretty(&result["value"]).ok(),
        "browser.comments" => read(&result["comments"]).map(|c: Vec<_>| render_list(&c)),
        "browser.screenshot" => result["path"].as_str().map(str::to_string),
        "browser.find" => listed(
            &result["found"],
            "nothing like that is in sight on the page",
            node_line,
        ),
        "browser.console" => listed(
            &result["lines"],
            "nothing new in the console",
            Line::to_string,
        ),
        "browser.network" if result["request"].is_object() => {
            read(&result["request"]).map(|e: Exchange| pages(&e.to_string()))
        }
        "browser.device" => device_line(&result["device"]),
        "browser.cdp" => result["address"].as_str().map(str::to_string),
        "browser.network" => listed(&result["requests"], "no new requests", Request::to_string),
        "browser.tabs" => listed(&result["tabs"], "no browser tabs", tab_line),
        "browser.close" | "browser.wait" | "browser.highlight" => Some(String::new()),
        _ => read(result).map(|c: Caused| c.text()),
    };
    words.unwrap_or_else(|| result.to_string())
}

fn read<T: DeserializeOwned>(value: &Value) -> Option<T> {
    serde_json::from_value(value.clone()).ok()
}

/// `words`, said to be the page's.
fn pages(words: &str) -> String {
    format!("{PAGES_WORDS}\n{words}")
}

/// A line for each of `list`, said to be the page's; `none` when there are none.
fn listed<T: DeserializeOwned>(
    list: &Value,
    none: &str,
    line: impl Fn(&T) -> String,
) -> Option<String> {
    let list: Vec<T> = read(list)?;
    let lines: Vec<String> = list.iter().map(line).collect();
    Some(if lines.is_empty() {
        none.to_string()
    } else {
        pages(&lines.join("\n"))
    })
}

/// A page as `url: …` and `title: …` lines (no title line while it has none), and a last `loading` line while it is still
/// loading.
fn page_lines(page: &Value) -> String {
    let url = page["url"].as_str().unwrap_or_default();
    let mut lines = vec![format!("url: {}", redact::address(&one_line(url)))];
    let title = page["title"].as_str().filter(|t| !t.is_empty());
    lines.extend(title.map(|t| format!("title: {}", quoted(t))));
    if page["loading"].as_bool() == Some(true) {
        lines.push("loading".to_string());
    }
    let lines = lines.join("\n");
    if title.is_some() {
        pages(&lines)
    } else {
        lines
    }
}

/// The size a page is shown at (`null`: its tab's).
fn device_line(device: &Value) -> Option<String> {
    if device.is_null() {
        return Some("the page is as large as its tab again".to_string());
    }
    let Device {
        width,
        height,
        touch,
        ..
    } = read(device)?;
    let touch = if touch { ", with touch" } else { "" };
    Some(format!("the page is {width} x {height} now{touch}"))
}

/// A browser tab in `browser.tabs`: `2. "Home" http://localhost:3000/ (in use)`.
fn tab_line(tab: &Value) -> String {
    let word = |key: &str| tab[key].as_str().unwrap_or_default();
    let used = if tab["used"] == true { " (in use)" } else { "" };
    let url = redact::address(&one_line(word("url")));
    let line = format!("{}. {} {url}", tab["n"], quoted(word("title")));
    format!("{}{used}", line.trim_end())
}

#[cfg(test)]
#[path = "answer_tests.rs"]
mod tests;
