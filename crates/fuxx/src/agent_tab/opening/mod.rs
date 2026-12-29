//! A tab's first start (the restored tabs chore, 2026-12-30): a restored one rests, with no process, until it is opened
//! (shown, called or read); any other starts at once. Then its chat comes in. `restored` says which rest, and opens
//! the ones on screen. Must not: end or wake a process (`idle` does).

mod restored;

pub(crate) use restored::resting;

use super::*;
use crate::workspace_agent::ClassicProbe;

/// Where a tab's first start is.
pub(super) enum Opening {
    /// Not started; what its boot asks about its classic view.
    Rests(ClassicProbe),
    /// Started: its chat is still coming; `classic`: its classic view opens then.
    Coming { classic: bool },
    /// What there is of its chat is in; `whole`: all of it was read.
    In { whole: bool },
}

/// What tells whether a tab's chat has come in.
#[derive(Clone, Copy, Debug)]
struct Came {
    booting: bool,
    /// Something else holds the conversation: nothing comes from its agent.
    paused: bool,
    /// It goes on with a conversation.
    resumes: bool,
    /// Its agent tells the chat itself, before it says it has started.
    replays: bool,
    started: bool,
    /// It ended, or said it can't open the conversation.
    failed: bool,
}

/// Whether the chat is in, and all of it; none: still coming.
fn came(c: Came) -> Option<bool> {
    let whole = !c.resumes || !c.replays || c.started;
    (!c.booting && (whole || c.paused || c.failed)).then_some(whole)
}

impl AgentTab {
    /// Not started yet.
    pub(crate) fn rests_unopened(&self) -> bool {
        matches!(self.opening, Opening::Rests(_))
    }

    /// Nothing more of its chat is coming.
    pub(crate) fn chat_in(&self) -> bool {
        matches!(self.opening, Opening::In { .. })
    }

    /// All of its chat was read.
    pub(crate) fn chat_whole(&self) -> bool {
        matches!(self.opening, Opening::In { whole: true })
    }

    /// A resting tab starts; any other is as it was.
    pub(crate) fn open(&mut self, cx: &mut Context<Self>) {
        self.open_then(false, cx);
    }

    /// "Open in classic view" on a resting tab: it starts, and asks again once its chat is in (true).
    pub(crate) fn open_for_classic(&mut self, cx: &mut Context<Self>) -> bool {
        self.open_then(true, cx)
    }

    fn open_then(&mut self, classic: bool, cx: &mut Context<Self>) -> bool {
        if !self.rests_unopened() {
            return false;
        }
        let was = std::mem::replace(&mut self.opening, Opening::Coming { classic });
        if let Opening::Rests(probe) = was {
            self.boot(probe, cx);
        }
        cx.emit(AgentTabEvent::Asleep(false));
        cx.notify();
        true
    }

    /// Reads the history, then starts the process, on a task (`booted`).
    fn boot(&mut self, classic: ClassicProbe, cx: &mut Context<Self>) {
        let Some(provider) = self.provider else {
            return;
        };
        self.booting = true;
        if self.no_process {
            return; // a scene goes on with `shot_booted`
        }
        self.read_branch(cx);
        let start = self.start.clone();
        self._boot = Some(cx.spawn(async move |this, cx| {
            let (path, past, holder, carry) = cx
                .background_executor()
                .spawn(async move {
                    let path = fuxx_term::login_env::login_env().and_then(|env| {
                        env.iter()
                            .find(|(k, _)| k == "PATH")
                            .map(|(_, v)| v.clone())
                    });
                    // A conversation to resume that another process holds (its classic view, still running after a
                    // restart): the tab won't start a second writer (R13).
                    let holder = match &start.resume {
                        Some(id) => crate::workspace_agent::conversation_holder(
                            fuxx_term::procs::ps_table().as_deref(),
                            provider,
                            id,
                            &[],
                            &classic(),
                        ),
                        None => Holder::Free,
                    };
                    // What the translator goes on with (M11bj: Claude's task list), read here, off the UI thread, with
                    // the history.
                    let carry = provider.resume_state(&start);
                    (path, provider.history(&start), holder, carry)
                })
                .await;
            this.update(cx, |this, cx| {
                this.resume_carry = carry;
                this.booted(path, past, holder, cx)
            })
            .ok();
        }));
    }

    /// Its agent will tell the chat, and hasn't: a message shown before it would keep it out.
    pub(super) fn chat_due(&self) -> bool {
        matches!(self.opening, Opening::Coming { .. }) && !self.booting && self.came().is_none()
    }

    /// Nothing can be sent yet.
    pub(super) fn starts_up(&self) -> bool {
        self.booting || self.chat_due()
    }

    fn came(&self) -> Option<bool> {
        came(Came {
            booting: self.booting,
            paused: self.paused,
            resumes: self.start.resume.is_some(),
            replays: self.provider.is_some_and(|p| p.replays_history()),
            started: self.run.started,
            failed: self.exited || self.refused(),
        })
    }

    /// Its agent said an error before it said it started (it isn't logged in): it runs on, with no conversation open.
    fn refused(&self) -> bool {
        let said = self.conversation.items().get(self.run.first_item..);
        said.is_some_and(|items| items.iter().any(|i| matches!(i, Item::Error(_))))
    }

    /// After anything that may have brought the chat in, or ended the wait for it: tells it, once, and once more when
    /// the rest comes later. What waited for it goes.
    pub(super) fn settle_chat(&mut self, cx: &mut Context<Self>) {
        if self.chat_whole() || (self.rests_unopened() && !self.paused) {
            return;
        }
        let Some(whole) = self.came().filter(|whole| *whole || !self.chat_in()) else {
            return;
        };
        self.settled(whole, cx);
        self.settle_waiting(cx);
    }

    /// Its agent starts again, before any of its chat was seen: the chat it tells now is waited for, as at a first start.
    pub(super) fn chat_may_come(&mut self) {
        let unseen = matches!(self.opening, Opening::In { whole: false });
        if unseen && !self.conversation.shows_chat() {
            self.opening = Opening::Coming { classic: false };
        }
    }

    /// It starts on a new conversation instead: the old one's chat isn't waited for.
    pub(super) fn no_chat_comes(&mut self, cx: &mut Context<Self>) {
        if !self.chat_whole() {
            self.settled(true, cx);
        }
    }

    fn settled(&mut self, whole: bool, cx: &mut Context<Self>) {
        let was = std::mem::replace(&mut self.opening, Opening::In { whole });
        cx.emit(AgentTabEvent::ChatIn);
        if matches!(was, Opening::Coming { classic: true }) {
            self.open_classic(cx);
        }
    }

    /// The empty chat's line: what to do, or that its chat is on its way.
    pub(super) fn empty_words(&self) -> SharedString {
        match self.start.resume.is_some() && !self.chat_in() {
            true => "Opening the chat\u{2026}".into(),
            false => format!("Ask {} to do something", self.label()).into(),
        }
    }

    /// A scene's tab rests.
    #[cfg(feature = "ui-shots")]
    pub(crate) fn shot_rest(&mut self, classic: ClassicProbe) {
        self.opening = Opening::Rests(classic);
    }

    /// A scene's opened tab has booted.
    #[cfg(feature = "ui-shots")]
    pub(crate) fn shot_booted(&mut self, cx: &mut Context<Self>) {
        self.booted(None, Vec::new(), Holder::Free, cx);
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
