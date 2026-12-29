//! What a page asks, held until it is answered. WebKit wants each of its blocks called exactly once (it ends the app
//! otherwise), so a question sits in a `Held`, which says No when it is dropped unanswered.
//! Must not: show a question (a tab's strip does, or a browser window's own box).

use std::collections::VecDeque;
use std::time::Instant;

use block2::RcBlock;
use objc2::DefinedClass;
use objc2::rc::Retained;
use objc2::runtime::Bool;
use objc2_foundation::NSString;
use objc2_web_kit::WKFrameInfo;

use fuxx_browser::dialog::{Asks, Dialog, Insistence, Reply};

use super::delegate::BrowserDelegate;
use crate::engine::EngineEvent;

/// WebKit's block for each kind of question.
pub(crate) enum Block {
    Alert(RcBlock<dyn Fn()>),
    Confirm(RcBlock<dyn Fn(Bool)>),
    Prompt(RcBlock<dyn Fn(*mut NSString)>),
}

struct Held {
    id: u64,
    dialog: Dialog,
    block: Option<Block>,
}

impl Held {
    fn answer(&mut self, reply: &Reply) {
        let typed = match (reply, &self.dialog.asks) {
            (Reply::Accept(Some(text)), _) | (Reply::Accept(None), Asks::Prompt { text }) => {
                Some(text)
            }
            _ => None,
        };
        match self.block.take() {
            Some(Block::Alert(done)) => done.call(()),
            Some(Block::Confirm(done)) => {
                done.call((Bool::new(matches!(reply, Reply::Accept(_))),));
            }
            Some(Block::Prompt(done)) => {
                let text = typed.map(|t| NSString::from_str(t));
                // The block copies what it is given before it returns.
                let text = text.as_ref().map_or(std::ptr::null(), Retained::as_ptr);
                done.call((text.cast_mut(),));
            }
            None => {}
        }
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        self.answer(&Reply::Dismiss);
    }
}

/// A page's questions, the oldest first (frames of other sites can ask at the same time).
#[derive(Default)]
pub(crate) struct Asking {
    held: VecDeque<Held>,
    insistence: Insistence,
    /// How many there were.
    count: u64,
    /// The one a browser window's box shows.
    shown: u64,
}

impl BrowserDelegate {
    /// The page asks: kept for `reply`, unless it was told to stop.
    pub(crate) fn asked(&self, frame: &WKFrameInfo, words: &NSString, asks: Asks, block: Block) {
        // SAFETY: main thread (WebKit calls its delegates there); plain property reads.
        let (host, port) = unsafe {
            let origin = frame.securityOrigin();
            (origin.host().to_string(), origin.port())
        };
        let host = if port > 0 {
            format!("{host}:{port}")
        } else {
            host
        };
        let (insists, id) = {
            let mut asking = self.ivars().asking.borrow_mut();
            asking.count += 1;
            (asking.insistence.asks(Instant::now()), asking.count)
        };
        let mut held = Held {
            id,
            dialog: Dialog::new(&host, &words.to_string(), asks, insists.unwrap_or_default()),
            block: Some(block),
        };
        if insists.is_none() {
            held.answer(&Reply::Dismiss);
            return;
        }
        self.ivars().asking.borrow_mut().held.push_back(held);
        self.tell_asked();
    }

    pub(crate) fn dialog(&self) -> Option<Dialog> {
        let asking = self.ivars().asking.borrow();
        asking.held.front().map(|h| h.dialog.clone())
    }

    /// What a browser window's box is to show now (`Some(None)`: nothing more); none when it is as it should be.
    pub(crate) fn to_show(&self) -> Option<Option<(u64, Dialog)>> {
        let mut asking = self.ivars().asking.borrow_mut();
        let front = asking.held.front().map(|h| (h.id, h.dialog.clone()));
        let id = front.as_ref().map_or(0, |(id, _)| *id);
        (std::mem::replace(&mut asking.shown, id) != id).then_some(front)
    }

    /// `reply`, if question `id` is still the one asked.
    pub(crate) fn reply_to(&self, id: u64, reply: &Reply) {
        let front = self.ivars().asking.borrow().held.front().map(|h| h.id);
        if front == Some(id) {
            self.reply(reply);
        }
    }

    pub(crate) fn reply(&self, reply: &Reply) {
        let held = {
            let mut asking = self.ivars().asking.borrow_mut();
            asking.insistence.answered(reply, Instant::now());
            asking.held.pop_front()
        };
        // Not while it is borrowed: whatever the page does next may ask again.
        if let Some(mut held) = held {
            held.answer(reply);
            self.tell_asked();
        }
    }

    /// The page goes somewhere else: No to all it asks. `loaded`: another one is here, and begins again.
    pub(crate) fn stop_asking(&self, loaded: bool) {
        let held = {
            let mut asking = self.ivars().asking.borrow_mut();
            if loaded {
                asking.insistence = Insistence::default();
            }
            std::mem::take(&mut asking.held)
        };
        if !held.is_empty() {
            drop(held);
            self.tell_asked();
        }
    }

    fn tell_asked(&self) {
        if let Some(events) = &*self.ivars().events.borrow() {
            let _ = events.unbounded_send(EngineEvent::Asked);
        }
        let bar = self.ivars().bar.borrow().as_ref().and_then(|b| b.load());
        if let Some(bar) = bar {
            crate::window::question::follow(&bar, self);
        }
    }
}

#[cfg(test)]
#[path = "dialog_tests.rs"]
mod tests;
