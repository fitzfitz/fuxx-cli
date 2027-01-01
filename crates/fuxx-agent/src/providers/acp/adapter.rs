//! The adapter: fuxx's `Translator` over a `fuxx_acp::AgentClient` (ACP's client, or Codex's). Agent lines go to the client; its events become
//! fuxx's `Event`s (a resume's replay gathered into one `History`, a tool call filled in by `ToolChanged`, each file a
//! call writes named once); fuxx's `Action`s become ACP actions. Owns: the ids fuxx shows for ACP's (asks, options).
//! Must not: name an agent, or do I/O (the tab writes `take_lines`).

use super::asks::{Ask, Lane, lane_controls};
use super::branching;
use super::catalog::{EFFORT, MODEL};
use super::drafts;
use super::own_calls::OwnCalls;
use super::tools::{OwnStep, activity, as_step, is_ours, kind_name, plain_output};
use crate::providers::{
    Action, Catalog, Compaction, Event, Past, Start, TodoItem, Tools, Translator,
};
use fuxx_acp::{
    AcpAction, AcpEvent, AgentClient, BranchAt, CompactionState, OpenOptions, PermKind,
    RESUME_NOTICE, SessionId, StopReason, ToolCall,
};
use std::collections::{HashMap, HashSet};

/// The error row for a line `agent_process` dropped as too long (its id is lost with it).
const OVERLONG: &str = "The agent sent a message over 8 MB; fuxx dropped it";
/// The notice when a reply reached the agent's length limit.
const CUT_OFF: &str = "The reply was cut off: it reached the agent's length limit";

pub(super) struct AcpTranslator {
    pub(super) client: Box<dyn AgentClient>,
    /// Lines to write, from what was read.
    pub(super) lines: Vec<String>,
    /// Open asks (permissions and questions), by the id fuxx shows.
    pub(super) asks: HashMap<String, Ask>,
    /// Subagents by lane: shown once their task is known (fuxx's lane carries it).
    pub(super) lanes: HashMap<String, Lane>,
    /// The agent's option ids for model and effort, once its menus are known.
    pub(super) options: HashMap<&'static str, String>,
    /// The start's model and effort, set once the options are known.
    pending: Vec<(&'static str, String)>,
    /// A resume's replay, gathered until the session has started.
    replay: Option<Vec<Past>>,
    /// Where the replay's messages can be cut: the id to show, by the agent's own.
    cuts: HashMap<String, String>,
    /// Each tool call as it stands, and the files it has named.
    pub(super) calls: HashMap<String, ToolCall>,
    pub(super) named: HashMap<String, HashSet<String>>,
    /// This run's number (`set_run`, 1 until told): the ids fuxx shows are unique across runs of
    /// a tab (I6).
    pub(super) run: u64,
    /// The session's mode has been said (I3).
    mode_said: bool,
    /// The agent's skills by name (Codex's `skills/list`): marked as skills in every catalog after it.
    skills: Vec<String>,
    /// What an action answered at once (a fresh session's `Cleared` when no turn runs; M11ay), given with the
    /// next decode.
    early: Vec<Event>,
    /// The agent's own background-shell reader (M11bj: Claude's), and its own folder (a shell's relative log).
    pub(super) signals: Option<Box<dyn crate::providers::ShellSignals>>,
    pub(super) agent_home: Option<std::path::PathBuf>,
    /// fuxx offers Rewind or Fork here: your messages are named by where they can be cut.
    pub(super) branches: bool,
    /// How the agent names fuxx's own tools.
    pub(super) own_step: Option<OwnStep>,
    /// Whether a call of those asks you.
    pub(super) own_calls: OwnCalls,
}

impl AcpTranslator {
    /// The options a client opens a session with, from fuxx's start.
    pub(super) fn options(start: &Start, suggestions: bool) -> OpenOptions {
        OpenOptions {
            cwd: start.cwd.clone(),
            resume: start.resume.clone().map(SessionId),
            branch: start.branch.as_ref().map(|b| BranchAt {
                session: SessionId(b.from.clone()),
                cursor: b.at.clone(),
            }),
            client_version: env!("CARGO_PKG_VERSION").to_string(),
            prompt_suggestions: suggestions,
            instructions: Some(fuxx_base::temp_files::INSTRUCTION.to_string()),
            tools: match &start.tools {
                Some(Tools::Server(server)) => Some(server.clone()),
                Some(Tools::File(_)) | None => None,
            },
        }
    }

    pub(super) fn new(mut client: Box<dyn AgentClient>, start: &Start) -> Self {
        if let Some(mode) = &start.mode {
            client.act(AcpAction::SetMode(mode.clone())); // held until the session opens
        }
        let pending = [(MODEL, &start.model), (EFFORT, &start.effort)]
            .into_iter()
            .filter_map(|(category, value)| value.clone().map(|v| (category, v)))
            .collect();
        AcpTranslator {
            client,
            lines: Vec::new(),
            asks: HashMap::new(),
            lanes: HashMap::new(),
            options: HashMap::new(),
            pending,
            replay: start.resume.is_some().then(Vec::new),
            cuts: HashMap::new(),
            calls: HashMap::new(),
            run: 1,
            mode_said: false,
            named: HashMap::new(),
            early: Vec::new(),
            skills: Vec::new(),
            signals: None,
            agent_home: None,
            branches: false,
            own_step: None,
            own_calls: OwnCalls::default(),
        }
    }

    fn map(&mut self, event: AcpEvent, out: &mut Vec<Event>) {
        match event {
            AcpEvent::Started { session, model } => {
                let cuts = std::mem::take(&mut self.cuts);
                if let Some(mut past) = self.replay.take().filter(|p| !p.is_empty()) {
                    branching::name_past(&mut past, cuts);
                    out.push(Event::History(past));
                }
                out.push(Event::Started {
                    conversation: session.0,
                    model,
                });
            }
            AcpEvent::Catalog(catalog) => {
                self.own_calls.mode_is(catalog.current_mode.as_deref());
                // Each ACP tab pins its own mode (I3): the session's, said once, not the shared catalog's.
                if !self.mode_said
                    && let Some(mode) = catalog.current_mode.clone()
                {
                    self.mode_said = true;
                    out.push(Event::Mode(mode));
                }
                out.push(Event::Catalog(self.catalog(&catalog)));
            }
            // Under the agent's own id until the replay is whole (`branching::name_past`).
            AcpEvent::PastUser { text, id } => {
                if let Some(past) = self.replay.as_mut() {
                    past.push(Past::You { text, id });
                }
            }
            AcpEvent::Cut { .. } if !self.branches => {}
            AcpEvent::Cut {
                message,
                session,
                cursor,
            } => {
                let id = branching::message_id(&session.0, cursor.as_deref());
                match self.replay {
                    // A place of its own wins over "the first": a replay can begin after a compaction.
                    Some(_) if cursor.is_none() => {
                        self.cuts.entry(message).or_insert(id);
                    }
                    Some(_) => {
                        self.cuts.insert(message, id);
                    }
                    None => out.push(Event::MessageNamed { message, id }),
                }
            }
            AcpEvent::BranchRefused(why) => out.push(Event::BranchRefused(why)),
            other => {
                let live = matches!(
                    other,
                    AcpEvent::Error(_) | AcpEvent::Notice(_) | AcpEvent::TurnFailed(_)
                );
                let events = self.convert(other);
                match self.replay.as_mut().filter(|_| !live) {
                    Some(past) => past.extend(events.into_iter().map(Past::Event)),
                    None => out.extend(events),
                }
            }
        }
    }

    /// One ACP event as fuxx's events: the plain ones mapped here, the ones that keep state (asks,
    /// lanes, calls, live changes) in a method each.
    fn convert(&mut self, event: AcpEvent) -> Vec<Event> {
        match event {
            // M11aw: the tab's Log in runs the first.
            AcpEvent::LoginMethods(methods) => vec![Event::LoginMethods(
                methods.into_iter().map(|m| m.command).collect(),
            )],
            // The tab says a failed resume itself (`BAD_RESUME_NOTICE`), when the session it gets is another.
            AcpEvent::Notice(text) if text == RESUME_NOTICE => vec![],
            AcpEvent::Notice(text) => vec![Event::Notice(text)],
            AcpEvent::Skills(names) => {
                self.skills = names.clone();
                vec![Event::Skills(names)]
            }
            AcpEvent::Cleared => self.cleared(),
            AcpEvent::Compaction { id, state } => vec![Event::Compaction {
                id,
                state: compaction(state),
            }],
            AcpEvent::Error(text) => vec![Event::Error(text)],
            AcpEvent::TextDelta {
                message,
                text,
                lane,
            } => vec![Event::TextDelta {
                message,
                text,
                parent: lane.map(|l| l.0),
            }],
            AcpEvent::MessageDone {
                message,
                text,
                lane,
            } => vec![Event::MessageDone {
                message,
                text,
                parent: lane.map(|l| l.0),
            }],
            AcpEvent::Applied {
                setting,
                value,
                refused,
            } => self.applied(&setting, value, refused.is_none()),
            AcpEvent::TurnDone { stop } => turn_done(&stop),
            AcpEvent::TurnFailed(text) => vec![Event::TurnDone {
                ok: false,
                message: Some(text),
            }],
            AcpEvent::ToolStarted(call) => self.tool_started(as_step(call, self.own_step)),
            AcpEvent::ToolUpdated(call) => self.tool_changed(as_step(call, self.own_step)),
            AcpEvent::ToolFinished { id, ok, output } => self.tool_finished(id.0, ok, output),
            AcpEvent::Plan(entries) => vec![Event::Todo(todos(entries))],
            e @ (AcpEvent::ShellStarted { .. }
            | AcpEvent::ShellEnded { .. }
            | AcpEvent::ShellLine { .. }
            | AcpEvent::AgentSignal { .. }) => self.shell_event(e),
            AcpEvent::Mode(mode) => {
                self.own_calls.mode_is(Some(&mode));
                vec![Event::Mode(mode)]
            }
            AcpEvent::Usage { used, size, cost } => vec![usage(used, size, cost)],
            AcpEvent::Suggestion(text) => vec![Event::Suggestion(text)],
            AcpEvent::RateLimit(w) => vec![Event::RateLimit(rate_limit(w))],
            AcpEvent::Permission(ask) => self.ask_permission(ask),
            AcpEvent::Question(ask) => self.ask_questions(ask),
            AcpEvent::SubagentStarted {
                lane,
                title,
                kind,
                cancel,
            } => {
                self.lanes.insert(lane.0, Lane::new(title, kind, cancel));
                vec![]
            }
            AcpEvent::SubagentTask { lane, text } => {
                self.show_lane(&lane.0, text).into_iter().collect()
            }
            AcpEvent::SubagentEnded { lane, stop } => self.subagent_ended(lane.0, &stop),
            AcpEvent::SubagentResumed { lane } => {
                let stop = self.lanes.get(&lane.0).is_some_and(|l| l.cancel);
                vec![Event::SubagentResumed {
                    id: lane.0,
                    controls: lane_controls(stop),
                    said: None,
                }]
            }
            // Thinking isn't shown (the stream translators drop it too); a subagent's reply reaches the main agent's
            // own tool row; the rest is handled in `map`.
            AcpEvent::Thought { .. }
            | AcpEvent::SubagentReply { .. }
            | AcpEvent::Started { .. }
            | AcpEvent::Catalog(_)
            | AcpEvent::PastUser { .. }
            | AcpEvent::Cut { .. }
            | AcpEvent::BranchRefused(_) => {
                vec![]
            }
        }
    }

    /// A fresh session (M11ay `/new`, `/clear`): what was open belongs to the old conversation.
    fn cleared(&mut self) -> Vec<Event> {
        self.asks.clear();
        self.lanes.clear();
        self.calls.clear();
        self.named.clear();
        vec![Event::Cleared]
    }

    /// C2: the tab waits for each live change it asked for to be confirmed or refused; one it
    /// didn't ask for (another config option) says nothing.
    fn applied(&mut self, setting: &fuxx_acp::Applied, value: String, ok: bool) -> Vec<Event> {
        if *setting == fuxx_acp::Applied::Mode {
            self.own_calls.mode_answered(&value);
        }
        let kind = match setting {
            fuxx_acp::Applied::Mode => Some(crate::providers::ChangeKind::Mode),
            fuxx_acp::Applied::Config(o) if self.options.get(MODEL) == Some(o) => {
                Some(crate::providers::ChangeKind::Model)
            }
            fuxx_acp::Applied::Config(o) if self.options.get(EFFORT) == Some(o) => {
                Some(crate::providers::ChangeKind::Effort)
            }
            fuxx_acp::Applied::Config(_) => None,
        };
        kind.map(|kind| Event::Applied { kind, value, ok })
            .into_iter()
            .collect()
    }

    /// A tool call ends. A finished call is forgotten: its content (whole files, for an edit)
    /// isn't kept for the session.
    fn tool_finished(&mut self, id: String, ok: bool, output: Option<String>) -> Vec<Event> {
        let output = output.map(|o| plain_output(&o));
        self.named.remove(&id);
        let activity = self
            .calls
            .remove(&id)
            .map(|call| activity(&call, Some((ok, output.as_deref()))));
        let told = self.signals_result(&id, output.as_deref());
        let mut events = vec![Event::ToolFinished {
            id: id.clone(),
            ok,
            summary: String::new(),
            output,
        }];
        events.extend(told);
        events.extend(activity.map(|activity| Event::Activity { id, activity }));
        events
    }

    /// The agent asks to run a tool: a permission card, under an id of this run. One of fuxx's own in Auto is allowed
    /// at once, with no card (`OwnCalls`); its step still shows in the chat.
    fn ask_permission(&mut self, ask: fuxx_acp::PermissionAsk) -> Vec<Event> {
        if self.own_calls.allowed() && is_ours(&ask.call, self.own_step) {
            let allow = AcpAction::Allow { ask: ask.ask };
            self.lines.extend(self.client.act(allow).lines);
            return vec![];
        }
        let id = format!("{}.{}", self.run, ask.ask);
        self.asks
            .insert(id.clone(), Ask::Permission(ask.ask.clone()));
        let call = as_step(ask.call, self.own_step);
        let always = ask
            .options
            .iter()
            .find(|o| o.kind == PermKind::AllowAlways)
            .map(|o| o.name.clone());
        vec![Event::Permission {
            id,
            tool: kind_name(&call.kind),
            what: call.title.clone(),
            detail: call.raw_input.clone().unwrap_or_default(),
            always,
            about: None,
            by: None,
            plan: drafts::plan(&call),
        }]
    }

    /// The agent asks you questions (a form): a question card, under an id of this run.
    fn ask_questions(&mut self, ask: fuxx_acp::QuestionAsk) -> Vec<Event> {
        let id = format!("{}.{}", self.run, ask.ask);
        let only = ask.questions.len() == 1;
        let questions = ask
            .questions
            .iter()
            .map(|q| drafts::question(q, &ask.message, only))
            .collect();
        self.asks
            .insert(id.clone(), Ask::Question(ask.ask, ask.questions));
        vec![Event::Question {
            id,
            questions,
            by: None,
        }]
    }

    /// A subagent ends: its lane shown first if it wasn't yet, then its end.
    fn subagent_ended(&mut self, lane: String, stop: &StopReason) -> Vec<Event> {
        let mut events: Vec<Event> = self.show_lane(&lane, String::new()).into_iter().collect();
        events.push(Event::SubagentEnded {
            id: lane,
            end: drafts::lane_end(stop),
        });
        events
    }

    /// fuxx's catalog from the session's menus; the option ids for model and effort are kept, and a start's model
    /// and effort set now that they're known.
    fn catalog(&mut self, c: &fuxx_acp::Catalog) -> Catalog {
        for category in [MODEL, EFFORT] {
            if let Some(option) = c
                .options
                .iter()
                .find(|o| o.category.as_deref() == Some(category))
            {
                self.options.insert(category, option.id.clone());
            }
        }
        for (category, value) in std::mem::take(&mut self.pending) {
            match self.options.get(category) {
                Some(option) => {
                    let set = AcpAction::SetConfig {
                        option: option.clone(),
                        value,
                    };
                    self.lines.extend(self.client.act(set).lines);
                }
                None => self.pending.push((category, value)),
            }
        }
        let mut catalog = super::catalog::app_catalog(c);
        for command in &mut catalog.commands {
            if self.skills.contains(&command.name) {
                command.kind = crate::providers::CommandKind::Skill;
            }
        }
        catalog
    }
}

impl Translator for AcpTranslator {
    fn set_run(&mut self, run: u64) {
        self.run = run;
    }

    fn hello(&mut self) -> Vec<String> {
        self.client.hello()
    }

    fn decode(&mut self, line: &str) -> Vec<Event> {
        if line.trim() == crate::agent_process::OVERLONG_MARKER {
            return vec![Event::Error(OVERLONG.into())];
        }
        let output = self.client.on_line(line);
        self.lines.extend(output.lines);
        let mut events = std::mem::take(&mut self.early);
        for event in output.events {
            self.map(event, &mut events);
        }
        events
    }

    fn encode(&mut self, action: &Action) -> Vec<String> {
        let Some(action) = self.action(action) else {
            return Vec::new();
        };
        let output = self.client.act(action);
        let mut early = Vec::new();
        for event in output.events {
            self.map(event, &mut early);
        }
        self.early.extend(early);
        output.lines
    }

    fn take_lines(&mut self) -> Vec<String> {
        std::mem::take(&mut self.lines)
    }

    fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.early)
    }
}

/// A compaction's state as fuxx says it.
fn compaction(state: CompactionState) -> Compaction {
    match state {
        CompactionState::Running => Compaction::Running,
        CompactionState::Done => Compaction::Done,
        CompactionState::Failed(why) => Compaction::Failed(why),
        CompactionState::Stopped => Compaction::Stopped,
    }
}

/// A turn's end: one cut short says how first; a refusal is a failed turn.
fn turn_done(stop: &StopReason) -> Vec<Event> {
    let said = match stop {
        StopReason::MaxTokens => Some(CUT_OFF.to_string()),
        StopReason::Other(reason) => Some(format!("The turn ended: {reason}")),
        _ => None,
    };
    let refused = *stop == StopReason::Refusal;
    let mut events: Vec<Event> = said.map(Event::Notice).into_iter().collect();
    events.push(Event::TurnDone {
        ok: !refused,
        message: refused.then(|| "The agent declined".to_string()),
    });
    events
}

/// The agent's plan as fuxx's todo list.
fn todos(entries: Vec<fuxx_acp::PlanEntry>) -> Vec<TodoItem> {
    entries.into_iter().map(TodoItem::from).collect()
}

/// The context used of its size (rounded, at most 100 %) and the cost in US dollars.
fn usage(used: u64, size: u64, cost: Option<fuxx_acp::Cost>) -> Event {
    Event::Usage {
        context_pct: (size > 0).then(|| ((used * 100 + size / 2) / size).min(100) as u8),
        cost_usd: cost.filter(|c| c.currency == "USD").map(|c| c.amount),
    }
}

/// A usage limit as fuxx says it.
fn rate_limit(w: fuxx_acp::RateWindow) -> crate::providers::RateLimit {
    crate::providers::RateLimit {
        limit: w.limit,
        state: match w.state {
            fuxx_acp::LimitStatus::Fine => crate::providers::LimitState::Fine,
            fuxx_acp::LimitStatus::Close => crate::providers::LimitState::Close,
            fuxx_acp::LimitStatus::Reached => crate::providers::LimitState::Reached,
        },
        resets_at: w.resets_at,
        used_pct: w.used_pct,
    }
}
