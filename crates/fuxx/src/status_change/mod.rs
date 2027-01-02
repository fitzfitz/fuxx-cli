//! A status changed (Arch 3d): the state a terminal and an agent tab both keep of it (`Standing`), the one fact told of
//! a change, and who tells it. What each feature does then is `listeners`; the notification, `notice`. Must not: do a
//! listener's part here, or draw.

mod listeners;
mod notice;

use std::rc::Rc;
use std::time::{Duration, Instant};

use fuxx_term::command_name::Finished;
use fuxx_term::status::{self, Status};
use fuxx_wire::events::Subject;
use fuxx_workspace::events::EventBus;
use fuxx_workspace::model::TabId;
use gpui::Context;

use crate::agent_tab::tab_item::AgentData;
use crate::workspace::Workspace;
use fuxx_terminal_ui::layout::TerminalLayout;

/// How a terminal or an agent tab stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Standing {
    pub status: Status,
    /// When `status` last changed (one adopted or restored starts now).
    pub since: Instant,
    /// Its mark's Done pop: a number no other pop has (the animation's key) and when it began. Set when it turns Done
    /// with its row on screen; it plays once.
    pub pop: Option<(u64, Instant)>,
}

/// What a report of a status came to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn {
    pub from: Status,
    pub to: Status,
    /// How long `from` had lasted.
    pub lasted: Duration,
    /// How long it worked, when a Working stretch ended here.
    pub worked: Option<Duration>,
}

impl Turn {
    pub fn changed(&self) -> bool {
        self.from != self.to
    }
}

impl Standing {
    pub fn new(status: Status) -> Self {
        Self {
            status,
            since: Instant::now(),
            pop: None,
        }
    }

    /// It is reported `new`. `pop`: the pop's number, if its row is on screen.
    pub fn turn(&mut self, new: Status, pop: Option<u64>, now: Instant) -> Turn {
        let from = self.status;
        let lasted = now.saturating_duration_since(self.since);
        if new != from {
            self.status = new;
            self.since = now;
            self.pop = pop.filter(|_| new == Status::Done).map(|n| (n, now));
        }
        Turn {
            from,
            to: new,
            lasted,
            worked: (from == Status::Working && new != from).then_some(lasted),
        }
    }
}

/// Whether a change is worth your attention.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum News {
    Told,
    /// It happened, but no notification is made of it.
    Quiet,
    /// An agent's history read back: it happened before.
    Replayed,
}

/// `who` went `from` → `to`. Told only of a real change.
#[derive(Clone, Debug)]
pub struct StatusChanged {
    pub who: Subject,
    pub tab: Option<TabId>,
    pub from: Status,
    pub to: Status,
    pub lasted: Duration,
    pub worked: Option<Duration>,
    /// What it asks, while Waiting.
    pub question: Option<String>,
    /// The command whose end settled it.
    pub ended: Option<Finished>,
    /// It is in front of you, in the active window.
    pub looking: bool,
    pub news: News,
}

impl StatusChanged {
    /// Not history: the tab's mark and the Activity log take it.
    fn happened_now(&self) -> bool {
        self.news != News::Replayed
    }

    /// Work began (true) or ended, for the edit ledger. A start read from history is no work; an end closes whatever
    /// is open.
    fn work_turned(&self) -> Option<bool> {
        let on = self.to == Status::Working;
        let turned = on != (self.from == Status::Working);
        (turned && (!on || self.happened_now())).then_some(on)
    }

    /// The notification rule (M4): it finished or asks, and you aren't looking.
    fn worth_a_notice(&self) -> bool {
        self.news == News::Told && status::should_notify(self.from, self.to, self.looking, true)
    }
}

/// Who hears of what, in order. A new feature that cares adds its line here.
pub(crate) fn bus() -> Rc<EventBus<Workspace>> {
    let bus = EventBus::new()
        .on::<StatusChanged>(listeners::finish)
        .on::<StatusChanged>(listeners::ledger)
        .on::<StatusChanged>(listeners::activity)
        .on::<StatusChanged>(listeners::scripts)
        .on::<StatusChanged>(listeners::notice);
    Rc::new(bus)
}

impl Workspace {
    /// Terminal `index`'s status is `new`. `notify` false: no notification of it.
    pub(crate) fn set_status(
        &mut self,
        index: usize,
        new: Status,
        notify: bool,
        cx: &mut Context<Self>,
    ) {
        let news = if notify { News::Told } else { News::Quiet };
        self.terminal_status(index, new, news, None, cx);
    }

    /// `set_status`; `ended`: the command whose end mark settled it, which is then what the notification is about.
    pub(crate) fn terminal_status(
        &mut self,
        index: usize,
        new: Status,
        news: News,
        ended: Option<&Finished>,
        cx: &mut Context<Self>,
    ) {
        let looking = self.sessions.active_index() == Some(index) && self.window_active;
        let on_screen = new == Status::Done && self.row_on_screen(index);
        let pop = self.next_pop(on_screen);
        let Some(session) = self.sessions.get_mut(index) else {
            return;
        };
        let turn = session.standing.turn(new, pop, Instant::now());
        // The cursor takes the status colour (M11f).
        session.view.update(cx, |view, cx| view.set_status(new, cx));
        if turn.changed() {
            // What was told was about the status it leaves.
            session.done_bannered = false;
            session.end_told = false;
        }
        session.question = match new {
            Status::Waiting => {
                status::waiting_line(&session.view.read(cx).tail_text(status::TAIL_LINES))
            }
            _ => None,
        };
        let (id, question) = (session.id, session.question.clone());
        let fact = StatusChanged {
            who: Subject::Terminal(id),
            tab: self.model.terminal_tab(id),
            from: turn.from,
            to: turn.to,
            lasted: turn.lasted,
            worked: turn.worked,
            question,
            ended: ended.cloned(),
            looking,
            news,
        };
        self.status_reported(turn, &fact, cx);
        self.browser_terminal_is(id, new, cx);
    }

    /// Agent tab `tab`'s status is `new`. `live` false (history replayed, the pause before "Open in classic view"): not
    /// news.
    pub(crate) fn set_agent_status(
        &mut self,
        tab: TabId,
        new: Status,
        live: bool,
        cx: &mut Context<Self>,
    ) {
        let looking = self.model.focused_tab() == Some(tab) && self.window_active;
        let on_screen = live
            && new == Status::Done
            && self
                .model
                .locate(tab)
                .is_some_and(|(ws, _)| self.workspace_row_on_screen(ws));
        let pop = self.next_pop(on_screen);
        let Some(slot) = self.agents.slot_mut(tab) else {
            return;
        };
        let turn = slot.standing.turn(new, pop, Instant::now());
        let fact = StatusChanged {
            who: Subject::Agent(slot.id),
            tab: Some(tab),
            from: turn.from,
            to: turn.to,
            lasted: turn.lasted,
            worked: turn.worked,
            question: slot.question.clone().filter(|_| new == Status::Waiting),
            ended: None,
            looking,
            news: if live { News::Told } else { News::Replayed },
        };
        self.status_reported(turn, &fact, cx);
    }

    /// The next pop's number, for a row `on_screen`. None as the last run's tabs come back.
    fn next_pop(&mut self, on_screen: bool) -> Option<u64> {
        (on_screen && !self.restoring).then(|| self.marks.next_pop())
    }

    /// A report came to `turn`: a change is told as `fact`; the waits and the window hear of every report.
    fn status_reported(&mut self, turn: Turn, fact: &StatusChanged, cx: &mut Context<Self>) {
        if turn.changed() {
            let bus = self.bus.clone();
            bus.tell(self, fact, cx);
        }
        self.check_waits(&[], cx);
        cx.notify();
    }

    /// What agent tab `tab` is doing: its title.
    fn agent_doing(&self, tab: TabId) -> Option<String> {
        self.model.data_of::<AgentData>(tab)?.title.clone()
    }
}

#[cfg(test)]
mod tests;
