//! A part of a page someone picked (Browser 1): an element, or a box drawn over the page and the elements in it.
//! `redact` keeps secrets out of what an agent is told of it. The picker itself runs in the page, in fuxx's world:
//! `guard.js` before the page's scripts; `stage.js`, with the picker (`overlay.js`), the kept comments' markers
//! (`markers.js`) and their card (`card.js`) on it, once something is picked or kept. They say what the person did, which
//! `parse` reads.
//! Must not: reach a page (the tab runs the scripts), or word anything for an agent (`crate::message`).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::scripts::{NAMES_JS, ROOT_JS};
use fuxx_base::text::{cut, one_line};

mod card;
pub mod redact;

pub use card::{Card, Does};

/// The script every page starts with, in fuxx's world: it hears the mouse and the keyboard before the page does, and does
/// nothing with them until something is being picked.
pub fn guard_js() -> &'static str {
    include_str!("guard.js")
}

/// The layer over a page (`stage.js` says of what), made when there is none yet; the start of a function's body.
fn layer_js() -> String {
    [
        "if (!globalThis.fuxxLayer) {",
        NAMES_JS,
        ROOT_JS,
        include_str!("context.js"),
        include_str!("stage.js"),
        include_str!("overlay.js"),
        include_str!("markers.js"),
        include_str!("card.js"),
        include_str!("layer.js"),
        "}",
    ]
    .join("\n")
}

/// The picker: a function's body whose one parameter is `look` (`Look::args`).
pub fn start_js() -> String {
    layer_js() + "\nglobalThis.fuxxLayer.pick(look);"
}

/// The comments the page has now: a function's body whose parameters are `look`, `kept` (`Comment`s as `markers.js` has
/// them), `page` (whose they are, `crate::comments::page_key`) and `close` (the card, by its id, that is done with, or
/// null).
pub fn kept_js() -> String {
    layer_js() + "\nglobalThis.fuxxLayer.kept(look, kept, page, close);"
}

/// Takes all of the layer off the page: a function's body.
pub fn end_js() -> &'static str {
    "if (globalThis.fuxxLayer) globalThis.fuxxLayer.end();"
}

/// Ends the picking, if any: a function's body.
pub fn stop_js() -> &'static str {
    "if (globalThis.fuxxLayer) globalThis.fuxxLayer.stop();"
}

/// A changed `Look`, while the page has the layer: a function's body whose one parameter is `look`.
pub fn told_js() -> &'static str {
    "if (globalThis.fuxxLayer) globalThis.fuxxLayer.told(look);"
}

/// Says beside the picked element's name where it is in your code: a function's body whose one parameter is `where`.
pub fn where_js() -> &'static str {
    "if (globalThis.fuxxLayer) globalThis.fuxxLayer.where(where);"
}

/// Says in a card, if it is still open, why it wasn't done: a function's body whose parameters are `card` (its id) and
/// `why`.
pub fn says_js() -> &'static str {
    "if (globalThis.fuxxLayer) globalThis.fuxxLayer.says(card, why);"
}

/// Before a picture of the page (`true`), and after it: nothing of fuxx's is in one, an agent's cursor neither, nor what
/// says that it thinks (`crate::drive::{Cursor, Held}`). A whole script.
pub fn hide_js(hides: bool) -> String {
    format!(
        "for (const over of [globalThis.fuxxLayer, globalThis.fuxxCursor, globalThis.fuxxHold]) if (over) over.hide({hides})"
    )
}

/// What the picker says when its page is left, for an engine that doesn't let it.
pub fn left() -> Value {
    json!({ "kind": "stopped" })
}

/// How the picker looks in the page.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Look {
    /// The Ask button's words.
    pub ask: String,
    /// The agent tabs a comment can go to, by id and name, and the one it goes to unless you choose another (none: a new
    /// one).
    pub agents: Vec<(u64, String)>,
    pub to: Option<u64>,
    pub colors: Colors,
}

/// fuxx's theme for it, each as CSS has a colour's channels (`137, 180, 250`).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct Colors {
    pub accent: String,
    pub on_accent: String,
    pub panel: String,
    pub hover: String,
    pub border: String,
    pub text: String,
    pub dim: String,
}

impl Look {
    /// The arguments of `start_js` and `told_js`.
    pub fn args(&self) -> Map<String, Value> {
        Map::from_iter([("look".to_string(), json!(self))])
    }
}

/// What the picker says.
#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    /// This is picked now (instead of what was).
    Selected(Picked),
    /// Nothing is picked now; the picking goes on.
    Cleared,
    /// The picking ended in the page: Esc with nothing picked, or the page is going.
    Stopped,
    /// Ask was pressed, or Comment, with this picked.
    Ask(Picked),
    Comment(Picked),
    /// Something was done in a comment's card.
    Card(Card),
    /// The person clicked or typed in a page that is kept for an agent (`crate::drive::Held`).
    Locked,
}

/// Texts are cut to these many characters: what a page says has no other limit.
const MAX_LINE: usize = 1000;
const MAX_URL: usize = 8000;
const MAX_HTML: usize = 32_000;
/// A box lists this many elements, and an element this many styles.
const MAX_INSIDE: usize = 8;
const MAX_STYLES: usize = 24;

/// What the page's picker said, if it is something it says.
pub fn parse(said: &Value) -> Option<Said> {
    let pick = || picked(said.get("pick")?);
    match said.get("kind")?.as_str()? {
        "selected" => pick().map(Said::Selected),
        "cleared" => Some(Said::Cleared),
        "stopped" => Some(Said::Stopped),
        "ask" => pick().map(Said::Ask),
        "comment" => pick().map(Said::Comment),
        "card" => card::parse(said).map(Said::Card),
        "locked" => Some(Said::Locked),
        _ => None,
    }
}

fn picked(pick: &Value) -> Option<Picked> {
    #[derive(Deserialize)]
    struct Area {
        rect: PageRect,
        inside: Vec<Element>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "lowercase")]
    enum Raw {
        Element(Box<Element>),
        Area(Area),
    }
    #[derive(Deserialize)]
    struct Pick {
        url: String,
        title: String,
        window: (f64, f64),
        #[serde(default)]
        scroll: (f64, f64),
        #[serde(flatten)]
        target: Raw,
    }
    let pick = Pick::deserialize(pick).ok()?;
    let target = match pick.target {
        Raw::Element(element) => Target::Element(Box::new(kept(*element)?)),
        Raw::Area(Area { rect, inside }) => Target::Area {
            rect: drawn(rect)?,
            inside: inside
                .into_iter()
                .take(MAX_INSIDE)
                .map(kept)
                .collect::<Option<_>>()?,
        },
    };
    Some(Picked {
        url: cut(&pick.url, MAX_URL),
        title: cut(&pick.title, MAX_LINE),
        window: pick.window,
        scroll: pick.scroll,
        target,
    })
}

/// `element` within its limits; none when it can't be found again, or has no place.
fn kept(element: Element) -> Option<Element> {
    let line = |text: &str| cut(text, MAX_LINE);
    (!element.selector.is_empty()).then_some(())?;
    Some(Element {
        selector: line(&element.selector),
        tag: line(&element.tag),
        role: line(&element.role),
        name: line(&element.name),
        text: line(&element.text),
        html: cut(&element.html, MAX_HTML),
        styles: element
            .styles
            .iter()
            .take(MAX_STYLES)
            .map(|(name, value)| (line(name), line(value)))
            .collect(),
        rect: drawn(element.rect)?,
        source: None,
    })
}

/// `rect`, if it is one: finite, and not inside out.
fn drawn(rect: PageRect) -> Option<PageRect> {
    let sides = [rect.x, rect.y, rect.width, rect.height];
    let holds = sides.iter().all(|n| n.is_finite()) && rect.width >= 0.0 && rect.height >= 0.0;
    holds.then_some(rect)
}

/// A rectangle in a page's window, in CSS pixels from the window's top left.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PageRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl PageRect {
    /// This part of a page as a part of its view, `width` by `height` large, at `zoom`: whole units, cut to the view; none
    /// when nothing of it is on screen.
    pub fn on_screen(self, zoom: f64, width: f64, height: f64) -> Option<PageRect> {
        let edge = |at: f64, most: f64| at.clamp(0.0, most);
        let left = edge((self.x * zoom).floor(), width);
        let top = edge((self.y * zoom).floor(), height);
        let right = edge(((self.x + self.width) * zoom).ceil(), width);
        let bottom = edge(((self.y + self.height) * zoom).ceil(), height);
        (right > left && bottom > top).then_some(PageRect {
            x: left,
            y: top,
            width: right - left,
            height: bottom - top,
        })
    }
}

/// What was picked, and on which page.
#[derive(Clone, Debug, PartialEq)]
pub struct Picked {
    pub url: String,
    pub title: String,
    /// The page's window, in CSS pixels.
    pub window: (f64, f64),
    /// How far the page is scrolled.
    pub scroll: (f64, f64),
    pub target: Target,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Element(Box<Element>),
    /// A box, and the main elements inside it.
    Area {
        rect: PageRect,
        inside: Vec<Element>,
    },
}

impl Picked {
    /// Where its elements are in your code, in their order, as far as it was found.
    pub fn set_sources(&mut self, sources: Vec<Option<Source>>) {
        for (element, source) in self.target.elements_mut().iter_mut().zip(sources) {
            element.source = source;
        }
    }
}

impl Target {
    /// What its picture is of: a box as you drew it, an element with a little around it.
    pub fn pictured(&self) -> PageRect {
        const AROUND: f64 = 8.0;
        match self {
            Target::Element(element) => PageRect {
                x: element.rect.x - AROUND,
                y: element.rect.y - AROUND,
                width: element.rect.width + 2.0 * AROUND,
                height: element.rect.height + 2.0 * AROUND,
            },
            Target::Area { rect, .. } => *rect,
        }
    }

    /// The elements it is about.
    pub fn elements_mut(&mut self) -> &mut [Element] {
        match self {
            Target::Element(element) => std::slice::from_mut(element),
            Target::Area { inside, .. } => inside,
        }
    }
}

/// An element as the page describes it. All of it is the page's word.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Element {
    /// A CSS selector that finds it again.
    pub selector: String,
    /// Its tag (`button`).
    pub tag: String,
    /// Its accessible role and name; empty when it has none.
    pub role: String,
    pub name: String,
    pub text: String,
    /// Its outer HTML, as the page has it: `redact::html` before anyone reads it.
    pub html: String,
    /// A few computed styles, by name.
    pub styles: Vec<(String, String)>,
    pub rect: PageRect,
    /// Where it is in your code, once found.
    #[serde(skip)]
    pub source: Option<Source>,
}

/// Where an element is written.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Source {
    /// The component that renders it.
    pub component: Option<String>,
    /// The file, from the workspace's folder.
    pub file: Option<PathBuf>,
    pub line: Option<u32>,
}

impl Source {
    /// In a few words: `Card.tsx:8`, else the component.
    pub fn short(&self) -> String {
        let file = self.file.as_ref().and_then(|file| file.file_name());
        let words = match (file, self.line) {
            (Some(file), Some(line)) => format!("{}:{line}", file.to_string_lossy()),
            (Some(file), None) => file.to_string_lossy().into_owned(),
            (None, _) => self.component.clone().unwrap_or_default(),
        };
        cut(&one_line(&words), MAX_SHORT)
    }
}

/// `Source::short` is cut to this many characters.
const MAX_SHORT: usize = 48;

#[cfg(test)]
#[path = "pick_tests.rs"]
mod tests;
