//! Comments on a browser tab's pages (Browser 1): what a card says is done here — kept, changed, deleted, or handed to
//! whoever shows the tab to send (`BrowserTabEvent::Send`); and each page is told which comments it has, again after a
//! reload. Must not: send anything by itself, or forget a comment before it was sent.

use gpui::Context;
use serde_json::{Value, json};

use fuxx_browser::comments::{Comment, Comments, Listed, Place, message, page_key};
use fuxx_browser::message::PagePart;
use fuxx_browser::pick::{self, Card, Does, Picked};
use fuxx_workspace::model::TabId;

use super::pick::{Found, made};
use super::{BrowserTab, BrowserTabEvent};

const CLOSED: &str = "That agent tab is closed";
const STILL_GOING: &str = "The last one is still on its way";

/// Where comments go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendTo {
    Tab(TabId),
    /// A new agent tab.
    New,
}

/// Comments as one message.
#[derive(Clone, Debug, PartialEq)]
pub struct PageSend {
    pub to: SendTo,
    pub text: String,
    /// The part each is on, with its picture.
    pub parts: Vec<PagePart>,
}

/// What an open card is on: the pick as it was when Comment was pressed.
#[derive(Clone)]
struct Draft {
    /// None other has it.
    id: u64,
    page: String,
    picked: Picked,
    found: Found,
}

/// Comments on their way: whoever sends them hasn't answered yet.
struct Going {
    page: String,
    numbers: Vec<u32>,
    /// The card they were sent from, and what it was on, if that was a pick.
    card: u64,
    draft: Option<u64>,
}

/// A tab's comments.
#[derive(Default)]
pub(super) struct Notes {
    kept: Comments,
    draft: Option<Draft>,
    /// How many there were.
    drafts: u64,
    going: Option<Going>,
    /// Whether the page shows markers.
    drawn: bool,
}

impl Notes {
    /// Whether a new comment is being written, or some are on their way.
    pub(super) fn writing(&self) -> bool {
        self.draft.is_some() || self.going.is_some()
    }
}

impl BrowserTab {
    /// The unsent comments of the page it shows.
    pub fn comments(&self) -> &[Comment] {
        self.notes.kept.on(&page_key(&self.shown.url))
    }

    /// The same, as an agent reads them.
    pub fn listed(&self) -> Vec<Listed> {
        let page = page_key(&self.shown.url);
        let kept = self.notes.kept.on(&page).iter();
        kept.map(|c| Listed::of(c, &page)).collect()
    }

    /// Comment `number` of the page it shows is done, as an agent says: it goes, and its marker. Whether there was one.
    pub fn resolve(&mut self, number: u32, cx: &mut Context<Self>) -> bool {
        let page = page_key(&self.shown.url);
        let was = self.notes.kept.remove(&page, number);
        if was {
            self.show_kept(None, cx);
        }
        was
    }

    /// Comment was pressed: its card is open on `picked`.
    pub(super) fn on_comment(&mut self, picked: Picked, cx: &mut Context<Self>) {
        self.notes.drafts += 1;
        self.notes.draft = Some(Draft {
            id: self.notes.drafts,
            page: page_key(&picked.url),
            found: self.find_out(&picked, cx),
            picked,
        });
    }

    /// Something was done in a card.
    pub(super) fn on_card(&mut self, card: Card, cx: &mut Context<Self>) {
        let page = page_key(&card.url);
        if let Some(number) = card.number
            && !matches!(card.does, Does::Delete)
            && card.intent.stands_with(&card.words)
        {
            let words = card.words.clone();
            self.notes.kept.edit(&page, number, card.intent, words);
        }
        match card.does {
            Does::Edit => {}
            Does::Closed => {
                self.notes.draft = None;
                self.again_if_due(cx);
            }
            Does::Delete => {
                if let Some(number) = card.number {
                    self.notes.kept.remove(&page, number);
                }
                self.show_kept(None, cx);
            }
            Does::Add => self.with_draft(card, cx, |this, card, new, cx| {
                // The page it was picked on, wherever the page's own script has gone since.
                let Some((draft, page, new)) = new else {
                    return this.refuse(card.id, "");
                };
                let Comment {
                    intent,
                    words,
                    part,
                    place,
                    ..
                } = new;
                match this.notes.kept.add(&page, intent, words, part, place) {
                    Ok(_) => {
                        this.notes.draft.take_if(|d| d.id == draft);
                        this.show_kept(Some(card.id), cx);
                    }
                    Err(full) => this.refuse(card.id, &full.to_string()),
                }
            }),
            Does::Send | Does::SendAll => {
                let to = match card.to.map(TabId) {
                    None => SendTo::New,
                    Some(tab) if self.picking.asks.agents.iter().any(|(t, _)| *t == tab) => {
                        SendTo::Tab(tab)
                    }
                    Some(_) => return self.refuse(card.id, CLOSED),
                };
                self.with_draft(card, cx, move |this, card, new, cx| {
                    this.send_comments(to, &page, card, new.map(|(_, _, new)| new), cx);
                });
            }
        }
    }

    /// `then`, with the draft `card` is of (its id, its page, the new comment) once its part is made; none: it is of a
    /// kept one, or says nothing.
    fn with_draft(
        &mut self,
        card: Card,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, Card, Option<(u64, String, Comment)>, &mut Context<Self>) + 'static,
    ) {
        let says = card.number.is_none() && card.intent.stands_with(&card.words);
        let Some(draft) = self.notes.draft.clone().filter(|_| says) else {
            return then(self, card, None, cx);
        };
        cx.spawn(async move |this, cx| {
            let place = Place::of(&draft.picked);
            let ex = cx.background_executor().clone();
            let part = made(draft.picked, draft.found, &ex).await;
            // The tab may be gone.
            let _ = this.update(cx, |this, cx| {
                let new = Comment {
                    number: 0,
                    intent: card.intent,
                    words: card.words.clone(),
                    part,
                    place,
                };
                then(this, card, Some((draft.id, draft.page, new)), cx);
                this.again_if_due(cx);
            });
        })
        .detach();
    }

    fn send_comments(
        &mut self,
        to: SendTo,
        page: &str,
        card: Card,
        new: Option<Comment>,
        cx: &mut Context<Self>,
    ) {
        if let Some(going) = &self.notes.going {
            if going.card != card.id {
                self.refuse(card.id, STILL_GOING);
            }
            return;
        }
        let kept = self.notes.kept.on(page).iter();
        let kept = kept.filter(|c| card.does == Does::SendAll || Some(c.number) == card.number);
        let sent: Vec<&Comment> = kept.chain(&new).collect();
        if sent.is_empty() {
            return self.refuse(card.id, "");
        }
        let (text, parts) = message(&sent);
        let numbers = sent.iter().map(|c| c.number).collect();
        let draft = self.notes.draft.as_ref().map(|d| d.id);
        self.notes.going = Some(Going {
            page: page.to_string(),
            numbers,
            card: card.id,
            draft: draft.filter(|_| card.number.is_none()),
        });
        cx.emit(BrowserTabEvent::Send(PageSend { to, text, parts }));
    }

    /// They were sent: their markers go, their card closes and the picking ends, unless another is being written.
    pub fn sent(&mut self, cx: &mut Context<Self>) {
        let Some(going) = self.notes.going.take() else {
            return;
        };
        for number in going.numbers {
            self.notes.kept.remove(&going.page, number);
        }
        self.notes.draft.take_if(|d| Some(d.id) == going.draft);
        self.show_kept(Some(going.card), cx);
        if self.notes.draft.is_none() {
            self.stop_picking(cx);
        }
        self.again_if_due(cx);
    }

    /// They weren't: their card stays, and says `why`.
    pub fn not_sent(&mut self, why: &str) {
        if let Some(going) = self.notes.going.take() {
            self.refuse(going.card, why);
        }
    }

    /// What `card` was pressed for isn't done: it says `why`, if it is still open.
    fn refuse(&self, card: u64, why: &str) {
        let args = [("card", json!(card)), ("why", json!(why))];
        let args = args.map(|(name, value)| (name.to_string(), value));
        self.tell_picker(pick::says_js(), &args.into_iter().collect());
    }

    /// The agent tab they were for is closed.
    pub fn not_sent_closed(&mut self) {
        self.not_sent(CLOSED);
    }

    /// The bar shows another state of the page: one that has loaded is told its comments.
    pub(super) fn notes_follow(&mut self, left: bool, cx: &mut Context<Self>) {
        if left {
            self.notes.drawn = false;
        } else if !self.shown.loading {
            self.show_kept(None, cx);
        }
    }

    /// The page's comments, told to it: nothing runs in a page that has none and shows none. `close`: the card that is
    /// done with.
    pub(super) fn show_kept(&mut self, close: Option<u64>, cx: &mut Context<Self>) {
        let kept: Vec<Value> = self.comments().iter().map(told).collect();
        if kept.is_empty() && !self.notes.drawn && close.is_none() {
            return;
        }
        self.notes.drawn = !kept.is_empty();
        let mut args = self.look_args(cx);
        args.insert("kept".into(), json!(kept));
        args.insert("page".into(), json!(page_key(&self.shown.url)));
        args.insert("close".into(), json!(close));
        self.tell_picker(&pick::kept_js(), &args);
    }
}

/// A comment as `markers.js` has it.
fn told(comment: &Comment) -> Value {
    json!({ "number": comment.number, "intent": comment.intent, "words": comment.words, "place": comment.place })
}

#[cfg(test)]
#[path = "comments_tests.rs"]
mod tests;
