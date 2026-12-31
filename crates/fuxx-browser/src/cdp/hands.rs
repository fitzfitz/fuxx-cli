//! What a page tells of a person's mouse and keys in it, as `hands.js` has it: a Chrome without a window shows no pointer,
//! no list to choose from, and has no clipboard of the Mac's. Must not: draw, or know what is done about it.

use serde::Deserialize;
use serde_json::Value;

use crate::pick::PageRect;

/// The script, for fuxx's world in every frame of a page.
pub fn hands_js() -> &'static str {
    include_str!("hands.js")
}

/// What it says, one at a time.
#[derive(Clone, Debug, PartialEq)]
pub enum Told {
    /// The pointer's shape over what is under it, by CSS's name (`text`).
    Pointer(String),
    /// Where the field that is written in is, or the place in it; none when no field has the keyboard.
    Field(Option<PageRect>),
    Choices(Choices),
}

/// A list (`<select>`) a person wants to open.
#[derive(Clone, Debug, PartialEq)]
pub struct Choices {
    /// The closed list.
    pub at: PageRect,
    pub options: Vec<Choice>,
    pub chosen: Option<usize>,
    /// The world of its frame, which is told what is chosen (`fuxxChooses`).
    pub world: u64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Choice {
    pub label: String,
    /// The group it is in, if any.
    pub group: Option<String>,
    pub on: bool,
}

#[derive(Deserialize)]
struct List {
    at: [f64; 4],
    options: Vec<Choice>,
    chosen: i64,
}

/// `words`, which `world` said; none when they aren't the script's.
pub fn told(words: &str, world: u64) -> Option<Told> {
    let mut said: Value = serde_json::from_str(words).ok()?;
    let (what, how) = said.as_object_mut()?.iter_mut().next()?;
    let how = how.take();
    match what.as_str() {
        "pointer" => Some(Told::Pointer(how.as_str()?.to_string())),
        "field" => {
            let at: Option<[f64; 4]> = serde_json::from_value(how).ok()?;
            Some(Told::Field(at.map(rect)))
        }
        "choices" => {
            let list: List = serde_json::from_value(how).ok()?;
            let chosen = usize::try_from(list.chosen).ok();
            Some(Told::Choices(Choices {
                at: rect(list.at),
                chosen: chosen.filter(|c| *c < list.options.len()),
                options: list.options,
                world,
            }))
        }
        _ => None,
    }
}

fn rect([x, y, width, height]: [f64; 4]) -> PageRect {
    PageRect {
        x,
        y,
        width,
        height,
    }
}

#[cfg(test)]
#[path = "hands_tests.rs"]
mod tests;
