//! A Chromium page's pictures: streamed while it shows and only then, the newest kept until it is drawn. Chrome is answered
//! once a picture is drawn or a newer one has taken its place, and sends no more than a few before that: a slow drawer
//! gets fewer, never older ones. Must not: draw.

use futures::channel::mpsc::UnboundedSender;
use serde_json::json;

use fuxx_browser::cdp::hands::Told;

use super::super::helper::Seen;
use super::Inner;

/// How good a picture is, of 100: text is clear, and a page that moves is some 600 kB a frame.
const QUALITY: u8 = 80;

/// What its drawer is told of.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::chromium) enum Comes {
    /// A picture: `ChromiumPage::draws` has it.
    Picture,
    /// What a person's mouse or key came to in it.
    Told(Told),
    /// It is another page now: nothing it was told of holds.
    Left,
}

/// Holds one, the newest.
#[derive(Debug)]
pub(super) struct Newest<T>(Option<T>);

impl<T> Default for Newest<T> {
    fn default() -> Self {
        Self(None)
    }
}

impl<T> Newest<T> {
    /// `next` in the place of the one there was, which nobody took: that one.
    pub(super) fn put(&mut self, next: T) -> Option<T> {
        self.0.replace(next)
    }

    pub(super) fn take(&mut self) -> Option<T> {
        self.0.take()
    }
}

impl Inner {
    /// Stream it, no larger than it is shown; or (not `shows`, or fuxx's window is out of sight) stop.
    pub(super) fn streams(&self, shows: bool) {
        self.shows.set(shows);
        let look = self.look.get();
        let scale = self.chromium.setup().scale;
        let most = |points: f64| (points * scale).ceil().max(1.0) as u32;
        let wants = (shows && self.seen.get()).then(|| (most(look.size.0), most(look.size.1)));
        if self.streaming.replace(wants) == wants {
            return;
        }
        match wants {
            Some((width, height)) => {
                let stream = json!({
                    "format": "jpeg",
                    "quality": QUALITY,
                    "maxWidth": width,
                    "maxHeight": height,
                    "everyNthFrame": 1,
                });
                let this = self.this.clone();
                self.call("Page.startScreencast", stream, move |begun| {
                    // Refused while one page takes another's place. The tab is drawn again once that is there, and asks
                    // again then.
                    if let (Err(_), Some(page)) = (begun, this.upgrade())
                        && page.streaming.get() == wants
                    {
                        page.streaming.set(None);
                    }
                });
            }
            None => {
                self.tell("Page.stopScreencast", json!({}));
                if let Some(seen) = self.newest.borrow_mut().take() {
                    self.answers(&seen);
                }
            }
        }
    }

    /// It has another size: a page that stands still sends no picture of that, but the stream's first.
    pub(super) fn streams_anew(&self) {
        if self.streaming.take().is_some() {
            self.tell("Page.stopScreencast", json!({}));
            self.streams(true);
        }
    }

    /// A picture came: the drawer is told.
    pub(super) fn has(&self, seen: Seen) {
        if seen.picture.is_none() {
            return self.answers(&seen);
        }
        let before = self.newest.borrow_mut().put(seen);
        if let Some(before) = before {
            self.answers(&before);
        }
        self.tells_drawer(Comes::Picture);
    }

    pub(super) fn tells_drawer(&self, comes: Comes) {
        if let Some(drawer) = &*self.drawer.borrow() {
            let _ = drawer.unbounded_send(comes);
        }
    }

    /// The picture to draw next, if there is a newer one; Chrome may send another.
    pub(super) fn draws(&self) -> Option<Seen> {
        let seen = self.newest.borrow_mut().take()?;
        self.answers(&seen);
        Some(seen)
    }

    /// Who draws it: told of all that comes.
    pub(super) fn drawn_by(&self, drawer: UnboundedSender<Comes>) {
        self.drawer.replace(Some(drawer));
    }

    fn answers(&self, seen: &Seen) {
        let ack = json!({ "sessionId": seen.ack });
        self.tell("Page.screencastFrameAck", ack);
    }
}

#[cfg(test)]
#[path = "stream_tests.rs"]
mod tests;
