//! The client: the crate's state machine. Agent lines in (`on_line`), your actions in (`act`); events and lines out.
//! Dispatches answers to the request they answer, updates to the conversation (`updates`), the agent's permission
//! requests (`permissions`); an agent request fuxx doesn't serve is refused at once. Holds settings until the session
//! is open, and messages until it is open and no turn runs. Owns: pending requests, held work, the running turn, the
//! session's tool calls and menus. Must not: do I/O.

use super::branching::{BranchAt, Cuts};
use super::leaving::Leaving;
use super::lifecycle::{Pending, Phase};
use super::subagents::Lane;
use super::turn::Messages;
use crate::error::AcpError;
use crate::event::{
    AcpAction, AcpEvent, Applied, Catalog, ConfigOption, FormQuestion, Output, PermKind,
    PermOption, Queued, StopReason, ToolCall,
};
use crate::ids::{RpcId, SessionId, ToolCallId};
use crate::profiles::AcpProfile;
use crate::tool_server::ToolServer;
use crate::wire::Payload;
use crate::wire::quota::QuotaStatus;
use crate::wire::rpc::{self, Incoming, Outgoing};
use crate::wire::types::{
    self, AgentCapabilities, ConfigOptionsResult, MODELS_OPTION, PromptResult,
};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;

/// How to open the session.
#[derive(Clone, Debug)]
pub struct OpenOptions {
    /// The conversation's folder (absolute).
    pub cwd: PathBuf,
    /// The session to resume, if any.
    pub resume: Option<SessionId>,
    /// Open the session as a branch of another (Rewind, Fork); it wins over `resume`.
    pub branch: Option<BranchAt>,
    /// fuxx's version, for `clientInfo`.
    pub client_version: String,
    /// fuxx's "Prompt suggestions" setting: off, the agent isn't asked for them and none are passed on.
    pub prompt_suggestions: bool,
    /// Extra instructions for an agent whose profile takes them (`AcpProfile::instructions_meta`).
    pub instructions: Option<String>,
    /// A tool server of fuxx's own for the agent to start.
    pub tools: Option<ToolServer>,
}

/// A setting held until the session is open.
#[derive(Clone, Debug)]
pub(super) enum Setting {
    Mode(String),
    Config { option: String, value: String },
}

/// The mode in force and each option's value (option id, value id), kept across a fresh session.
pub(super) type Kept = (Option<String>, Vec<(String, String)>);

/// One ACP conversation, sans-IO.
pub struct AcpClient {
    profile: &'static dyn AcpProfile,
    pub(super) opts: OpenOptions,
    pub(super) phase: Phase,
    pub(super) caps: AgentCapabilities,
    pub(super) messages: Messages,
    pub(super) tools: HashMap<ToolCallId, ToolCall>,
    pub(super) catalog: Catalog,
    pub(super) asks: HashMap<RpcId, Vec<PermOption>>,
    pub(super) questions: HashMap<RpcId, Vec<FormQuestion>>,
    pub(super) lanes: HashMap<SessionId, Lane>,
    /// The calls whose background shell was told (M11bj: a repeated `completed` starts none again).
    pub(super) told_shells: std::collections::HashSet<crate::ids::ToolCallId>,
    /// Each subagent's own reply being written (its session's chunks: C1).
    pub(super) lane_messages: HashMap<SessionId, Messages>,
    /// Which child each task message went to (`LaneRef::Call`).
    pub(super) lane_by_call: HashMap<String, SessionId>,
    pub(super) settings: VecDeque<Setting>,
    /// The model option made from `models` (set through `session/set_model`), when the agent has no model option.
    pub(super) models: Option<ConfigOption>,
    out: Outgoing,
    pending: HashMap<RpcId, Pending>,
    held: VecDeque<Queued>,
    /// The mode and option values to ask for again once a fresh session opens (`/new`).
    pub(super) keep: Option<Kept>,
    /// The sessions fresh ones replaced.
    pub(super) leaving: Leaving,
    /// Where your messages can be cut.
    pub(super) cuts: Cuts,
    /// The running turn's prompt request.
    pub(super) turn: Option<RpcId>,
    /// A turn the agent started by itself is running: Main spoke with no prompt open (Claude Code's turn for a
    /// background task or a subagent's hand-back). No prompt response ends it; its `usage_update` does.
    pub(super) own_turn: bool,
}

impl AcpClient {
    pub fn new(profile: &'static dyn AcpProfile, opts: OpenOptions) -> Self {
        AcpClient {
            profile,
            opts,
            phase: Phase::Initializing,
            caps: AgentCapabilities::default(),
            messages: Messages::default(),
            tools: HashMap::new(),
            catalog: Catalog::default(),
            asks: HashMap::new(),
            questions: HashMap::new(),
            lanes: HashMap::new(),
            told_shells: Default::default(),
            lane_messages: HashMap::new(),
            lane_by_call: HashMap::new(),
            settings: VecDeque::new(),
            models: None,
            out: Outgoing::default(),
            pending: HashMap::new(),
            held: VecDeque::new(),
            keep: None,
            leaving: Leaving::default(),
            cuts: Cuts::default(),
            turn: None,
            own_turn: false,
        }
    }

    /// The agent this client talks to.
    pub fn profile(&self) -> &'static dyn AcpProfile {
        self.profile
    }

    /// The first lines to write: `initialize`.
    pub fn hello(&mut self) -> Vec<String> {
        let mut o = Output::default();
        let params = types::initialize(&self.opts.client_version, self.opts.prompt_suggestions);
        self.request(Pending::Initialize, "initialize", params, &mut o);
        o.lines
    }

    /// One line of the agent's stdout.
    pub fn on_line(&mut self, line: &str) -> Output {
        let mut o = Output::default();
        match rpc::parse(line) {
            Some(Incoming::Response { id, result }) => self.on_response(&id, result, &mut o),
            Some(Incoming::Request { id, method, params }) => match method.as_str() {
                "session/request_permission" => self.on_permission(id, params, &mut o),
                "elicitation/create" => self.on_elicitation(id, params, &mut o),
                _ => Self::refuse(&id, method, &mut o),
            },
            Some(Incoming::Notification { method, params }) if method == "session/update" => {
                self.on_update(params, &mut o);
            }
            Some(Incoming::Notification { method, params }) if method == "quota/status_update" => {
                if let Ok(quota) = params.read::<QuotaStatus>() {
                    let profile = self.profile();
                    let windows =
                        quota.windows(|pool, label, m| profile.limit_name(pool, label, m));
                    o.events
                        .extend(windows.into_iter().map(AcpEvent::RateLimit));
                }
            }
            Some(Incoming::Notification { method, params })
                if self.profile().passes_on(&method) =>
            {
                if let Ok(v) = params.read::<serde_json::Value>() {
                    let message = &v["message"];
                    o.events.push(AcpEvent::AgentSignal {
                        message: message.to_string(),
                    });
                    if let Some(session) = v["sessionId"].as_str() {
                        self.note_commands(SessionId(session.into()), message, &mut o);
                    }
                }
            }
            // Other notifications (the account's status among them) are not fuxx's to show.
            Some(Incoming::Notification { .. }) | None => {}
        }
        o
    }

    /// One thing you do.
    pub fn act(&mut self, action: AcpAction) -> Output {
        let mut o = Output::default();
        match action {
            AcpAction::Send {
                text,
                images,
                files,
                tag,
            } => {
                self.held.push_back(Queued::Prompt {
                    text,
                    images,
                    files,
                    tag,
                });
                self.flush(&mut o);
            }
            AcpAction::NewSession => {
                self.held.push_back(Queued::NewSession);
                self.flush(&mut o);
            }
            // ACP has no compaction request: the app sends `/compact` as text to an agent that lists it.
            AcpAction::Compact => {}
            AcpAction::Interrupt => {
                self.cancel_asks(&mut o);
                self.cancel_questions(&mut o);
                if let (Some(_), Phase::Ready(session)) = (&self.turn, &self.phase) {
                    o.lines.push(Outgoing::notification(
                        "session/cancel",
                        types::cancel(session),
                    ));
                }
            }
            AcpAction::Allow { ask } => {
                self.answer(&ask, &[PermKind::AllowOnce, PermKind::AllowAlways], &mut o)
            }
            AcpAction::AlwaysAllow { ask } => {
                self.answer(&ask, &[PermKind::AllowAlways, PermKind::AllowOnce], &mut o);
            }
            AcpAction::Deny { ask } => self.answer(
                &ask,
                &[PermKind::RejectOnce, PermKind::RejectAlways],
                &mut o,
            ),
            AcpAction::SetMode(mode) => self.setting(Setting::Mode(mode), &mut o),
            AcpAction::SetConfig { option, value } => {
                self.setting(Setting::Config { option, value }, &mut o)
            }
            AcpAction::Answer { ask, answers } => self.answer_question(&ask, &answers, &mut o),
            AcpAction::Skip { ask } => self.skip_question(&ask, &mut o),
            AcpAction::StopSubagent { lane } => {
                o.lines.push(Outgoing::notification(
                    "session/cancel",
                    types::cancel(&lane),
                ));
            }
            // Its windows come while it works (`AcpProfile::rate_limits`, `quota/status_update`), not on request; no ACP agent stops
            // a shell on request (M11bj).
            AcpAction::ReadLimits | AcpAction::StopShell { .. } => {}
        }
        o
    }

    /// Sends a request and remembers what it was.
    pub(super) fn request(&mut self, kind: Pending, method: &str, params: Payload, o: &mut Output) {
        let (id, line) = self.out.request(method, params);
        self.pending.insert(id, kind);
        o.lines.push(line);
    }

    /// Sends `setting` now if the session is open, else holds it.
    pub(super) fn setting(&mut self, setting: Setting, o: &mut Output) {
        let Phase::Ready(session) = &self.phase else {
            return self.settings.push_back(setting);
        };
        let session = session.clone();
        match setting {
            Setting::Mode(mode) => {
                let params = types::set_mode(&session, &mode);
                self.request(Pending::SetMode(mode), "session/set_mode", params, o);
            }
            Setting::Config { option, value }
                if self.models.is_some() && option == MODELS_OPTION =>
            {
                let params = types::set_model(&session, &value);
                self.request(Pending::SetModel(value), "session/set_model", params, o);
            }
            Setting::Config { option, value } => {
                let params = types::set_config(&session, &option, &value);
                self.request(
                    Pending::SetConfig { option, value },
                    "session/set_config_option",
                    params,
                    o,
                );
            }
        }
    }

    /// Sends the next held message, when the session is open and no turn runs.
    pub(super) fn flush(&mut self, o: &mut Output) {
        if let Phase::Failed(why) = &self.phase {
            let failed = self
                .held
                .drain(..)
                .map(|_| AcpEvent::TurnFailed(why.clone()));
            return o.events.extend(failed);
        }
        let Phase::Ready(session) = &self.phase else {
            return;
        };
        if self.turn.is_some() {
            return;
        }
        let (text, images, files, tag) = match self.held.pop_front() {
            Some(Queued::Prompt {
                text,
                images,
                files,
                tag,
            }) => (text, images, files, tag),
            Some(Queued::NewSession) => return self.start_fresh(o),
            Some(Queued::Compact) => return self.flush(o),
            None => return,
        };
        let image_ok = self.caps.prompt_capabilities.image;
        let params = types::prompt(session, &text, &images, image_ok, &files);
        let (id, line) = self.out.request("session/prompt", params);
        self.pending.insert(id.clone(), Pending::Prompt);
        self.turn = Some(id);
        self.own_turn = false;
        o.lines.push(line);
        self.prompt_goes(tag, &mut o.events);
    }

    /// Forget the messages waiting to go (a branch that was refused: the app has them).
    pub(super) fn drop_held(&mut self) {
        self.held.clear();
    }

    fn on_response(&mut self, id: &RpcId, result: Result<Payload, AcpError>, o: &mut Output) {
        match self.pending.remove(id) {
            Some(Pending::Initialize) => self.on_initialized(result, o),
            Some(Pending::Load) => self.on_loaded(result, o),
            Some(Pending::New) => self.on_new(result, o),
            Some(Pending::Fork) => self.on_forked(result, o),
            Some(Pending::Prompt) => self.on_turn_end(result, o),
            Some(Pending::SetMode(mode)) => {
                let refused = result.err().map(|e| e.to_string());
                o.events.push(AcpEvent::Applied {
                    setting: Applied::Mode,
                    value: mode.clone(),
                    refused: refused.clone(),
                });
                if refused.is_none() {
                    self.catalog.current_mode = Some(mode.clone());
                    o.events.push(AcpEvent::Mode(mode));
                }
            }
            Some(Pending::SetConfig { option, value }) => {
                match result.and_then(Payload::read::<ConfigOptionsResult>) {
                    Err(e) => o.events.push(AcpEvent::Applied {
                        setting: Applied::Config(option),
                        value,
                        refused: Some(e.to_string()),
                    }),
                    Ok(r) => {
                        o.events.push(AcpEvent::Applied {
                            setting: Applied::Config(option),
                            value,
                            refused: None,
                        });
                        self.catalog.options = r
                            .config_options
                            .into_iter()
                            .map(|c| c.into_option())
                            .collect();
                        self.keep_models();
                        o.events.push(AcpEvent::Catalog(self.catalog.clone()));
                    }
                }
            }
            Some(Pending::SetModel(value)) => {
                let refused = result.err().map(|e| e.to_string());
                if refused.is_none()
                    && let Some(models) = &mut self.models
                {
                    models.current = value.clone();
                    self.keep_models();
                }
                o.events.push(AcpEvent::Applied {
                    setting: Applied::Config(MODELS_OPTION.into()),
                    value,
                    refused: refused.clone(),
                });
                if refused.is_none() {
                    o.events.push(AcpEvent::Catalog(self.catalog.clone()));
                }
            }
            // Closed, or not (the agent keeps it then): nothing to tell you.
            Some(Pending::Close) | None => {}
        }
    }

    /// The model option made from `models`, in the catalog as it stands (after the options were replaced).
    pub(super) fn keep_models(&mut self) {
        let Some(models) = &self.models else {
            return;
        };
        self.catalog.options.retain(|o| o.id != MODELS_OPTION);
        self.catalog.options.push(models.clone());
    }

    fn on_turn_end(&mut self, result: Result<Payload, AcpError>, o: &mut Output) {
        self.turn = None;
        self.messages.close(&mut o.events);
        for messages in self.lane_messages.values_mut() {
            messages.close(&mut o.events);
        }
        self.end_lanes_by_calls(&mut o.events);
        o.events
            .push(match result.and_then(Payload::read::<PromptResult>) {
                Ok(r) => AcpEvent::TurnDone {
                    stop: StopReason::parse(&r.stop_reason),
                },
                Err(e) => AcpEvent::TurnFailed(e.to_string()),
            });
        self.flush(o);
    }
}
