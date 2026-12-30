//! Comments on a page (Browser 1): kept under their page, each with its number, until they are sent; and the message they
//! are sent as. Must not: outlive the browser tab that has them, or send anything.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::message::PagePart;
use crate::pick::redact::address;
use crate::pick::{PageRect, Picked, Target};

/// A page keeps this many.
pub const MOST: usize = 20;

/// What you want done about it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Intent {
    #[default]
    Fix,
    Change,
    Question,
    Approve,
}

impl Intent {
    pub fn word(self) -> &'static str {
        match self {
            Intent::Fix => "Fix",
            Intent::Change => "Change",
            Intent::Question => "Question",
            Intent::Approve => "Approve",
        }
    }

    /// Whether `words` say enough with it: an approval says all by itself.
    pub fn stands_with(self, words: &str) -> bool {
        self == Intent::Approve || !words.trim().is_empty()
    }
}

/// What a comment is on, to find it again in the page.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    /// The element a selector finds.
    At(String),
    /// A box, from the page's top left.
    Area(PageRect),
}

impl Place {
    pub fn of(picked: &Picked) -> Place {
        match &picked.target {
            Target::Element(element) => Place::At(element.selector.clone()),
            Target::Area { rect, .. } => Place::Area(PageRect {
                x: rect.x + picked.scroll.0,
                y: rect.y + picked.scroll.1,
                ..*rect
            }),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Comment {
    pub number: u32,
    pub intent: Intent,
    pub words: String,
    pub part: PagePart,
    pub place: Place,
}

/// The page has `MOST` already.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Full;

impl std::fmt::Display for Full {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{MOST} comments is the most a page keeps")
    }
}

impl std::error::Error for Full {}

#[derive(Default)]
struct OnPage {
    /// The highest number given: none is given twice.
    last: u32,
    kept: Vec<Comment>,
}

/// The comments kept, by page (`page_key`), oldest first.
#[derive(Default)]
pub struct Comments(HashMap<String, OnPage>);

impl Comments {
    pub fn on(&self, page: &str) -> &[Comment] {
        self.0.get(page).map_or(&[], |on| &on.kept)
    }

    /// Keep one more; its number.
    pub fn add(
        &mut self,
        page: &str,
        intent: Intent,
        words: String,
        part: PagePart,
        place: Place,
    ) -> Result<u32, Full> {
        let on = self.0.entry(page.to_string()).or_default();
        if on.kept.len() >= MOST {
            return Err(Full);
        }
        on.last += 1;
        on.kept.push(Comment {
            number: on.last,
            intent,
            words,
            part,
            place,
        });
        Ok(on.last)
    }

    /// Whether there was one to change.
    pub fn edit(&mut self, page: &str, number: u32, intent: Intent, words: String) -> bool {
        let kept = self.0.get_mut(page).map(|on| on.kept.iter_mut());
        let Some(comment) = kept.into_iter().flatten().find(|c| c.number == number) else {
            return false;
        };
        (comment.intent, comment.words) = (intent, words);
        true
    }

    /// Whether there was one to remove.
    pub fn remove(&mut self, page: &str, number: u32) -> bool {
        let Some(on) = self.0.get_mut(page) else {
            return false;
        };
        let before = on.kept.len();
        on.kept.retain(|c| c.number != number);
        on.kept.len() != before
    }
}

/// The page `url` is, whatever place in it is shown: without its `#part`, unless that is a route of the page's own. A page
/// on disk is its file, whatever its `?v=2`.
pub fn page_key(url: &str) -> String {
    let (mut page, part) = url.split_once('#').unwrap_or((url, ""));
    if crate::address::is_local_page(url) {
        page = page.split('?').next().unwrap_or(page);
    }
    match part.starts_with(['/', '!']) {
        true => format!("{page}#{part}"),
        false => page.to_string(),
    }
}

/// What you want done, and your words.
fn said(intent: Intent, words: &str) -> String {
    match words.trim() {
        "" => intent.word().to_string(),
        words => format!("{}: {words}", intent.word()),
    }
}

/// What is sent for `comments`: your words, and the part of the page each is on. Several are numbered, and each part and
/// its picture carry their comment's number.
pub fn message(comments: &[&Comment]) -> (String, Vec<PagePart>) {
    if let [only] = comments {
        return (said(only.intent, &only.words), vec![only.part.clone()]);
    }
    let numbered = || (1..).zip(comments);
    // A second line of yours stays under its number.
    let lines: Vec<String> = numbered()
        .map(|(n, c)| format!("{n}. {}", said(c.intent, &c.words).replace('\n', "\n   ")))
        .collect();
    let parts = numbered().map(|(n, c)| PagePart {
        label: format!("{n} · {}", c.part.label),
        text: format!("Comment {n} is on this.\n{}", c.part.text),
        png: c.part.png.clone(),
    });
    (lines.join("\n"), parts.collect())
}

/// A comment as an agent reads it (`browser.comments`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Listed {
    pub number: u32,
    pub intent: Intent,
    pub words: String,
    pub page: String,
    /// What it is on, as the page has it.
    pub text: String,
}

impl Listed {
    pub fn of(comment: &Comment, page: &str) -> Listed {
        Listed {
            number: comment.number,
            intent: comment.intent,
            words: comment.words.clone(),
            page: address(page),
            text: comment.part.text.clone(),
        }
    }
}

/// `comments` as `fuxx browser comments` prints them.
pub fn render_list(comments: &[Listed]) -> String {
    if comments.is_empty() {
        return "no comments on this page".to_string();
    }
    let lines = comments.iter().map(|c| {
        let said = said(c.intent, &c.words);
        format!("{}. {said}\n{}", c.number, c.text).replace('\n', "\n   ")
    });
    lines.collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
#[path = "comments_tests.rs"]
mod tests;
