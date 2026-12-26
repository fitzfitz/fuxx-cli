//! The one way a terminal or an agent tab is told of: the `notification` event, the 🔔 entry and the banner. Every
//! status's notification goes through `tell_notice`, and an agent's other news with it. (A script's own `notify` is
//! about no status, with a title of its own: `workspace_api`.) Must not: decide whether it is worth telling.

use std::time::Instant;

use fuxx_term::procs::ProgramState;
use fuxx_term::status::Status;
use fuxx_ui::platform::native_notify::{self, About};
use fuxx_wire::events::{Event, Subject};
use fuxx_workspace::model::TabId;
use gpui::Context;

use crate::notification_list::Entry;
use crate::notifier::{self, Words};
use crate::workspace::Workspace;

/// Who a notification is about.
#[derive(Clone, Debug)]
pub(crate) struct Noticed {
    who: Subject,
    tab: Option<TabId>,
    /// Who runs there, for the banner's subtitle: an agent tab's agent, or the program last seen in a terminal.
    agent: Option<String>,
    /// Its name when it is in no workspace.
    fallback: String,
}

impl Workspace {
    /// None when it is gone.
    pub(crate) fn noticed(&self, who: Subject, tab: Option<TabId>) -> Option<Noticed> {
        let (agent, fallback) = match who {
            Subject::Terminal(id) => {
                let running = match self.programs.state(id) {
                    ProgramState::Running(name) if !name.is_empty() => Some(name),
                    _ => None,
                };
                let session = &self.sessions.items()[self.index_of(id)?];
                (running, session.label().to_string())
            }
            Subject::Agent(_) => {
                let label = self.agents.get(&tab?)?.label.to_string();
                (Some(label.clone()), label)
            }
        };
        Some(Noticed {
            who,
            tab,
            agent,
            fallback,
        })
    }

    /// The name its notification goes under: its workspace's label, as the sidebar and the 🔔 list say it.
    pub(super) fn notice_name(&self, noticed: &Noticed) -> String {
        let ws = noticed.tab.and_then(|tab| self.model.locate(tab));
        ws.map_or_else(
            || noticed.fallback.clone(),
            |(ws, _)| self.workspace_label(ws).to_string(),
        )
    }

    /// Tells of `noticed` being in `status`, in `words`: the event for scripts, its 🔔 entry and, with `banner`, the
    /// banner, whose click goes there.
    pub(crate) fn tell_notice(
        &mut self,
        noticed: &Noticed,
        status: Status,
        words: &Words,
        banner: bool,
        cx: &mut Context<Self>,
    ) {
        let name = self.notice_name(noticed);
        // Where and who, in the subtitle: the workspace's number (what ⌘1–⌘9 take you to), its group, the agent.
        let ws = noticed.tab.and_then(|tab| self.model.locate(tab));
        let ws = ws.map(|(ws, _)| ws);
        let group = ws.and_then(|ws| self.group_label(ws));
        let number = ws.and_then(|ws| self.workspace_number(ws)).unwrap_or(0);
        // Not at a terminal's command's ending: it has exited by then, and what `ps` last saw may be a child of it.
        let terminal = match noticed.who {
            Subject::Terminal(id) => Some(id),
            Subject::Agent(_) => None,
        };
        let agent = noticed.agent.as_deref();
        let agent = agent.filter(|_| terminal.is_none() || !words.always);
        let summary = notifier::banner_title(&name, &words.message);
        let subtitle = notifier::banner_subtitle(number, group.as_deref(), &name, agent);
        let posted = Event::Notification {
            title: &summary,
            body: &words.body,
        };
        self.emit_about(&posted, noticed.who, noticed.tab);
        self.note_notification(Entry {
            terminal,
            title: name,
            message: words.listed.clone(),
            status: Some(status),
            failed: words.failed,
            at: Instant::now(),
        });
        if banner {
            let about = match terminal {
                Some(_) => self.banner_about(terminal),
                None => noticed.tab.map(|tab| About::Tab {
                    run: native_notify::this_run(),
                    id: tab.0,
                }),
            };
            self.post_banner(summary, subtitle, words.body.clone(), about, cx);
        }
    }
}
