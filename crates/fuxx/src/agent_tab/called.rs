//! An agent tab called by another one (M11bf): the message it is given, when it is free for one, how its turn ended, its
//! chat as another agent reads it, and the tool server its own agent starts with. Must not: decide who may call whom or
//! which call is next (`tab_calls` does); touch your box, its attachments or the view you look at.

use std::path::PathBuf;

use fuxx_acp::ToolServer;
use fuxx_agent::agent_conversation::{Conversation, Item, title_line};
use fuxx_agent::providers::{Provider, Tools};
use fuxx_calls::calls::AskId;
use fuxx_calls::transcript::Line;
use fuxx_calls::words::{self, Ending};
use fuxx_term::status::Status;
use fuxx_workspace::model::TabId;
use gpui::Context;

use super::shared::HeldTo;
use super::{AgentTab, AgentTabEvent};

/// The file in the tab's temp folder that gives an agent its tool server; gone once it was read.
const TOOLS_FILE: &str = "fuxx-tabs.json";
/// How much of a step is read out.
const STEP_CHARS: usize = 200;

/// A call waiting for this tab to be free, as the tab shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct WaitingCall {
    pub id: AskId,
    pub from: String,
    pub message: String,
}

/// What a tab keeps for calls.
#[derive(Default)]
pub(super) struct Called {
    /// Which tab this is, as the calls and the `@tab:` list know it.
    tab: Option<TabId>,
    /// The tools its agent starts with; none when it can't take any.
    server: Option<ToolServer>,
    file: Option<PathBuf>,
    /// You stopped the turn since the last call came.
    stopped: bool,
    waiting: Vec<WaitingCall>,
}

impl AgentTab {
    pub(crate) fn set_own_tab(&mut self, tab: TabId) {
        self.called.tab = Some(tab);
    }

    pub(super) fn own_tab(&self) -> Option<TabId> {
        self.called.tab
    }

    /// Whether its agent has the tab tools.
    pub(super) fn reaches_tabs(&self) -> bool {
        self.called.server.is_some()
    }

    /// From its next start, its agent has `server`.
    pub(crate) fn set_tool_server(&mut self, server: ToolServer) {
        self.called.server = Some(server);
    }

    /// The tools for a start of `provider`: over its stdin, or in a file only you can read.
    pub(super) fn tools_for_start(&mut self, provider: &dyn Provider) -> Option<Tools> {
        let server = self.called.server.as_ref()?;
        let Some(text) = provider.tools_file(server) else {
            return Some(Tools::Server(server.clone()));
        };
        let path = self.temp_dir.as_ref()?.join(TOOLS_FILE);
        if let Err(e) = write_private(&path, &text) {
            eprintln!(
                "[fuxx] tab tools: {}: {e}; the agent starts without them",
                path.display()
            );
            return None;
        }
        self.called.file = Some(path.clone());
        Some(Tools::File(path))
    }

    /// The agent has started (or won't): the file with its secret goes.
    pub(super) fn tools_read(&mut self) {
        if let Some(path) = self.called.file.take() {
            let _ = std::fs::remove_file(path);
        }
    }

    /// Whether a call given now is a turn of its own: nothing runs, no fresh conversation is on its way (it would clear the
    /// call with the chat), and nothing of yours waits to go.
    pub(crate) fn free_for_call(&self) -> bool {
        let yours = |to: &HeldTo| !matches!(to, HeldTo::Shared(_));
        !matches!(self.shown_status(), Status::Working | Status::Waiting)
            && !self.fresh_coming()
            && !self.queued.iter().any(|(_, _, to)| yours(to))
    }

    /// A call's message (`words::mark`), as if sent from the box, which stays as it is. Asleep, or paused for its classic
    /// view, the same check as your message's comes first.
    pub(crate) fn take_call(&mut self, text: String, cx: &mut Context<Self>) {
        self.open(cx);
        self.called.stopped = false;
        self.suggestion = None;
        if self.paused || self.asleep() {
            self.queued.push((text, Vec::new(), HeldTo::Call));
            if !self.wake_first(cx) {
                cx.emit(AgentTabEvent::ResumeAsked(None));
            }
            cx.notify();
            return;
        }
        self.go(text, Vec::new(), HeldTo::Call, cx);
    }

    /// A call given but not sent yet can't be: it goes, and its caller hears why.
    pub(super) fn drop_calls(&mut self, why: Ending, cx: &mut Context<Self>) {
        let before = self.queued.len();
        self.queued.retain(|(_, _, to)| *to != HeldTo::Call);
        if self.queued.len() != before {
            cx.emit(AgentTabEvent::CallEnded(why));
            cx.notify();
        }
    }

    /// The caller was stopped: this call goes, sent or not.
    pub(crate) fn stop_call(&mut self, cx: &mut Context<Self>) {
        self.drop_calls(Ending::Stopped(None), cx);
        self.stop(cx);
        if self.force {
            self.force_stop(cx);
        }
    }

    /// You stopped its turn; `over`: the turn has ended with it.
    pub(super) fn told_stopped(&mut self, over: bool, cx: &mut Context<Self>) {
        self.called.stopped = true;
        cx.emit(AgentTabEvent::Stopped { over });
    }

    /// The agent exited without an error: the call it was in the middle of has no answer, unless it still waits here for
    /// the next start.
    pub(super) fn exited_quietly(&mut self, cx: &mut Context<Self>) {
        if self.queued.iter().any(|(_, _, to)| *to == HeldTo::Call) {
            return;
        }
        cx.emit(AgentTabEvent::CallEnded(match self.called.stopped {
            true => self.call_ending(),
            false => Ending::Failed("the agent exited".into()),
        }));
    }

    /// How the turn a call began ended.
    pub(crate) fn call_ending(&self) -> Ending {
        ending_of(&self.conversation, self.called.stopped)
    }

    pub(crate) fn waiting_calls(&self) -> &[WaitingCall] {
        &self.called.waiting
    }

    pub(crate) fn set_waiting_calls(&mut self, calls: Vec<WaitingCall>, cx: &mut Context<Self>) {
        if self.called.waiting != calls {
            self.called.waiting = calls;
            cx.notify();
        }
    }

    /// Its chat, newest first, for `fuxx_calls::transcript::read`.
    pub(crate) fn chat_lines(&self) -> impl Iterator<Item = Line> {
        lines_of(self.conversation.items())
    }

    /// What was said to its agent, oldest first (its handle comes from the first that can name it).
    pub(crate) fn messages(&self) -> impl Iterator<Item = &str> {
        self.conversation.items().iter().filter_map(|i| match i {
            Item::You { text, .. } => Some(said_in(text)),
            _ => None,
        })
    }
}

/// `text` as it was typed: another tab's message whole, without the line that says who sent it; yours without the notes
/// on the tabs it names.
pub(super) fn said_in(text: &str) -> &str {
    words::marked(text).map_or_else(|| words::without_notes(text), |(_, message)| message)
}

/// A chat's title: its first message's, a call's without the caller's line.
pub(super) fn title_of(c: &Conversation) -> Option<String> {
    title_line(said_in(c.first_said()?))
}

/// How the last call's turn in `c` ended; `stopped`: you stopped it. Read back from the end to the call, no further; a
/// call that is no longer there (taken back unread, or the chat cleared) was turned down.
fn ending_of(c: &Conversation, stopped: bool) -> Ending {
    let mut said = None;
    let mut error = None;
    for item in c.items().iter().rev() {
        match item {
            Item::Agent {
                text, parent: None, ..
            } if said.is_none() && !text.trim().is_empty() => said = Some(text),
            Item::Error(why) if said.is_none() && error.is_none() => error = Some(why),
            Item::You { text, .. } if words::marked(text).is_some() => {
                return match error {
                    _ if stopped => Ending::Stopped(said.cloned()),
                    Some(why) => Ending::Failed(why.clone()),
                    None => Ending::Answer(said.cloned().unwrap_or_default()),
                };
            }
            _ => {}
        }
    }
    match stopped {
        true => Ending::Stopped(None),
        false => Ending::TurnedDown,
    }
}

/// `items` newest first as another agent reads them: Main's alone.
fn lines_of(items: &[Item]) -> impl Iterator<Item = Line> {
    items.iter().rev().filter_map(|item| match item {
        Item::You {
            text, attachments, ..
        } => Some(Line::User(if attachments.is_empty() {
            text.clone()
        } else {
            format!("{text} (with {})", attachments.join(", "))
        })),
        Item::Agent {
            text, parent: None, ..
        } if !text.trim().is_empty() => Some(Line::Agent(text.clone())),
        Item::Tool {
            name,
            summary,
            parent: None,
            ok,
            ..
        } => {
            let what = summary.lines().next().unwrap_or_default();
            let text = format!("{name} {what}");
            Some(Line::Step {
                text: text.trim().chars().take(STEP_CHARS).collect(),
                ok: *ok,
            })
        }
        Item::Error(why) => Some(Line::Step {
            text: why.clone(),
            ok: Some(false),
        }),
        _ => None,
    })
}

/// `text` in a file at `path` that only you can read.
fn write_private(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    // Made anew: one left by an earlier start could be another's, or readable.
    let _ = std::fs::remove_file(path);
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?
        .write_all(text.as_bytes())
}

#[cfg(test)]
#[path = "called_tests.rs"]
mod tests;
