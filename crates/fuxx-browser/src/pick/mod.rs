//! A part of a page someone picked (Browser 1): an element, or a box drawn over the page and the elements in it.
//! `redact` keeps secrets out of what an agent is told of it.
//! Must not: reach a page (the tab runs the scripts), or word anything for an agent (`crate::message`).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub mod redact;

/// A rectangle in a page's window, in CSS pixels from the window's top left.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PageRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// What was picked, and on which page.
#[derive(Clone, Debug, PartialEq)]
pub struct Picked {
    pub url: String,
    pub title: String,
    /// The page's window, in CSS pixels.
    pub window: (f64, f64),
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

impl Target {
    /// Where it is in the page's window.
    pub fn rect(&self) -> PageRect {
        match self {
            Target::Element(element) => element.rect,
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
