//! An agent's mark as its cursor draws it: an SVG of fuxx's own, read into elements that `mark.js` makes one by one. A page
//! may refuse markup given to it as text, and pictures from elsewhere.
//! Must not: take an SVG from anyone but fuxx, or know an agent.

use serde_json::{Map, Value, json};

/// What a mark may be made of: nothing that loads, runs, or is drawn as pixels.
const TAGS: [&str; 9] = [
    "svg",
    "g",
    "defs",
    "path",
    "rect",
    "circle",
    "linearGradient",
    "radialGradient",
    "stop",
];
const ATTRIBUTES: [&str; 23] = [
    "viewBox",
    "id",
    "d",
    "fill",
    "fill-rule",
    "clip-rule",
    "x",
    "y",
    "width",
    "height",
    "cx",
    "cy",
    "r",
    "x1",
    "x2",
    "y1",
    "y2",
    "offset",
    "stop-color",
    "stop-opacity",
    "gradientUnits",
    "gradientTransform",
    "transform",
];
/// The light round a mark that has no colour of its own, and its letters.
const PLAIN: u32 = 0xf1f1f5;

#[derive(Clone, Debug, PartialEq)]
enum Draws {
    /// `[tag, {attribute: value}, [children]]`.
    Svg(Value),
    Letters(String),
}

/// An agent's mark, its colour on a page, and its colour on the cursor's dark ground.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    draws: Draws,
    color: u32,
    light: u32,
}

impl Mark {
    /// `text`'s drawing; the colours are `0xRRGGBB`. None: there is something in it a page shouldn't draw, or it isn't one
    /// whole `<svg>`.
    pub fn svg(text: &str, color: u32, light: u32) -> Option<Self> {
        let draws = Draws::Svg(elements(text)?);
        Some(Self {
            draws,
            color,
            light,
        })
    }

    pub fn letters(text: &str, color: u32) -> Self {
        Self {
            draws: Draws::Letters(text.to_string()),
            color,
            light: PLAIN,
        }
    }

    /// As the page's scripts take it; the colours as CSS has a colour's channels.
    pub fn args(&self) -> Value {
        let (key, draws) = match &self.draws {
            Draws::Svg(svg) => ("svg", svg.clone()),
            Draws::Letters(text) => ("letters", json!(text)),
        };
        json!({ key: draws, "color": channels(self.color), "light": channels(self.light) })
    }
}

/// Nobody's.
impl Default for Mark {
    fn default() -> Self {
        Self::letters("", PLAIN)
    }
}

fn channels(rgb: u32) -> String {
    let [_, r, g, b] = rgb.to_be_bytes();
    format!("{r}, {g}, {b}")
}

/// An element whose end hasn't come.
struct Open<'a> {
    tag: &'a str,
    attributes: Map<String, Value>,
    children: Vec<Value>,
}

impl Open<'_> {
    fn close(self) -> Value {
        json!([self.tag, self.attributes, self.children])
    }
}

fn elements(text: &str) -> Option<Value> {
    let mut rest = text.trim();
    let mut open: Vec<Open<'_>> = Vec::new();
    loop {
        rest = rest.trim_start().strip_prefix('<')?;
        let (inside, after) = rest.split_once('>')?;
        rest = after;
        let done = if let Some(tag) = inside.strip_prefix('/') {
            let last = open.pop()?;
            (last.tag == tag).then(|| last.close())?
        } else {
            let (inside, whole) = match inside.strip_suffix('/') {
                Some(inside) => (inside, true),
                None => (inside, false),
            };
            let one = start(inside, open.is_empty())?;
            if !whole {
                open.push(one);
                continue;
            }
            one.close()
        };
        match open.last_mut() {
            Some(parent) => parent.children.push(done),
            None => return rest.is_empty().then_some(done),
        }
    }
}

/// `path d="…" fill="…"`; the first element is the `<svg>`, and no other is.
fn start(inside: &str, first: bool) -> Option<Open<'_>> {
    let (tag, mut rest) = inside
        .split_once(char::is_whitespace)
        .unwrap_or((inside, ""));
    if !TAGS.contains(&tag) || first != (tag == "svg") {
        return None;
    }
    let mut attributes = Map::new();
    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            break;
        }
        let (name, value) = rest.split_once('=')?;
        let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let (value, after) = value[1..].split_once(quote)?;
        rest = after;
        // `createElementNS` says the namespace.
        if name == "xmlns" {
            continue;
        }
        if !ATTRIBUTES.contains(&name) || !stays(value) {
            return None;
        }
        attributes.insert(name.to_string(), json!(value));
    }
    Some(Open {
        tag,
        attributes,
        children: Vec::new(),
    })
}

/// Whether `value` names nothing outside the drawing.
fn stays(value: &str) -> bool {
    match value.strip_prefix("url(#") {
        Some(id) => id
            .strip_suffix(')')
            .is_some_and(|id| id.chars().all(|c| c.is_ascii_alphanumeric())),
        None => !value.contains("url("),
    }
}

#[cfg(test)]
#[path = "mark_tests.rs"]
mod tests;
