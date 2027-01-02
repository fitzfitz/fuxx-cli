//! An agent's hands in a page (Browser 2): the outline it reads, the parts it looks for, what it does to one, and what the
//! page has said and asked for since. `page.js`, `acts.js`, `cursor.js` and `hold.js` run in fuxx's own world in the page, where
//! nothing of the page's reaches: a ref is known only there. `recorder.js` runs in the page's world from its first line; `recorded` reads
//! back what it kept, which is the page's word.
//! Must not: reach a page (whoever has one runs a `Script`), or decide who may act.

use std::fmt;
use std::str::FromStr;

use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::scripts::{NAMES_JS, ROOT_JS};

mod caused;
mod cursor;
mod driver;
mod exchange;
mod hold;
mod mark;
mod recorded;
mod upload;

pub use caused::{Caused, PAGES_WORDS, Seen, caused};
pub use cursor::{Cursor, GLIDE, cursor_gone_js, cursor_leaves_js, typed};
pub use driver::{Doing, Driver, Hold, May, Shows, Who};
pub use exchange::{Exchange, Header, Part};
pub use hold::{Held, free_js};
pub use mark::Mark;
pub use recorded::{Line, Recorded, Request};
pub use upload::Upload;

/// A function's body, and its arguments by name: a page's or an agent's text is only ever one of these.
#[derive(Clone, Debug, PartialEq)]
pub struct Script {
    pub body: String,
    pub args: Map<String, Value>,
}

/// What an element of a page is called until it leaves the page: `e12`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize)]
pub struct Ref(String);

/// The most digits a ref has.
const REF_DIGITS: usize = 9;

impl FromStr for Ref {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        let digits = text.strip_prefix('e').unwrap_or_default();
        if (1..=REF_DIGITS).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit()) {
            Ok(Self(text.to_string()))
        } else {
            Err("a ref is e and a number, as in e12 (take a snapshot to see them)".to_string())
        }
    }
}

impl fmt::Display for Ref {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// What an agent does to a page.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Click(Ref),
    /// Put the text into a field, in place of what is there; or pick that option of a list.
    Fill(Ref, String),
    /// A key, in whatever has the page's focus: `Enter`, `Tab`, `Escape`, `Backspace`, an arrow key or one character.
    Press(String),
    /// The mouse over it, until the next act.
    Hover(Ref),
    Scroll(Scroll),
    /// The option of a list with this value or label.
    Select(Ref, String),
    /// A box, switch or radio button on, or off.
    Check(Ref, bool),
    Upload(Ref, Upload),
    Drag {
        from: Ref,
        to: Ref,
    },
}

/// Where to scroll.
#[derive(Clone, Debug, PartialEq)]
pub enum Scroll {
    /// Until this is in the middle.
    To(Ref),
    /// So many times what is in sight, down (or up, below 0): of the part that scrolls round `on`, or of the page.
    By { on: Option<Ref>, pages: f64 },
}

/// What to look for. Text, labels and names match in part, whatever their case.
#[derive(Clone, Debug, PartialEq)]
pub enum Find {
    Role { role: String, name: Option<String> },
    Text(String),
    Label(String),
    TestId(String),
}

/// Describe the page and give each control in it a ref; answers a `scripts::Snapshot`.
///
/// Walks the DOM in document order, skipping `display:none` and `aria-hidden="true"` subtrees and `<script>`, `<style>`,
/// `<noscript>`, `<template>`, `<svg>`. An element is listed only when it is visible (not `visibility:hidden`, not
/// zero-sized). Controls are links, buttons, fields, `select`s, elements with a control `role`, `[onclick]` and
/// `[contenteditable]`; each keeps its ref while it is in the page. Names: `aria-label`, `aria-labelledby`, a `<label>`, a
/// placeholder, `alt`, the element's text, `title` (80 characters; a heading's 200). Field values come along (a password as
/// `•••`, a checkbox as `checked`/`unchecked`). Text blocks are block-level elements outside controls and headings, with the
/// text of their inline content (200 characters). Same-origin frames and shadow roots are not entered.
pub fn outline() -> Script {
    script("return globalThis.fuxxDrive.outline();", json!({}))
}

/// The page now: `{page, snapshot}`, `page` naming the document and `snapshot` as `outline` answers it. An act's watching
/// ends with it.
pub fn see() -> Script {
    script("return globalThis.fuxxDrive.see();", json!({}))
}

/// Since an act: `{page, quiet}`, `quiet` the milliseconds since anything in the page last changed.
pub fn still() -> Script {
    script("return globalThis.fuxxDrive.still();", json!({}))
}

/// The elements in sight that are what `by` says, 50 at most; answers a list of `scripts::Node`, each with a ref.
pub fn find(by: &Find) -> Script {
    let (by, what, name) = match by {
        Find::Role { role, name } => ("role", role, name.as_ref()),
        Find::Text(text) => ("text", text, None),
        Find::Label(text) => ("label", text, None),
        Find::TestId(id) => ("testid", id, None),
    };
    script(
        "return globalThis.fuxxDrive.find(by, what, name);",
        json!({ "by": by, "what": what, "name": name }),
    )
}

/// Do `act`; answers `{ok: true}` or `{error}`: `unknown ref <r>` for an element that is gone or never was, else why the
/// page or the element doesn't take it.
pub fn act(act: &Act) -> Script {
    let (name, what) = match act {
        Act::Click(r) => ("click", json!({ "ref": r })),
        Act::Fill(r, text) => ("fill", json!({ "ref": r, "text": text })),
        Act::Press(key) => ("press", json!({ "key": key })),
        Act::Hover(r) => ("hover", json!({ "ref": r })),
        Act::Scroll(Scroll::To(r)) => ("scroll", json!({ "ref": r, "pages": null })),
        Act::Scroll(Scroll::By { on, pages }) => ("scroll", json!({ "ref": on, "pages": pages })),
        Act::Select(r, text) => ("select", json!({ "ref": r, "text": text })),
        Act::Check(r, on) => ("check", json!({ "ref": r, "on": on })),
        Act::Upload(r, Upload { name, mime, base64 }) => (
            "upload",
            json!({ "ref": r, "name": name, "mime": mime, "base64": base64 }),
        ),
        Act::Drag { from, to } => ("drag", json!({ "ref": from, "to": to })),
    };
    script(
        "return await globalThis.fuxxDrive.act(act, what);",
        json!({ "act": name, "what": what }),
    )
}

/// The page's visible text (`document.body.innerText`), at most 100,000 characters.
pub fn read() -> Script {
    Script {
        body: "const text = document.body ? document.body.innerText.slice(0, 100000) : '';\n\
               return typeof text.toWellFormed === 'function' ? text.toWellFormed() : text;"
            .to_string(),
        args: Map::new(),
    }
}

/// `true` once the page shows `text` (in its visible text) and has an element matching `selector`; a missing condition
/// holds. An invalid selector throws, so the caller gets the page's error at once instead of waiting out the time limit.
pub fn shows(text: Option<&str>, selector: Option<&str>) -> Script {
    Script {
        body: "if (selector !== null && document.querySelector(selector) === null) return false;\n\
               return text === null || Boolean(document.body && document.body.innerText.includes(text));"
            .to_string(),
        args: object(json!({ "text": text, "selector": selector })),
    }
}

/// Put into every page before its own scripts, in the page's world: keeps the last 200 lines of its console and the last 200
/// requests its scripts made, each text cut to 500 characters.
pub fn recorder_js() -> &'static str {
    include_str!("recorder.js")
}

/// What the recorder has kept since number `after`, for the page's world; `Recorded::read` reads the answer. The numbers go
/// up from one page to the next.
pub fn recorded(after: u64) -> Script {
    Script {
        body:
            "const read = window[Symbol.for('fuxx.recorder')];\nreturn read ? read(after) : null;"
                .to_string(),
        args: object(json!({ "after": after })),
    }
}

/// `run`, once the page has fuxx's functions (`globalThis.fuxxDrive`, made the first time and kept while the page is there).
fn script(run: &str, args: Value) -> Script {
    let body = [
        "if (!globalThis.fuxxDrive) {",
        NAMES_JS,
        ROOT_JS,
        include_str!("page.js"),
        include_str!("acts.js"),
        include_str!("mark.js"),
        include_str!("cursor.js"),
        include_str!("hold.js"),
        "globalThis.fuxxDrive = { outline, find, act, see, still, point, rest, hold };",
        "}",
        run,
    ]
    .join("\n");
    Script {
        body,
        args: object(args),
    }
}

fn object(args: Value) -> Map<String, Value> {
    match args {
        Value::Object(args) => args,
        _ => Map::new(),
    }
}

#[cfg(test)]
#[path = "drive_tests.rs"]
mod tests;
