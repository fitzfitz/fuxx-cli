//! One Codex conversation (a thread), sans-IO: the handshake, opening or resuming the thread, turns one at a time,
//! the settings that ride on the next turn. Owns: `CodexClient`, its phases and pending requests. The items Codex
//! reports are read in `items`, its asks in `asks`. Must not: do I/O.

mod asks;
mod background;
mod collab;
mod commands;
mod items;
mod tool_asks;

use crate::menus::{self, Model, Preset, Skill};
use crate::rpc::{self, Incoming, Outgoing};
use asks::Ask;
use fuxx_acp::{
    AcpAction, AcpError, AcpEvent, AgentClient, Applied, OpenOptions, Output, Queued,
    RESUME_NOTICE, RpcId, SessionId, ToolCall,
};
use serde_json::{Value, json};
use std::collections::{HashMap, VecDeque};

/// What Codex says when there's no login (`account/read`), and how to log in.
pub const LOGIN_HINT: &str = "Codex isn't logged in: run `codex login` in a terminal";

enum Phase {
    Starting,
    Ready(String),
    /// The thread can't open: every message fails with these words.
    Failed(String),
}

#[derive(Clone, Copy)]
enum Pending {
    Init,
    Account,
    Models,
    Start,
    Resume,
    Turn,
    Interrupt,
    Limits,
    /// `thread/compact/start` (M11ay `/compact`): its turn runs like a message's.
    Compact,
    /// `skills/list` (M11ay Task 3).
    Skills,
    /// `review/start` (its own `/review`): a turn, like a message's.
    Review,
    /// `thread/goal/set` or `thread/goal/get` (its own `/goal`): answered with a notice.
    Goal,
    /// `thread/backgroundTerminals/terminate` (M11bj ■): its end comes as the item's own.
    Terminate,
}

/// A Codex conversation over `codex app-server`.
pub struct CodexClient {
    opts: OpenOptions,
    out: Outgoing,
    phase: Phase,
    pending: HashMap<RpcId, Pending>,
    held: VecDeque<Queued>,
    /// A turn runs (asked for, not yet completed); its id once Codex said it.
    running: bool,
    turn: Option<String>,
    /// Stop was asked before Codex gave the turn's id: sent once it does.
    stop_asked: bool,
    /// Why the running turn failed, from an `error` Codex won't retry.
    turn_error: Option<String>,
    mode: &'static Preset,
    models: Vec<Model>,
    model: Option<String>,
    effort: Option<String>,
    asks: HashMap<RpcId, Ask>,
    tools: HashMap<String, ToolCall>,
    /// Its skills in this folder (`skills/list`).
    skills: Vec<Skill>,
    /// The model and effort in force when a fresh thread was asked for (`/new`): its turns keep them.
    keep: Option<(Option<String>, Option<String>)>,
    /// Background terminals (M11bj): each command item's process, and the shells it became.
    terminals: background::Terminals,
}

impl CodexClient {
    pub fn new(opts: OpenOptions) -> Self {
        CodexClient {
            opts,
            out: Outgoing::default(),
            phase: Phase::Starting,
            pending: HashMap::new(),
            held: VecDeque::new(),
            running: false,
            turn: None,
            stop_asked: false,
            turn_error: None,
            mode: menus::preset(menus::START_MODE).expect("the start mode is a preset"),
            models: Vec::new(),
            model: None,
            effort: None,
            asks: HashMap::new(),
            tools: HashMap::new(),
            skills: Vec::new(),
            keep: None,
            terminals: background::Terminals::default(),
        }
    }

    fn request(&mut self, pending: Pending, method: &str, params: Value, o: &mut Output) {
        let (id, line) = self.out.request(method, params);
        self.pending.insert(id, pending);
        o.lines.push(line);
    }

    fn response(&mut self, id: RpcId, result: Result<Value, AcpError>, o: &mut Output) {
        let Some(pending) = self.pending.remove(&id) else {
            return;
        };
        match (pending, result) {
            (Pending::Init, Ok(_)) => self.initialized(o),
            (Pending::Init | Pending::Start, Err(e)) => self.fail(e.to_string(), o),
            (Pending::Account, Ok(r)) => {
                if r["account"].is_null() && r["requiresOpenaiAuth"] == true {
                    self.fail(LOGIN_HINT.into(), o);
                }
            }
            (Pending::Models, Ok(r)) => {
                self.models = menus::models(&r);
                if let Some(m) = self
                    .models
                    .iter()
                    .find(|m| m.default)
                    .or(self.models.first())
                {
                    self.model.get_or_insert_with(|| m.id.clone());
                }
                self.fit_effort();
                o.events.push(AcpEvent::Catalog(self.catalog()));
            }
            (Pending::Start, Ok(r)) => self.opened(&r, o),
            (Pending::Resume, Ok(r)) => {
                items::replay(&r["thread"], &mut o.events);
                self.opened(&r, o);
            }
            (Pending::Resume, Err(_)) => {
                o.events.push(AcpEvent::Notice(RESUME_NOTICE.into()));
                self.open_new(o);
            }
            (Pending::Skills, Ok(r)) => self.skills_listed(&r, o),
            (Pending::Goal, r) => commands::goal_answered(r, o),
            (Pending::Turn | Pending::Review, Ok(r)) => {
                self.turn = r["turn"]["id"].as_str().map(String::from);
                if std::mem::take(&mut self.stop_asked) {
                    self.interrupt(o);
                }
            }
            (Pending::Compact, Ok(_)) => {}
            (Pending::Turn | Pending::Compact | Pending::Review, Err(e)) => {
                self.end_turn();
                o.events.push(AcpEvent::TurnFailed(e.to_string()));
                self.flush(o);
            }
            (Pending::Limits, Ok(r)) => o
                .events
                .extend(menus::rate_windows(&r).into_iter().map(AcpEvent::RateLimit)),
            // Not logged in, or the read failed: the windows stay as they were.
            (Pending::Terminate, r) => self.terminals.answered(&id, r.is_err()),
            (Pending::Account | Pending::Models | Pending::Interrupt | Pending::Limits, _) => {}
            // No skills listed: the `/` list keeps its own commands.
            (Pending::Skills, Err(_)) => {}
        }
    }

    /// The handshake is done: read the account and models, open the thread.
    fn initialized(&mut self, o: &mut Output) {
        o.lines
            .push(Outgoing::notification("initialized", json!({})));
        self.request(
            Pending::Account,
            "account/read",
            json!({"refreshToken": false}),
            o,
        );
        self.request(Pending::Models, "model/list", json!({}), o);
        match self.opts.resume.clone() {
            Some(SessionId(thread)) => {
                let params = self.with_options(json!({"threadId": thread}));
                self.request(Pending::Resume, "thread/resume", params, o)
            }
            None => self.open_new(o),
        }
    }

    /// `params` with fuxx's extra instructions as the thread's developer instructions, and its tool server, if any.
    fn with_options(&self, mut params: Value) -> Value {
        if let Some(text) = &self.opts.instructions {
            params["developerInstructions"] = json!(text);
        }
        if let Some(server) = &self.opts.tools {
            params["config"] = tool_asks::config(server);
        }
        params
    }

    fn open_new(&mut self, o: &mut Output) {
        let params = self.with_options(json!({
            "cwd": self.opts.cwd,
            "approvalPolicy": self.mode.approval,
            "sandbox": self.mode.sandbox,
        }));
        self.request(Pending::Start, "thread/start", params, o);
    }

    /// The thread is open: its model is known, held messages go.
    fn opened(&mut self, r: &Value, o: &mut Output) {
        if matches!(self.phase, Phase::Failed(_)) {
            return;
        }
        let Some(thread) = r["thread"]["id"].as_str().map(String::from) else {
            return self.fail("Codex gave no thread id".into(), o);
        };
        if let Some(m) = r["model"].as_str() {
            self.model = Some(m.to_string());
        }
        if let Some(e) = r["reasoningEffort"].as_str() {
            self.effort = Some(e.to_string());
        }
        self.restore_kept();
        self.fit_effort();
        self.phase = Phase::Ready(thread.clone());
        o.events.push(AcpEvent::Started {
            session: SessionId(thread),
            model: self.model.clone(),
        });
        o.events.push(AcpEvent::Catalog(self.catalog()));
        self.flush(o);
        // After the held message, so its turn keeps its id (the compaction chore: View Usage shows them at once).
        self.read_limits(o);
        let cwds = json!({"cwds": [self.opts.cwd]});
        self.request(Pending::Skills, "skills/list", cwds, o);
    }

    /// Ask for the account's usage windows; only once the thread is open.
    fn read_limits(&mut self, o: &mut Output) {
        if matches!(self.phase, Phase::Ready(_)) {
            self.request(Pending::Limits, "account/rateLimits/read", json!({}), o);
        }
    }

    /// Said once; every message held (and sent later) fails with the same words.
    fn fail(&mut self, why: String, o: &mut Output) {
        if matches!(self.phase, Phase::Failed(_)) {
            return;
        }
        self.phase = Phase::Failed(why.clone());
        o.events.push(AcpEvent::Error(why.clone()));
        for _ in self.held.drain(..) {
            o.events.push(AcpEvent::TurnFailed(why.clone()));
        }
    }

    /// The chosen model's effort, or its default when the chosen one isn't offered.
    fn fit_effort(&mut self) {
        let Some(m) = self
            .models
            .iter()
            .find(|m| Some(&m.id) == self.model.as_ref())
        else {
            return;
        };
        let fits = self.effort.as_ref().is_some_and(|e| m.efforts.contains(e));
        if !fits {
            self.effort = m.default_effort.clone().or_else(|| self.effort.take());
        }
    }

    fn catalog(&self) -> fuxx_acp::Catalog {
        menus::catalog(
            self.mode.id,
            &self.models,
            self.model.as_deref(),
            self.effort.as_deref(),
            &self.skills,
        )
    }

    /// The next held message, when the thread is open and no turn runs.
    fn flush(&mut self, o: &mut Output) {
        let Phase::Ready(thread) = &self.phase else {
            return;
        };
        let thread = thread.clone();
        if self.running {
            return;
        }
        let (text, images) = match self.held.pop_front() {
            Some(Queued::Prompt { text, images, .. }) => (text, images),
            Some(Queued::NewSession) => return self.start_fresh(o),
            Some(Queued::Compact) => return self.compact(thread, o),
            None => return,
        };
        if let Some(own) = commands::own_command(&text) {
            return self.own(own, thread, o);
        }
        let mut input = vec![json!({"type": "text", "text": text})];
        input.extend(self.skill_inputs(&text));
        input.extend(images.iter().map(
            |i| json!({"type": "image", "url": format!("data:{};base64,{}", i.mime_type, i.data)}),
        ));
        let mut params = json!({
            "threadId": thread,
            "input": input,
            "approvalPolicy": self.mode.approval,
            "sandboxPolicy": self.mode.sandbox_policy(),
        });
        if let Some(model) = &self.model {
            params["collaborationMode"] = json!({
                "mode": if self.mode.plan { "plan" } else { "default" },
                "settings": {"model": model, "reasoning_effort": self.effort, "developer_instructions": null},
            });
        }
        self.running = true;
        self.turn = None;
        self.turn_error = None;
        self.request(Pending::Turn, "turn/start", params, o);
    }

    /// The turn is over: asks still open were resolved by Codex with it.
    fn end_turn(&mut self) {
        self.running = false;
        self.turn = None;
        self.stop_asked = false;
        self.asks.clear();
    }

    /// Stops the running turn; before Codex has given its id, once it does.
    fn interrupt(&mut self, o: &mut Output) {
        if !self.running {
            return;
        }
        let (Phase::Ready(thread), Some(turn)) = (&self.phase, self.turn.clone()) else {
            self.stop_asked = true;
            return;
        };
        let params = json!({"threadId": thread, "turnId": turn});
        self.request(Pending::Interrupt, "turn/interrupt", params, o);
        asks::cancel_all(&mut self.asks, o);
    }

    fn set_mode(&mut self, id: String, o: &mut Output) {
        match menus::preset(&id) {
            Some(p) => {
                self.mode = p;
                o.events.push(AcpEvent::Mode(id.clone()));
                o.events.push(applied(Applied::Mode, id, None));
                o.events.push(AcpEvent::Catalog(self.catalog()));
            }
            None => o.events.push(applied(
                Applied::Mode,
                id,
                Some("Codex has no such mode".into()),
            )),
        }
    }

    fn set_config(&mut self, option: String, value: String, o: &mut Output) {
        let refused = match option.as_str() {
            menus::MODEL => {
                self.model = Some(value.clone());
                self.fit_effort();
                None
            }
            menus::EFFORT => {
                self.effort = Some(value.clone());
                None
            }
            _ => Some("Codex has no such setting".to_string()),
        };
        let ok = refused.is_none();
        o.events
            .push(applied(Applied::Config(option), value, refused));
        if ok {
            o.events.push(AcpEvent::Catalog(self.catalog()));
        }
    }
}

fn applied(setting: Applied, value: String, refused: Option<String>) -> AcpEvent {
    AcpEvent::Applied {
        setting,
        value,
        refused,
    }
}

impl AgentClient for CodexClient {
    fn hello(&mut self) -> Vec<String> {
        let mut o = Output::default();
        let params = json!({
            "clientInfo": {"name": "fuxx", "version": self.opts.client_version},
            "capabilities": {"experimentalApi": true},
        });
        self.request(Pending::Init, "initialize", params, &mut o);
        o.lines
    }

    fn on_line(&mut self, line: &str) -> Output {
        let mut o = Output::default();
        match rpc::parse(line) {
            Some(Incoming::Response { id, result }) => self.response(id, result, &mut o),
            Some(Incoming::Request { id, method, params }) => {
                self.asked(id, &method, &params, &mut o)
            }
            Some(Incoming::Notification { method, params }) => {
                self.notified(&method, &params, &mut o)
            }
            None => {}
        }
        o
    }

    fn act(&mut self, action: AcpAction) -> Output {
        let mut o = Output::default();
        match action {
            // Its paths stay in the text: a mention input doesn't give Codex the file (M11ay Task 0).
            AcpAction::Send { text, images, .. } => match &self.phase {
                Phase::Failed(why) => o.events.push(AcpEvent::TurnFailed(why.clone())),
                _ => {
                    self.held.push_back(Queued::Prompt {
                        text,
                        images,
                        files: Vec::new(),
                        tag: None,
                    });
                    self.flush(&mut o);
                }
            },
            // After a failed start each says why, as a message does.
            AcpAction::NewSession | AcpAction::Compact => match &self.phase {
                Phase::Failed(why) => o.events.push(AcpEvent::TurnFailed(why.clone())),
                _ => {
                    let fresh = action == AcpAction::NewSession;
                    self.held.push_back(if fresh {
                        Queued::NewSession
                    } else {
                        Queued::Compact
                    });
                    self.flush(&mut o);
                }
            },
            AcpAction::Interrupt => self.interrupt(&mut o),
            AcpAction::ReadLimits => self.read_limits(&mut o),
            AcpAction::SetMode(id) => self.set_mode(id, &mut o),
            AcpAction::SetConfig { option, value } => self.set_config(option, value, &mut o),
            AcpAction::StopShell { id } => self.stop_shell(&id, &mut o),
            other => asks::answer(&mut self.asks, other, &mut o),
        }
        o
    }
}
