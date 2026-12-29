//! M10c: how JavaScript is run in a browser page so that it always answers (an agent's own `eval`, and the bodies fuxx
//! runs), and the page outline as an agent reads it. What an agent does in a page is `crate::drive`'s.
//! No GPUI, no WebKit: plain strings and a renderer.

use fuxx_base::text::{cut, one_line};
use serde::{Deserialize, Serialize};

use crate::pick::redact;

/// The outline shows at most this many nodes (its script stops there too).
const MAX_NODES: usize = 1000;
/// A name, text block or value is cut to this many characters.
const MAX_TEXT: usize = 200;

/// Functions a script of fuxx's can start with: what an element's role, name, text and value are to a person. `SKIP`,
/// `CONTROLS`, `LANDMARKS`, `styleOf`, `clip`, `gone`, `shown`, `isBlock`, `isField`, `textOf`, `roleOf`, `nameOf` and so
/// on, for the outline (`crate::drive`) and for the picker (`crate::pick`).
pub(crate) const NAMES_JS: &str = include_str!("names.js");

/// And the ones that put something of fuxx's over a page: `closedRoot` and `onTop`.
pub(crate) const ROOT_JS: &str = include_str!("root.js");

/// What `drive::outline` answers with.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub url: String,
    pub title: String,
    pub nodes: Vec<Node>,
}

/// One line of the outline: a heading, a landmark, a block of text, an image or a control.
/// Only controls have a ref; only headings have a level.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub role: String,
    #[serde(default)]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r#ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u8>,
}

/// The document-start user script that makes `window.open(url)` load `url` in the same window
/// (only `http`/`https`; `window.open()` and `about:blank` stay put and hand back the window).
pub fn window_open_shim() -> &'static str {
    WINDOW_OPEN_SHIM
}

/// To run in the page's world before an agent's code is tried as an expression: that it doesn't parse is told the page as a
/// mistake of its own, which the page's recorder then leaves out (`drive/recorder.js`) until some of the code has run.
pub fn eval_tries_js() -> String {
    format!("({RECORDER} || {{}}).trying = true")
}

const RECORDER: &str = "window[Symbol.for('fuxx.recorder')]";
const TRIED: &str = "(window[Symbol.for('fuxx.recorder')] || {}).trying = false";

/// Run `code` as one JavaScript expression and answer with the text `{"ok": <its value>}`
/// (`undefined` as `null`) or `{"error": "<what it threw>"}`, so a thrown exception is an
/// answer, not a silence. Trailing semicolons are dropped. The code is the script's own text
/// here (it is code to run, not data), which is what lets it run on pages whose
/// Content-Security-Policy forbids `eval`; statements don't parse this way, so the whole
/// script fails and the caller tries `eval_statements_js`.
pub fn eval_expression_js(code: &str) -> String {
    let code = code.trim_end_matches(|c: char| c == ';' || c.is_whitespace());
    format!("({TRIED}, {ANSWER_FN})(() => (\n{code}\n))")
}

/// `eval_expression_js` for statements (as typed into a console; the value is the last
/// statement's): the code goes in as a JSON literal and runs through an indirect `eval`, which
/// a page may forbid.
pub fn eval_statements_js(code: &str) -> String {
    format!("({TRIED}, {ANSWER_FN})(() => (0, eval)({}))", literal(code))
}

/// The body of an async function that takes one argument, `fuxxArgs` (a JSON object as text), and runs `body` with
/// `names` (that object's keys) as its variables; it answers as `eval_expression_js` does, once `body` is done.
/// `body` and `names` are fuxx's own, never a page's or an agent's text.
pub fn call_js<'a>(body: &str, names: impl IntoIterator<Item = &'a str>) -> String {
    let names = names.into_iter().collect::<Vec<_>>().join(", ");
    format!(
        "let run;\ntry {{\n  const value = await (async ({{ {names} }}) => {{\n{body}\n  }})(JSON.parse(fuxxArgs));\n  \
         run = () => value;\n}} catch (e) {{\n  run = () => {{ throw e; }};\n}}\nreturn ({ANSWER_FN})(run);"
    )
}

/// The snapshot as text for an agent: a `title:` and a `url:` line, then one line per node.
/// Controls read `[eN] role "name" = "value"`, headings `heading "name" [level=N]`; a heading
/// is indented by its level and the nodes under it one step further. Every line is one line
/// (line breaks in names become spaces) and each text but the URL is cut to 200 characters; past 1,000
/// nodes a last line says how many were left out.
pub fn render_outline(s: &Snapshot) -> String {
    let mut lines = vec![
        format!("title: {}", clipped(&s.title)),
        format!("url: {}", redact::address(&one_line(&s.url))),
    ];
    let mut depth = 0;
    for node in s.nodes.iter().take(MAX_NODES) {
        let level = heading_level(node);
        if let Some(level) = level {
            depth = level;
        }
        let indent = level.map_or(depth, |l| l - 1);
        lines.push("  ".repeat(indent) + &node_line(node));
    }
    if s.nodes.len() > MAX_NODES {
        lines.push(format!("… {} more not shown", s.nodes.len() - MAX_NODES));
    }
    lines.join("\n")
}

/// A heading's level.
fn heading_level(node: &Node) -> Option<usize> {
    (clipped(&node.role) == "heading").then(|| node.level.unwrap_or(2).clamp(1, 6) as usize)
}

/// One node as `render_outline` has it, without its indent.
pub fn node_line(node: &Node) -> String {
    let mut line = String::new();
    if let Some(r) = &node.r#ref {
        line.push_str(&format!("[{}] ", clipped(r)));
    }
    line.push_str(&clipped(&node.role));
    if !node.name.is_empty() {
        line.push_str(&format!(" {}", quoted(&node.name)));
    }
    if let Some(level) = heading_level(node) {
        line.push_str(&format!(" [level={level}]"));
    }
    if let Some(value) = &node.value {
        line.push_str(&format!(" = {}", quoted(value)));
    }
    line
}

/// `text` on one line, cut to `MAX_TEXT` characters (the last one an ellipsis).
pub(crate) fn clipped(text: &str) -> String {
    cut(&one_line(text), MAX_TEXT)
}

/// `text` clipped, in double quotes, with `"` and `\` escaped.
pub(crate) fn quoted(text: &str) -> String {
    let escaped = clipped(text).replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{escaped}\"")
}

/// A JSON literal for `value`: the only way agent text gets into a script. Line and paragraph
/// separators (valid in JSON, line ends in JavaScript before ES2019) are escaped too.
fn literal<T: Serialize + ?Sized>(value: &T) -> String {
    serde_json::to_string(value)
        .expect("strings and nulls always serialize")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

/// Answers for the eval scripts: `run`'s value or what it threw, as JSON text that always parses
/// (a lone surrogate, which `JSON.stringify` writes as a `\udXXX` escape JSON parsers refuse,
/// becomes U+FFFD).
const ANSWER_FN: &str = r#"(run) => {
  let answer;
  try {
    const value = run();
    answer = JSON.stringify({ ok: value === undefined ? null : value });
  } catch (e) {
    let message;
    try { message = String(e); } catch (_) { message = 'an exception that has no text'; }
    answer = JSON.stringify({ error: message });
  }
  answer = answer.replace(/\\\\|\\ud[89a-f][0-9a-f]{2}/g, (m) => m === '\\\\' ? m : '\\ufffd');
  return typeof answer.toWellFormed === 'function' ? answer.toWellFormed()
    : answer.replace(/[\uD800-\uDBFF][\uDC00-\uDFFF]|[\uD800-\uDFFF]/g,
      (c) => c.length === 2 ? c : '\uFFFD');
}"#;

const WINDOW_OPEN_SHIM: &str = r#"(() => {
  window.open = function (url) {
    const text = url === undefined || url === null ? '' : String(url);
    if (text === '' || text === 'about:blank') return window;
    let target;
    try { target = new URL(text, location.href); } catch (_) { return null; }
    if (target.protocol !== 'http:' && target.protocol !== 'https:') return null;
    location.assign(target.href);
    return window;
  };
})()"#;

#[cfg(test)]
#[path = "scripts_tests.rs"]
mod tests;
