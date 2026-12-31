//! The two tools an agent works a page with (Browser 2): `browser_look` changes nothing, `browser_do` acts. Each call is one
//! `browser.*` request, the one the shell command makes. Their words sit in every agent tab's context on every turn, so they
//! are kept short. Must not: send a request, or know whose browser it is for (whoever sends it does).

use std::time::Duration;

use serde_json::{Map, Value, json};

use fuxx_base::text::one_line;
use fuxx_wire::scripting::Request;

use crate::command::Step;
use crate::pick::redact;
use crate::scripts::quoted;

pub const LOOK: &str = "browser_look";
pub const DO: &str = "browser_do";
pub const NAMES: [&str; 2] = [LOOK, DO];

/// One `what` or `act`: the request it is, and which of the call's arguments go with it.
struct Way {
    word: &'static str,
    method: &'static str,
    takes: &'static [&'static str],
}

const fn way(word: &'static str, method: &'static str, takes: &'static [&'static str]) -> Way {
    Way {
        word,
        method,
        takes,
    }
}

const LOOKS: &[Way] = &[
    way("page", "browser.snapshot", &[]),
    way("text", "browser.read", &[]),
    way(
        "find",
        "browser.find",
        &["role", "name", "text", "label", "testid"],
    ),
    way("console", "browser.console", &[]),
    way("network", "browser.network", &["n"]),
    way("screenshot", "browser.screenshot", &[]),
    way("tabs", "browser.tabs", &[]),
    way("comments", "browser.comments", &[]),
    way("wait", "browser.wait", &["text", "selector", TIMEOUT]),
];

const ACTS: &[Way] = &[
    way("open", "browser.open", &["url"]),
    way("click", "browser.click", &["ref"]),
    way("fill", "browser.fill", &["ref", "text"]),
    way("press", "browser.press", &["key"]),
    way("hover", "browser.hover", &["ref"]),
    way("scroll", "browser.scroll", &["ref", "pages"]),
    way("select", "browser.select", &["ref", "text"]),
    way("check", "browser.check", &["ref"]),
    way("uncheck", "browser.uncheck", &["ref"]),
    way("upload", "browser.upload", &["ref", "path"]),
    way("drag", "browser.drag", &["ref", "to"]),
    way("dialog", "browser.dialog", &["accept", "text"]),
    way("back", "browser.back", &[]),
    way("reload", "browser.reload", &[]),
    way("tab", "browser.tab", &["n"]),
    way("new_tab", "browser.new_tab", &["url"]),
    way("close", "browser.close", &[]),
    way("highlight", "browser.highlight", &["ref"]),
    way("eval", "browser.eval", &["js"]),
    way("device", "browser.device", &["size"]),
    way(RESOLVE, "browser.comments", &["n"]),
];

/// What every act takes too.
const WITH_ACTS: [&str; 2] = ["why", "expect_url"];
/// In seconds; the request's is `timeout_ms`.
const TIMEOUT: &str = "timeout";
/// The request's `resolve` is the act's `n`.
const RESOLVE: &str = "resolve";

/// Tool `name`'s ways, the argument that picks one, and what goes with each.
fn tool(name: &str) -> Option<(&'static [Way], &'static str, &'static [&'static str])> {
    match name {
        LOOK => Some((LOOKS, "what", &[])),
        DO => Some((ACTS, "act", &WITH_ACTS)),
        _ => None,
    }
}

fn words(ways: &[Way]) -> Vec<&'static str> {
    ways.iter().map(|w| w.word).collect()
}

/// The tools, as `tools/list` gives them.
pub fn list() -> Value {
    let text = |about: &str| match about {
        "" => json!({ "type": "string" }),
        _ => json!({ "type": "string", "description": about }),
    };
    json!([
        {
            "name": LOOK,
            "description": "Look at the web page in fuxx's browser, beside your chat; changes nothing. \
    page: its outline, each control with a ref like e12. text: all it says. find: by role (and name), text, label or \
    testid. console, network: what is new since the last look; network n: that request in full. tabs: the open pages. comments: what the user \
    left on the page for you. wait: until it has text or selector.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "what": { "type": "string", "enum": words(LOOKS) },
                    "role": text(""),
                    "name": text(""),
                    "text": text(""),
                    "label": text(""),
                    "testid": text(""),
                    "selector": text("CSS."),
                    "n": { "type": "integer" },
                    TIMEOUT: { "type": "number", "description": "Seconds, 30 by default." },
                },
                "required": ["what"],
            },
            "annotations": { "readOnlyHint": true },
        },
        {
            "name": DO,
            "description": "Act on the page in fuxx's browser as a user would, while they watch. The answer says what \
    it caused, so look again only for more. open: url (a new browser if none is open). click, hover, check, uncheck: \
    ref. fill, select: ref, text. press: key, e.g. Enter. scroll: ref into view, or pages (-1 is up). upload: ref, \
    path. drag: ref, to. dialog: answer what the page asks with accept (and text). tab: n, from tabs. new_tab: url. \
    highlight: show the user ref. eval: js. device: size phone, tablet, 1280x720 or off. resolve: comment n is done.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "act": { "type": "string", "enum": words(ACTS) },
                    "ref": text("From browser_look, e.g. e12."),
                    "to": text("A ref."),
                    "text": text(""),
                    "key": text(""),
                    "url": text(""),
                    "path": text("Absolute."),
                    "js": text(""),
                    "pages": { "type": "number" },
                    "n": { "type": "integer" },
                    "size": text(""),
                    "accept": { "type": "boolean" },
                    "why": text("A few words the user sees beside your cursor."),
                    "expect_url": text("Do nothing unless the address contains this."),
                },
                "required": ["act"],
            },
            "annotations": { "readOnlyHint": false },
        },
    ])
}

/// Whether tool `name` has an argument `key`.
pub fn takes(name: &str, key: &str) -> bool {
    tool(name).is_some_and(|(ways, picks, with)| {
        key == picks || with.contains(&key) || ways.iter().any(|w| w.takes.contains(&key))
    })
}

/// The request a call of `name` is, or what is wrong with its arguments.
pub fn request(name: &str, args: &Value) -> Result<Request, String> {
    let (ways, key, with) = tool(name).ok_or_else(|| format!("unknown tool: {name}"))?;
    let known = || words(ways).join(", ");
    let word = (args[key].as_str()).ok_or_else(|| format!("{name} needs `{key}`: {}", known()))?;
    let way = ways
        .iter()
        .find(|w| w.word == word)
        .ok_or_else(|| format!("{name} has no `{key}` {}: {}", quoted(word), known()))?;
    let mut params = Map::new();
    for key in way.takes.iter().chain(with) {
        let Some(value) = args.get(key).filter(|v| !v.is_null()) else {
            continue;
        };
        match *key {
            TIMEOUT => params.insert("timeout_ms".into(), json!(milliseconds(value)?)),
            "n" if way.word == RESOLVE => params.insert(RESOLVE.into(), value.clone()),
            key => params.insert(key.into(), value.clone()),
        };
    }
    if way.word == RESOLVE && !params.contains_key(RESOLVE) {
        return Err("resolve needs `n`, a comment's number".into());
    }
    let params = Value::Object(params);
    Step::parse(way.method, &params).map_err(|e| e.message)?;
    Ok(Request {
        id: None,
        method: way.method.into(),
        params,
    })
}

fn milliseconds(seconds: &Value) -> Result<u64, String> {
    (seconds.as_f64())
        .and_then(|s| Duration::try_from_secs_f64(s).ok())
        .and_then(|d| u64::try_from(d.as_millis()).ok())
        .ok_or_else(|| "timeout must be a number of seconds".into())
}

/// What a call of tool `name` is about, for its row in the chat and the card that asks to allow it: what it does and to
/// what, then the agent's `why`. Never the `why` alone: nice words could hide what is run. Empty before its arguments are
/// written; None for a tool that isn't one of these.
pub fn about(name: &str, args: &Value) -> Option<String> {
    let (_, key, _) = tool(name)?;
    let said = |key: &str| {
        let text = args[key].as_str().map(one_line);
        text.map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
    };
    let Some(word) = said(key) else {
        return Some(String::new());
    };
    // Never what is typed: it may be a password.
    let on = match word.as_str() {
        "find" | "wait" => ["name", "text", "label", "testid", "role", "selector"]
            .iter()
            .find_map(|key| said(key))
            .map(|t| quoted(&t)),
        "open" | "new_tab" => said("url").map(|url| redact::address(&url)),
        "press" => said("key"),
        "device" => said("size"),
        "eval" => said("js"),
        "upload" => {
            let both: Vec<_> = ["ref", "path"].into_iter().filter_map(said).collect();
            (!both.is_empty()).then(|| both.join(" "))
        }
        "dialog" => (args["accept"].as_bool()).map(|yes| if yes { "yes" } else { "no" }.into()),
        "tab" | "network" | RESOLVE => args["n"].as_u64().map(|n| n.to_string()),
        _ => said("ref"),
    };
    let does = on.map_or_else(|| word.clone(), |on| format!("{word} {on}"));
    Some(match said("why").filter(|_| name == DO) {
        Some(why) => format!("{does} · {why}"),
        None => does,
    })
}

#[cfg(test)]
#[path = "tools_tests.rs"]
mod tests;
