//! The adapter: fuxx's `Translator` over a `fuxx_acp::AcpClient`. Agent lines go to the client; its events become
//! fuxx's `Event`s (a resume's replay gathered into one `History`, a tool call filled in by `ToolChanged`, each file a
//! call writes named once); fuxx's `Action`s become ACP actions. Owns: the ids fuxx shows for ACP's (asks, options).
//! Must not: name an agent, or do I/O (the tab writes `take_lines`).

use super::tools::{activity, detail, edit_text, kind_name};
use crate::providers::{
    Action, AgentCommand, Catalog, CommandKind, EditText, EffortChoice, Event, ModelChoice, Past,
    Start, TodoItem, TodoState, Translator,
};
use fuxx_acp::{
    AcpAction, AcpClient, AcpEvent, AcpProfile, ImageBlock, OpenOptions, PermKind, PlanState,
    RESUME_NOTICE, RpcId, SessionId, StopReason, ToolCall, ToolContent,
};
use std::collections::{HashMap, HashSet};

/// The error row for a line `agent_process` dropped as too long (its id is lost with it).
const OVERLONG: &str = "The agent sent a message over 8 MB; fuxx dropped it";
/// The config option categories fuxx's model and effort menus map to.
const MODEL: &str = "model";
const EFFORT: &str = "thought_level";

pub(super) struct AcpTranslator {
    client: AcpClient,
    /// Lines to write, from what was read.
    lines: Vec<String>,
    /// Open asks, by the id fuxx shows.
    asks: HashMap<String, RpcId>,
    /// The agent's option ids for model and effort, once its menus are known.
    options: HashMap<&'static str, String>,
    /// The start's model and effort, set once the options are known.
    pending: Vec<(&'static str, String)>,
    /// A resume's replay, gathered until the session has started.
    replay: Option<Vec<Past>>,
    /// Each tool call as it stands, and the files it has named.
    calls: HashMap<String, ToolCall>,
    named: HashMap<String, HashSet<String>>,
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
            options: HashMap::new(),
            pending,
            replay: start.resume.is_some().then(Vec::new),
            calls: HashMap::new(),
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
            AcpEvent::Catalog(catalog) => out.push(Event::Catalog(self.catalog(&catalog))),
            AcpEvent::PastUser(text) => {
                if let Some(past) = self.replay.as_mut() {
                    past.push(Past::You { text, id: None });
                }
            }
            other => {
                let events = self.convert(other);
                match self.replay.as_mut() {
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
            AcpEvent::TextDelta { message, text } => vec![Event::TextDelta {
                message,
                text,
                parent: None,
            }],
            AcpEvent::MessageDone { message, text } => vec![Event::MessageDone {
                message,
                text,
                parent: None,
            }],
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
            AcpEvent::Permission(ask) => {
                let id = ask.ask.to_string();
                self.asks.insert(id.clone(), ask.ask.clone());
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
                    plan: None,
                }]
            }
            // Thinking isn't shown (the stream translators drop it too); the rest is handled in `map`.
            AcpEvent::Thought { .. }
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
        let events = vec![
            Event::ToolStarted {
                id: id.clone(),
                name: kind_name(&call.kind),
                summary: call.title.clone(),
                parent: None,
                detail: detail(&call),
                writes,
                texts,
            },
            Event::Activity {
                id: id.clone(),
                activity: activity(&call, true, None),
            },
        ];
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
            parent: None,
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
        let choices = |category: &str| {
            c.options
                .iter()
                .find(|o| o.category.as_deref() == Some(category))
                .map(|o| o.choices.clone())
        };
        let efforts: Vec<EffortChoice> = choices(EFFORT)
            .unwrap_or_default()
            .into_iter()
            .map(|choice| EffortChoice {
                level: choice.value,
                model_id: None,
            })
            .collect();
        Catalog {
            models: choices(MODEL)
                .unwrap_or_default()
                .into_iter()
                .map(|choice| ModelChoice {
                    id: choice.value,
                    label: choice.name,
                    resolves_to: None,
                    efforts: efforts.clone(),
                })
                .collect(),
            fallback_models: false,
            commands: c
                .commands
                .iter()
                .map(|cmd| AgentCommand {
                    name: cmd.name.clone(),
                    about: cmd.description.clone(),
                    kind: CommandKind::Command,
                    aliases: Vec::new(),
                })
                .collect(),
            mode: c.current_mode.clone(),
        }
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
                ask: self.asks.remove(id)?,
            },
            Action::AlwaysAllow { id } => AcpAction::AlwaysAllow {
                ask: self.asks.remove(id)?,
            },
            Action::Deny { id, .. } => AcpAction::Deny {
                ask: self.asks.remove(id)?,
            },
            Action::Interrupt => AcpAction::Interrupt,
            Action::SetMode { mode } => AcpAction::SetMode(mode.clone()),
            Action::SetModel { model } => AcpAction::SetConfig {
                option: self.options.get(MODEL)?.clone(),
                value: model.clone(),
            },
            Action::SetEffort { effort } => AcpAction::SetConfig {
                option: self.options.get(EFFORT)?.clone(),
                value: effort.clone(),
            },
            _ => return None,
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
