//! What an agent tab's agent does besides its steps on a page, for the browser tab that is kept for it meanwhile
//! (`fuxx_browser::drive::Driver::does`). Must not: know a provider (its rows say what is the browser's), or the page.

use std::collections::HashSet;

use fuxx_agent::providers::Event;
use fuxx_browser::drive::Doing;
use fuxx_calls::tools::is_browser_call;

#[derive(Default)]
pub(super) struct PageWork {
    /// Who last called the browser: a subagent (its lane), or the agent itself. Only its work counts: the others' goes on
    /// beside it.
    lane: Option<String>,
    /// The calls of the browser that run, and that one's others.
    pages: HashSet<String>,
    others: HashSet<String>,
    /// It was said that it writes: once is enough.
    writes: bool,
}

impl PageWork {
    /// What `event` says it does now, if that is something else than a step on a page.
    pub(super) fn hears(&mut self, event: &Event) -> Option<Doing> {
        match event {
            Event::ToolStarted {
                id,
                name,
                summary,
                parent,
                ..
            } => {
                if is_browser_call(name, summary) {
                    if self.lane != *parent {
                        self.others.clear();
                    }
                    self.lane.clone_from(parent);
                    self.pages.insert(id.clone());
                    self.writes = false;
                    return None;
                }
                (self.lane == *parent).then(|| {
                    self.writes = false;
                    self.others.insert(id.clone());
                    Doing::Elsewhere
                })
            }
            // Its answer is there, with something else still to come.
            Event::ToolFinished { id, .. } => {
                self.others.remove(id);
                let goes_on = self.pages.remove(id) && !self.others.is_empty();
                goes_on.then_some(Doing::Elsewhere)
            }
            Event::TextDelta { text, parent, .. } => {
                let writes = self.lane == *parent && !text.trim().is_empty();
                (writes && !std::mem::replace(&mut self.writes, true)).then_some(Doing::Writes)
            }
            Event::MessageDone { parent, .. } => {
                (self.lane == *parent && std::mem::take(&mut self.writes)).then_some(Doing::Wrote)
            }
            // The subagent that used the page is done: whoever goes on does so without it.
            Event::SubagentEnded { id, .. } if self.lane.as_ref() == Some(id) => {
                *self = Self::default();
                Some(Doing::Elsewhere)
            }
            Event::Permission { .. } | Event::Question { .. } => Some(Doing::Asks),
            Event::TurnDone { .. } | Event::Cleared => {
                *self = Self::default();
                None
            }
            _ => None,
        }
    }
}

#[cfg(test)]
#[path = "page_work_tests.rs"]
mod tests;
