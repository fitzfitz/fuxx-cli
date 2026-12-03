//! The adapter: fuxx's `Translator` over a `fuxx_acp::AcpClient`. Agent lines go to the client; its events become
//! fuxx's `Event`s (a resume's replay gathered into one `History`, a tool call filled in by `ToolChanged`, each file a
//! call writes named once); fuxx's `Action`s become ACP actions. Owns: the ids fuxx shows for ACP's (asks, options).
//! Must not: name an agent, or do I/O (the tab writes `take_lines`).

use super::asks::{Ask, Lane};
use super::catalog::{EFFORT, MODEL};
use super::drafts;
use super::tools::{activity, detail, edit_text, kind_name};
use crate::providers::{
    Action, Catalog, EditText, Event, LaneControls, Past, Start, TodoItem, TodoState, Translator,
};
use fuxx_acp::{
    AcpAction, AcpClient, AcpEvent, AcpProfile, ImageBlock, OpenOptions, PermKind, PlanState,
    RESUME_NOTICE, SessionId, StopReason, ToolCall, ToolContent,
};
use std::collections::{HashMap, HashSet};

/// Runs so far, for ids unique across runs (I6).
static RUNS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// The error row for a line `agent_process` dropped as too long (its id is lost with it).
const OVERLONG: &str = "The agent sent a message over 8 MB; fuxx dropped it";

pub(super) struct AcpTranslator {
    client: AcpClient,
    /// Lines to write, from what was read.
    lines: Vec<String>,
    /// Open asks (permissions and questions), by the id fuxx shows.
    pub(super) asks: HashMap<String, Ask>,
    /// Subagents by lane: shown once their task is known (fuxx's lane carries it).
    pub(super) lanes: HashMap<String, Lane>,
    /// The agent's option ids for model and effort, once its menus are known.
    options: HashMap<&'static str, String>,
    /// The start's model and effort, set once the options are known.
    pending: Vec<(&'static str, String)>,
    /// A resume's replay, gathered until the session has started.
    replay: Option<Vec<Past>>,
    /// Each tool call as it stands, and the files it has named.
    calls: HashMap<String, ToolCall>,
    named: HashMap<String, HashSet<String>>,
    /// This run's number: the ids fuxx shows are unique across runs of a tab (I6).
    run: u64,
    /// The session's mode has been said (I3).
    mode_said: bool,
}

impl AcpTranslator {
    pub(super) fn new(profile: &'static dyn AcpProfile, start: &Start) -> Self {
        let mut client = AcpClient::new(
            profile,
            OpenOptions {
                cwd: start.cwd.clone(),
                resume: start.resume.clone().map(SessionId),
                client_version: env!("CARGO_PKG_VERSION").to_string(),
            },
        );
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
            calls: HashMap::new(),
            run: RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            mode_said: false,
            named: HashMap::new(),
        }
    }

    fn map(&mut self, event: AcpEvent, out: &mut Vec<Event>) {
        match event {
            AcpEvent::Started { session, model } => {
                if let Some(past) = self.replay.take().filter(|p| !p.is_empty()) {
                    out.push(Event::History(past));
                }
                out.push(Event::Started {
                    conversation: session.0,
                    model,
                });
            }
            AcpEvent::Catalog(catalog) => {
                // Each ACP tab pins its own mode (I3): the session's, said once, not the shared catalog's.
                if !self.mode_said
                    && let Some(mode) = catalog.current_mode.clone()
                {
                    self.mode_said = true;
                    out.push(Event::Mode(mode));
                }
                out.push(Event::Catalog(self.catalog(&catalog)));
            }
            AcpEvent::PastUser(text) => {
                if let Some(past) = self.replay.as_mut() {
                    past.push(Past::You { text, id: None });
                }
            }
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

    fn convert(&mut self, event: AcpEvent) -> Vec<Event> {
        match event {
            // The tab says a failed resume itself (`BAD_RESUME_NOTICE`), when the session it gets is another.
            AcpEvent::Notice(text) if text == RESUME_NOTICE => vec![],
            AcpEvent::Notice(text) => vec![Event::Notice(text)],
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
            // C2: the tab waits for each live change it asked for to be confirmed or refused.
            AcpEvent::Applied {
                setting,
                value,
                refused,
            } => {
                let kind = match &setting {
                    fuxx_acp::Applied::Mode => Some(crate::providers::ChangeKind::Mode),
                    fuxx_acp::Applied::Config(o) if self.options.get(MODEL) == Some(o) => {
                        Some(crate::providers::ChangeKind::Model)
                    }
                    fuxx_acp::Applied::Config(o) if self.options.get(EFFORT) == Some(o) => {
                        Some(crate::providers::ChangeKind::Effort)
                    }
                    fuxx_acp::Applied::Config(_) => None,
                };
                kind.map(|kind| Event::Applied {
                    kind,
                    value,
                    ok: refused.is_none(),
                })
                .into_iter()
                .collect()
            }
            AcpEvent::TurnDone { stop } => {
                let refused = stop == StopReason::Refusal;
                vec![Event::TurnDone {
                    ok: !refused,
                    message: refused.then(|| "The agent declined".to_string()),
                }]
            }
            AcpEvent::TurnFailed(text) => vec![Event::TurnDone {
                ok: false,
                message: Some(text),
            }],
            AcpEvent::ToolStarted(call) => self.tool_started(call),
            AcpEvent::ToolUpdated(call) => self.tool_changed(call),
            AcpEvent::ToolFinished { id, ok, output } => {
                let activity = self
                    .calls
                    .get(&id.0)
                    .map(|call| activity(call, ok, output.as_deref()));
                let mut events = vec![Event::ToolFinished {
                    id: id.0.clone(),
                    ok,
                    summary: String::new(),
                    output,
                }];
                events.extend(activity.map(|activity| Event::Activity { id: id.0, activity }));
                events
            }
            AcpEvent::Plan(entries) => vec![Event::Todo(
                entries
                    .into_iter()
                    .map(|e| TodoItem {
                        text: e.text,
                        state: match e.state {
                            PlanState::Done => TodoState::Done,
                            PlanState::Active => TodoState::Active,
                            PlanState::Pending => TodoState::Pending,
                        },
                    })
                    .collect(),
            )],
            AcpEvent::Mode(mode) => vec![Event::Mode(mode)],
            AcpEvent::Usage { used, size, cost } => vec![Event::Usage {
                context_pct: (size > 0).then(|| ((used * 100 + size / 2) / size).min(100) as u8),
                cost_usd: cost.filter(|c| c.currency == "USD").map(|c| c.amount),
            }],
            AcpEvent::Suggestion(text) => vec![Event::Suggestion(text)],
            AcpEvent::RateLimit(w) => vec![Event::RateLimit(crate::providers::RateLimit {
                limit: w.limit,
                state: match w.state {
                    fuxx_acp::LimitStatus::Fine => crate::providers::LimitState::Fine,
                    fuxx_acp::LimitStatus::Close => crate::providers::LimitState::Close,
                    fuxx_acp::LimitStatus::Reached => crate::providers::LimitState::Reached,
                },
                resets_at: w.resets_at,
                used_pct: w.used_pct,
            })],
            AcpEvent::Permission(ask) => {
                let id = format!("{}.{}", self.run, ask.ask);
                self.asks
                    .insert(id.clone(), Ask::Permission(ask.ask.clone()));
                let always = ask
                    .options
                    .iter()
                    .find(|o| o.kind == PermKind::AllowAlways)
                    .map(|o| o.name.clone());
                vec![Event::Permission {
                    id,
                    tool: kind_name(&ask.call.kind),
                    what: ask.call.title.clone(),
                    detail: ask.call.raw_input.clone().unwrap_or_default(),
                    always,
                    about: None,
                    by: None,
                    plan: drafts::plan(&ask.call),
                }]
            }
            AcpEvent::Question(ask) => {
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
            AcpEvent::SubagentStarted {
                lane,
                title,
                kind,
                cancel,
            } => {
                self.lanes.insert(
                    lane.0,
                    Lane {
                        title,
                        kind,
                        cancel,
                        shown: false,
                    },
                );
                vec![]
            }
            AcpEvent::SubagentTask { lane, text } => {
                self.show_lane(&lane.0, text).into_iter().collect()
            }
            AcpEvent::SubagentEnded { lane, stop } => {
                let mut events: Vec<Event> =
                    self.show_lane(&lane.0, String::new()).into_iter().collect();
                events.push(Event::SubagentEnded {
                    id: lane.0,
                    end: drafts::lane_end(&stop),
                });
                events
            }
            AcpEvent::SubagentResumed { lane } => {
                let stop = self.lanes.get(&lane.0).is_some_and(|l| l.cancel);
                vec![Event::SubagentResumed {
                    id: lane.0,
                    controls: LaneControls {
                        stop,
                        ..LaneControls::default()
                    },
                    said: None,
                }]
            }
            // Thinking isn't shown (the stream translators drop it too); a subagent's reply reaches the main agent's
            // own tool row; the rest is handled in `map`.
            AcpEvent::Thought { .. }
            | AcpEvent::SubagentReply { .. }
            | AcpEvent::Started { .. }
            | AcpEvent::Catalog(_)
            | AcpEvent::PastUser(_) => {
                vec![]
            }
        }
    }

    fn tool_started(&mut self, call: ToolCall) -> Vec<Event> {
        let id = call.id.0.clone();
        let (writes, texts) = self.new_writes(&call);
        // A lane no task named yet (agy's) is shown before the first call that runs in it.
        let lane = call
            .parent
            .as_ref()
            .and_then(|lane| self.show_lane(&lane.0, String::new()));
        let mut events: Vec<Event> = lane.into_iter().collect();
        events.extend([
            Event::ToolStarted {
                id: id.clone(),
                name: kind_name(&call.kind),
                summary: call.title.clone(),
                parent: call.parent.as_ref().map(|lane| lane.0.clone()),
                detail: detail(&call),
                writes,
                texts,
            },
            Event::Activity {
                id: id.clone(),
                activity: activity(&call, true, None),
            },
        ]);
        self.calls.insert(id, call);
        events
    }

    fn tool_changed(&mut self, call: ToolCall) -> Vec<Event> {
        let (writes, texts) = self.new_writes(&call);
        let event = Event::ToolChanged {
            id: call.id.0.clone(),
            summary: Some(call.title.clone()),
            detail: detail(&call),
            writes,
            texts,
            parent: call.parent.as_ref().map(|lane| lane.0.clone()),
        };
        self.calls.insert(call.id.0.clone(), call);
        vec![event]
    }

    /// The files `call` writes that it hadn't named yet, and what it puts in them.
    fn new_writes(&mut self, call: &ToolCall) -> (Vec<String>, Vec<EditText>) {
        let named = self.named.entry(call.id.0.clone()).or_default();
        let mut writes = Vec::new();
        let mut texts = Vec::new();
        for content in &call.content {
            if let ToolContent::Diff { path, old, new } = content {
                let path = path.display().to_string();
                if named.insert(path.clone()) {
                    writes.push(path);
                    texts.push(edit_text(old.as_deref(), new));
                }
            }
        }
        (writes, texts)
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
        super::catalog::app_catalog(c)
    }

    fn action(&mut self, action: &Action) -> Option<AcpAction> {
        Some(match action {
            Action::Send { text, images, .. } => AcpAction::Send {
                text: text.clone(),
                images: images
                    .iter()
                    .map(|p| ImageBlock {
                        mime_type: p.media_type.to_string(),
                        data: p.data.to_string(),
                        path: String::new(),
                    })
                    .collect(),
            },
            Action::Allow { id } => AcpAction::Allow {
                ask: self.permission(id)?,
            },
            Action::AlwaysAllow { id } => AcpAction::AlwaysAllow {
                ask: self.permission(id)?,
            },
            Action::Deny { id, .. } => match self.asks.remove(id)? {
                Ask::Permission(ask) => AcpAction::Deny { ask },
                Ask::Question(ask, _) => AcpAction::Skip { ask },
            },
            Action::Answer { id, answers } => match self.asks.remove(id)? {
                Ask::Question(ask, questions) => AcpAction::Answer {
                    ask,
                    answers: drafts::answers(&questions, answers),
                },
                Ask::Permission(_) => return None,
            },
            Action::Interrupt => AcpAction::Interrupt,
            Action::StopSubagent { lane } => AcpAction::StopSubagent {
                lane: SessionId(lane.clone()),
            },
            Action::SetMode { mode } => AcpAction::SetMode(mode.clone()),
            Action::SetModel { model } => AcpAction::SetConfig {
                option: self.options.get(MODEL)?.clone(),
                value: model.clone(),
            },
            Action::SetEffort { effort } => AcpAction::SetConfig {
                option: self.options.get(EFFORT)?.clone(),
                value: effort.clone(),
            },
            // The closing bar's "Ask Main about it" on a lane: a message to the main agent naming the subagent (I5;
            // the same words as agy's stream translator).
            Action::About {
                label, text, live, ..
            } => {
                let state = if *live {
                    "which is still working"
                } else {
                    "which has finished"
                };
                let label = label.replace('"', "'").replace('\n', " ");
                AcpAction::Send {
                    text: format!("About your subagent \"{label}\", {state}:\n\n{text}"),
                    images: Vec::new(),
                }
            }
            // Not offered over ACP (gaps in note 95): `Provider` says so, so the tab never sends them.
            Action::StopShell { .. }
            | Action::Relay { .. }
            | Action::AllowInto { .. }
            | Action::RewindFiles { .. }
            | Action::CancelQueued { .. } => return None,
        })
    }
}

impl Translator for AcpTranslator {
    fn hello(&mut self) -> Vec<String> {
        self.client.hello()
    }

    fn decode(&mut self, line: &str) -> Vec<Event> {
        let overlong = serde_json::from_str::<serde_json::Value>(line)
            .is_ok_and(|v| v.get("type").and_then(|t| t.as_str()) == Some("fuxx_overlong"));
        if overlong {
            return vec![Event::Error(OVERLONG.into())];
        }
        let output = self.client.on_line(line);
        self.lines.extend(output.lines);
        let mut events = Vec::new();
        for event in output.events {
            self.map(event, &mut events);
        }
        events
    }

    fn encode(&mut self, action: &Action) -> Vec<String> {
        match self.action(action) {
            Some(action) => self.client.act(action).lines,
            None => Vec::new(),
        }
    }

    fn take_lines(&mut self) -> Vec<String> {
        std::mem::take(&mut self.lines)
    }
}
