//! What one status change does (Arch 3d): a terminal and an agent tab over every pair of statuses, looked at or not,
//! as news, quietly and replayed; compared with `tests/recorded/status-facts.txt`, written from the code before the
//! one status fact. Must not: draw; how a status looks is the chrome scenes'.

use std::time::{Duration, Instant};

use super::chrome::{claude_beside_api_and_agent, index_of, on_ws};
use super::*;
use crate::activity::Kind as Logged;
use crate::agent_tab::{AgentTab, AgentTabEvent};
use crate::terminal_layout::TerminalLayout;
use crate::terminal_view::TerminalEvent;
use crate::workspace::Workspace;
use fuxx_term::command_name::{Change, Ending, Finished};
use fuxx_term::procs::ProgramState;
use fuxx_term::status::{Status, age_label};
use fuxx_text::live_lines::Who;
use fuxx_workspace::model::TabId;
use gpui::Entity;

/// This file, as `file!()` gives it (repo-relative under cargo): `registry::AREAS` pairs it with
/// `SCENES`, so `--changed` runs these scenes when this file changes.
pub(super) const FILE: &str = file!();

/// This area's scenes (`registry.rs` runs them in its `ORDER`).
pub(super) const SCENES: &[Scene] = &[Scene {
    name: "status-facts",
    run: status_facts,
    themes: Themes::One,
    serial: false,
    kind: Kind::State,
    sources: &[
        "crates/fuxx/src/status_change/",
        "crates/fuxx/src/workspace.rs",
        "crates/fuxx/src/workspace_agent.rs",
        "crates/fuxx/src/workspace_api.rs",
        "crates/fuxx/src/workspace_command.rs",
        "crates/fuxx/src/notifier.rs",
        "crates/fuxx/src/activity.rs",
        "crates/fuxx-text/src/edit_ledger.rs",
    ],
}];

const STATUSES: [Status; 4] = [Status::Idle, Status::Working, Status::Waiting, Status::Done];

/// Where you are: at the tab, at another tab, or at another app with the tab in front.
const PLACES: [&str; 3] = ["front", "behind", "away"];

/// How long the status before had lasted, unless a case says otherwise.
const LONG: u64 = 5 * 60 + 10;
const SHORT: u64 = 5;

/// Which of the two a case is about.
#[derive(Clone, Copy, PartialEq)]
enum Kin {
    Terminal,
    Agent,
}

/// What reaches the workspace.
#[derive(Clone)]
enum Report {
    /// The terminal's tracker, or the agent's conversation, live.
    Told(Status),
    /// A terminal's, with nothing said (an SSH session held).
    Quiet(Status),
    /// An agent's, from its history.
    Replayed(Status),
    /// The end mark of a terminal's command.
    Ended(Finished),
    /// An agent's background shell.
    ShellEnded(bool),
}

struct Facts {
    window: AnyWindowHandle,
    ws: Entity<Workspace>,
    terminal: u64,
    terminal_tab: TabId,
    agent_tab: TabId,
    agent: Entity<AgentTab>,
    out: String,
    /// Last: it checks as it goes that the rest was let go.
    cx: ShotApp,
}

fn status_facts() {
    let (mut cx, window, ws, (agent_tab, agent), _) = claude_beside_api_and_agent();
    let api = index_of(&cx, &ws, "api");
    let (terminal, terminal_tab, view) = cx.read(|cx| {
        let ws = ws.read(cx);
        let s = &ws.sessions.items()[api];
        let tab = ws.model.terminal_tab(s.id).expect("placed");
        (s.id, tab, s.view.clone())
    });
    on_ws(&mut cx, window, &ws, |_, _, cx| {
        view.update(cx, |v, cx| {
            v.shot_output("\r\nDo you want to proceed?\r\n", cx)
        })
    });
    drop(view);
    let mut facts = Facts {
        cx,
        window,
        ws,
        terminal,
        terminal_tab,
        agent_tab,
        agent,
        out: String::new(),
    };
    facts.every_pair();
    facts.by_length_and_words();
    facts.endings();
    facts.while_restoring();
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/recorded/status-facts.txt"
    );
    let recorded = std::fs::read_to_string(path).expect("the recording");
    for (now, recorded) in facts.out.lines().zip(recorded.lines()) {
        assert_eq!(now, recorded, "a status change does what it did");
    }
    assert_eq!(facts.out.lines().count(), recorded.lines().count());
}

impl Facts {
    fn every_pair(&mut self) {
        type Say = fn(Status) -> Report;
        let ways: [(Kin, Say); 4] = [
            (Kin::Terminal, Report::Told),
            (Kin::Terminal, Report::Quiet),
            (Kin::Agent, Report::Told),
            (Kin::Agent, Report::Replayed),
        ];
        for (who, say) in ways {
            for place in PLACES {
                self.go(who, place);
                for from in STATUSES {
                    for to in STATUSES {
                        self.case(who, place, from, LONG, say(to));
                    }
                }
            }
        }
    }

    /// A short run is no banner; a terminal's notification names the command that runs there and what its title says.
    fn by_length_and_words(&mut self) {
        for who in [Kin::Terminal, Kin::Agent] {
            self.go(who, "behind");
            let done = Report::Told(Status::Done);
            self.case(who, "behind", Status::Working, SHORT, done.clone());
            self.titled(Some("Fix the date check"), None);
            self.case(who, "behind", Status::Working, LONG, done.clone());
            self.titled(Some("Fix the date check"), Some("claude --resume"));
            self.case(who, "behind", Status::Working, LONG, done);
            let asks = Report::Told(Status::Waiting);
            self.case(who, "behind", Status::Working, LONG, asks);
            self.titled(None, None);
        }
    }

    fn endings(&mut self) {
        let ended = |ending, ran| {
            Report::Ended(Finished {
                short: Some("pnpm test".into()),
                ending,
                ran: Duration::from_secs(ran),
            })
        };
        for place in PLACES {
            self.go(Kin::Terminal, place);
            for from in STATUSES {
                for report in [
                    ended(Ending::Done, 8),
                    ended(Ending::Failed(3), 8),
                    ended(Ending::Done, 1),
                ] {
                    self.case(Kin::Terminal, place, from, LONG, report);
                }
            }
            self.go(Kin::Agent, place);
            for failed in [false, true] {
                let ended = Report::ShellEnded(failed);
                self.case(Kin::Agent, place, Status::Working, LONG, ended);
            }
        }
    }

    /// The last run's tabs coming back are nobody's news.
    fn while_restoring(&mut self) {
        for who in [Kin::Terminal, Kin::Agent] {
            self.go(who, "behind");
            self.out += "restoring: ";
            self.ws_do(|ws| ws.restoring = true);
            let done = Report::Told(Status::Done);
            self.case(who, "behind", Status::Working, LONG, done);
            self.ws_do(|ws| ws.restoring = false);
        }
    }

    fn ws_do(&mut self, f: impl FnOnce(&mut Workspace)) {
        on_ws(&mut self.cx, self.window, &self.ws, |ws, _, _| f(ws));
    }

    fn titled(&mut self, title: Option<&str>, command: Option<&str>) {
        let id = self.terminal;
        let (title, command) = (title.map(Into::into), command.map(Into::into));
        self.ws_do(|ws| {
            let at = ws.index_of(id).expect("open");
            let s = ws.sessions.get_mut(at).expect("open");
            (s.title, s.command) = (title, command);
        });
    }

    /// You go to `who`'s tab, or to the other one.
    fn go(&mut self, who: Kin, place: &str) {
        let at_terminal = (who == Kin::Terminal) == (place != "behind");
        let tab = if at_terminal {
            self.terminal_tab
        } else {
            self.agent_tab
        };
        on_ws(&mut self.cx, self.window, &self.ws, |ws, window, cx| {
            ws.select_tab(tab, window, cx)
        });
        self.cx.run_until_parked();
    }

    /// `who` in `from` for `secs`, with nothing told yet; then `report`; then a line of all it did.
    fn case(&mut self, who: Kin, place: &str, from: Status, secs: u64, report: Report) {
        let (id, tab, agent_tab) = (self.terminal, self.terminal_tab, self.agent_tab);
        let about = if who == Kin::Terminal { tab } else { agent_tab };
        on_ws(&mut self.cx, self.window, &self.ws, |ws, _, cx| {
            ws.window_active = place != "away";
            ws.programs
                .set_for_shots(id, ProgramState::Running("claude".into()));
            let since = Instant::now() - Duration::from_secs(secs);
            let at = ws.index_of(id).expect("open");
            let s = ws.sessions.get_mut(at).expect("open");
            (s.standing.status, s.standing.since, s.standing.pop) = (from, since, None);
            (s.question, s.done_bannered, s.end_told) = (None, false, false);
            s.activity = Default::default();
            let slot = ws.agents.slot_mut(agent_tab).expect("open");
            (slot.standing.status, slot.standing.since, slot.standing.pop) = (from, since, None);
            slot.question = Some("Claude wants to run: ls".into());
            slot.activity = Default::default();
            if from == Status::Done {
                ws.done_unseen.insert(about);
            } else {
                ws.done_unseen.remove(&about);
            }
            ws.shot_events.clear();
            ws.shot_banners.clear();
            ws.notifications = Default::default();
            // A span is open while it works, as the change to Working left it.
            crate::edit_ledger_global::init(cx);
            if from == Status::Working {
                let (row, _) = ws.model.locate(about).expect("placed");
                let key = match who {
                    Kin::Terminal => id,
                    Kin::Agent => fuxx_text::edit_ledger::agent_key(
                        ws.agents.slot(agent_tab).expect("an agent tab").id,
                    ),
                };
                let mark = crate::edit_ledger_global::agent_mark_for("claude");
                crate::edit_ledger_global::update(cx, |l, now| {
                    l.working(row, mark, key, true, now)
                });
            }
        });
        let said = self.report(who, report);
        self.cx.run_until_parked();
        let name = if who == Kin::Terminal {
            "terminal"
        } else {
            "agent"
        };
        let did = self.did(who, about);
        self.out += &format!("{name} {place} {} {said}: {did}\n", from.as_str());
    }

    fn report(&mut self, who: Kin, report: Report) -> String {
        let (id, agent) = (self.terminal, self.agent.clone());
        let said = match &report {
            Report::Told(to) => format!("-> {}", to.as_str()),
            Report::Quiet(to) => format!("-> {} quietly", to.as_str()),
            Report::Replayed(to) => format!("-> {} replayed", to.as_str()),
            Report::Ended(fin) => format!("ended {}", fin.listed()),
            Report::ShellEnded(failed) => format!("shell ended, failed {failed}"),
        };
        on_ws(&mut self.cx, self.window, &self.ws, move |ws, _, cx| {
            let at = ws.index_of(id).expect("open");
            let view = ws.sessions.items()[at].view.clone();
            let terminal = |event, cx: &mut gpui::App| view.update(cx, |_, cx| cx.emit(event));
            match (who, report) {
                (Kin::Terminal, Report::Told(to)) => terminal(TerminalEvent::StatusChanged(to), cx),
                (_, Report::Quiet(to)) => ws.set_status(at, to, false, cx),
                (_, Report::Ended(fin)) => terminal(TerminalEvent::Command(Change::Ended(fin)), cx),
                (_, report) => agent.update(cx, |_, cx| {
                    cx.emit(match report {
                        Report::Replayed(status) => AgentTabEvent::Status {
                            status,
                            live: false,
                        },
                        Report::Told(status) => AgentTabEvent::Status { status, live: true },
                        Report::ShellEnded(failed) => AgentTabEvent::ShellEnded {
                            words: "pnpm dev \u{b7} exit 1".into(),
                            failed,
                        },
                        Report::Quiet(_) | Report::Ended(_) => unreachable!("a terminal's"),
                    })
                }),
            }
        });
        said
    }

    fn did(&self, who: Kin, about: TabId) -> String {
        self.cx.read(|cx| {
            let ws = self.ws.read(cx);
            let mut did: Vec<String> = Vec::new();
            for line in &ws.shot_events {
                let mut event: serde_json::Value = serde_json::from_str(line).expect("an event");
                event.as_object_mut().expect("an object").remove("ts");
                did.push(format!("event {event}"));
            }
            for e in ws.notifications.newest_first() {
                let about = e.terminal.map(|id| format!("s{id}"));
                let status = e.status.map(Status::as_str);
                did.push(format!(
                    "listed {:?} {:?} {status:?} failed {} about {about:?}",
                    e.title, e.message, e.failed
                ));
            }
            did.extend(ws.shot_banners.iter().map(|b| format!("banner {b:?}")));
            let slot = ws.agents.slot(self.agent_tab).expect("an agent tab");
            let s = &ws.sessions.items()[ws.index_of(self.terminal).expect("open")];
            let (activity, status, since, pop, question) = match who {
                Kin::Terminal => (
                    &s.activity,
                    s.standing.status,
                    s.standing.since,
                    s.standing.pop,
                    &s.question,
                ),
                Kin::Agent => (
                    &slot.activity,
                    slot.standing.status,
                    slot.standing.since,
                    slot.standing.pop,
                    &slot.question,
                ),
            };
            for entry in activity.newest_first() {
                did.push(match &entry.kind {
                    Logged::Status {
                        status,
                        lasted,
                        question,
                    } => format!(
                        "logged {} after {} {question:?}",
                        status.as_str(),
                        age_label(*lasted)
                    ),
                    other => format!("logged {other:?}"),
                });
            }
            let (row, _) = ws.model.locate(about).expect("placed");
            let soon = Instant::now() + Duration::from_millis(1);
            let ledger = crate::edit_ledger_global::ledger(cx).expect("set");
            let (by, _, _) = ledger.decide(std::path::Path::new("/w/x"), Some(row), soon, soon);
            for (mark, on) in [
                ("fresh", since.elapsed() < Duration::from_secs(4)),
                ("pops", pop.is_some()),
                ("unseen", ws.done_unseen.contains(&about)),
                ("span open", matches!(by, Who::Agent(_))),
                ("bannered", who == Kin::Terminal && s.done_bannered),
                ("end told", who == Kin::Terminal && s.end_told),
            ] {
                if on {
                    did.push(mark.into());
                }
            }
            did.push(format!("now {}, question {question:?}", status.as_str()));
            did.join("; ")
        })
    }
}
