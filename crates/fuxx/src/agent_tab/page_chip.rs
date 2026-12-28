//! A part of a page asked about (Browser 1): the chip it is in the box, what is sent for it, and its picture, made ready
//! for the agent it goes to. Must not: word what the page says; `fuxx_browser::message` has done that.

use std::path::{Path, PathBuf};

use super::{AgentTab, Attachment, marker, picture, write_pasted};
use fuxx_agent::providers::{Picture, Provider};
use fuxx_browser::message::PagePart;

/// A page's part as it waits in the box and is sent.
#[derive(Clone, Debug, PartialEq)]
pub struct PageChip {
    /// What it is and on which page: `SignInButton · localhost:5173`.
    pub label: String,
    pub text: String,
    pub picture: Option<Picture>,
    /// Where the picture is, for an agent that is told a path.
    pub path: Option<PathBuf>,
}

impl PageChip {
    /// `part` for the agent `provider`: its picture left out when it is too big for it, with the notice that says so.
    /// Encodes the picture, and writes it into `dir` for an agent that is told a path: call it off the UI thread.
    pub fn make(part: PagePart, provider: &dyn Provider, dir: &Path) -> (PageChip, Option<String>) {
        let PagePart { label, text, png } = part;
        let mut chip = PageChip {
            label,
            text,
            picture: None,
            path: None,
        };
        let Some(png) = png else {
            return (chip, None);
        };
        let agent = provider.info().label;
        let made = picture(&chip.label, "image/png", png, provider.image_limit(), agent);
        let made = match made {
            Ok(made) => made,
            Err(note) => return (chip, Some(note)),
        };
        if !provider.sends_images() {
            match write_pasted(dir, &made, "png") {
                Ok(path) => chip.path = Some(path),
                Err(e) => {
                    let note = format!("Couldn't attach the picture of {}: {e}", chip.label);
                    return (chip, Some(note));
                }
            }
        }
        chip.picture = Some(made);
        (chip, None)
    }

    /// What is sent for it: its text, then which picture is of it (named in the message, or where it is).
    pub(super) fn wire(&self, images_inline: bool) -> String {
        let shot = match (&self.picture, &self.path) {
            (Some(_), _) if images_inline => marker(&self.label),
            (_, Some(path)) => path.display().to_string(),
            _ => return self.text.clone(),
        };
        format!("{}\nScreenshot: {shot}", self.text)
    }

    /// The label no picture in `taken` has: a second part by the same name is its `#2`.
    pub(super) fn named_apart(mut self, taken: impl Fn(&str) -> bool) -> PageChip {
        if taken(&self.label) {
            let first = self.label.clone();
            let mut n = 2;
            while taken(&self.label) {
                self.label = format!("{first} #{n}");
                n += 1;
            }
        }
        self
    }
}

impl AgentTab {
    /// `attachment` by a name no other here has, its picture ready for the viewer.
    pub(super) fn named_here(&mut self, attachment: Attachment) -> Attachment {
        let attachment = match attachment {
            Attachment::Page(page) => Attachment::Page(page.named_apart(|name| {
                self.images.contains_key(name) || self.attachments.iter().any(|a| a.label() == name)
            })),
            other => other,
        };
        if let Some((name, picture)) = attachment.shown_picture() {
            self.images.insert(name.clone(), picture.clone());
        }
        attachment
    }
}

impl Attachment {
    /// The picture it shows and the name the viewer has it by.
    pub(crate) fn shown_picture(&self) -> Option<(&String, &Picture)> {
        match self {
            Attachment::Image { name, picture, .. } => Some((name, picture)),
            Attachment::Page(page) => Some((&page.label, page.picture.as_ref()?)),
            _ => None,
        }
    }
}

#[cfg(test)]
#[path = "page_chip_tests.rs"]
mod tests;
