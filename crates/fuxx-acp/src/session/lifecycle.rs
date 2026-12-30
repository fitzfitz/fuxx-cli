//! Opening the session: `initialize`, then `session/fork` (a branch: `branching`), `session/load` (a resume the agent
//! can take) or `session/new`. A resume
//! that can't happen starts a new conversation and says so. The open answer brings the session's menus; held
//! settings go first, then held messages. Owns: the phases. Must not: run turns.

use super::client::{AcpClient, Setting};
use crate::error::AcpError;
use crate::event::{AcpEvent, Output};
use crate::ids::SessionId;
use crate::wire::Payload;
use crate::wire::types::{self, InitializeResult, OpenResult};

/// The notice when a resume can't happen.
pub const RESUME_NOTICE: &str = "Couldn't resume — started a new conversation";

/// Where the session is.
#[derive(Debug)]
pub(super) enum Phase {
    Initializing,
    Opening,
    Ready(SessionId),
    /// It couldn't open: the agent's words.
    Failed(String),
}

/// What a request of fuxx's was, to read its answer.
#[derive(Clone, Debug)]
pub(super) enum Pending {
    Initialize,
    Load,
    New,
    /// `session/fork`: a branch of another session.
    Fork,
    Prompt,
    /// `session/set_mode` to this mode.
    SetMode(String),
    /// `session/set_config_option` of this option to this value.
    SetConfig {
        option: String,
        value: String,
    },
    /// `session/set_model` to this model (the option made from `models`).
    SetModel(String),
    /// `session/close` of a session a fresh one replaced.
    Close,
}

impl AcpClient {
    pub(super) fn on_initialized(&mut self, result: Result<Payload, AcpError>, o: &mut Output) {
        let init = match result.and_then(Payload::read::<InitializeResult>) {
            Ok(init) => init,
            Err(e) => return self.fail(e, o),
        };
        if let Some(version) = init.protocol_version.filter(|v| *v != 1) {
            return self.fail(AcpError::Version(version), o);
        }
        self.caps = init.agent_capabilities;
        let logins =
            crate::wire::auth::terminal_logins(&init.auth_methods, &self.profile().command());
        if !logins.is_empty() {
            o.events.push(AcpEvent::LoginMethods(logins));
        }
        self.phase = Phase::Opening;
        if let Some(at) = self.opts.branch.clone() {
            return self.open_branch(&at, o);
        }
        match self.opts.resume.clone() {
            Some(session) if self.caps.load_session => {
                let (tools, meta) = (self.opts.tools.as_ref(), self.instructions_meta());
                let params = types::load_session(&session, &self.opts.cwd, tools, meta);
                self.request(Pending::Load, "session/load", params, o);
            }
            Some(_) => {
                o.events.push(AcpEvent::Notice(RESUME_NOTICE.into()));
                self.open_new(o);
            }
            None => self.open_new(o),
        }
    }

    pub(super) fn on_loaded(&mut self, result: Result<Payload, AcpError>, o: &mut Output) {
        match (
            result.and_then(Payload::read::<OpenResult>),
            self.opts.resume.clone(),
        ) {
            (Ok(open), Some(session)) => {
                self.cuts.heard = true;
                self.ready(session, open, o)
            }
            _ => {
                o.events.push(AcpEvent::Notice(RESUME_NOTICE.into()));
                self.open_new(o);
            }
        }
    }

    pub(super) fn on_new(&mut self, result: Result<Payload, AcpError>, o: &mut Output) {
        match result.and_then(Payload::read::<OpenResult>) {
            Ok(OpenResult {
                session_id: Some(session),
                modes,
                config_options,
                models,
            }) => {
                self.ready(
                    session,
                    OpenResult {
                        session_id: None,
                        modes,
                        config_options,
                        models,
                    },
                    o,
                );
            }
            Ok(_) => self.fail(
                AcpError::InvalidParams("session/new gave no sessionId".into()),
                o,
            ),
            Err(e) => self.fail(e, o),
        }
    }

    /// The `_meta` a session opens with: the agent's own (`AcpProfile::session_meta`) and fuxx's extra instructions,
    /// for an agent that takes them, side by side.
    pub(super) fn instructions_meta(&self) -> Option<serde_json::Value> {
        let own = self.profile().session_meta();
        let told = self
            .opts
            .instructions
            .as_deref()
            .and_then(|text| self.profile().instructions_meta(text));
        match (own, told) {
            (Some(serde_json::Value::Object(mut a)), Some(serde_json::Value::Object(b))) => {
                a.extend(b);
                Some(serde_json::Value::Object(a))
            }
            (a, b) => a.or(b),
        }
    }

    pub(super) fn open_new(&mut self, o: &mut Output) {
        self.cuts = Default::default();
        let (tools, meta) = (self.opts.tools.as_ref(), self.instructions_meta());
        let params = types::new_session(&self.opts.cwd, tools, meta);
        self.request(Pending::New, "session/new", params, o);
    }

    /// The session is open: a load's replayed reply ends here, its menus are known, held work goes.
    pub(super) fn ready(&mut self, session: SessionId, open: OpenResult, o: &mut Output) {
        self.messages.close(&mut o.events);
        if let Some(modes) = open.modes {
            self.catalog.current_mode = modes.current_mode_id;
            self.catalog.modes = modes
                .available_modes
                .into_iter()
                .map(|m| m.into_mode())
                .collect();
        }
        if let Some(options) = open.config_options {
            self.catalog.options = options.into_iter().map(|c| c.into_option()).collect();
        }
        // No option is about the model: the unstable `models` list makes one, kept through later option updates.
        self.models = open
            .models
            .filter(|_| self.catalog.current("model").is_none())
            .map(|m| m.into_option());
        self.keep_models();
        self.ask_again_for_kept();
        let model = self.catalog.current("model").map(String::from);
        o.events.push(AcpEvent::Started {
            session: session.clone(),
            model,
        });
        if !self.catalog.is_empty() {
            o.events.push(AcpEvent::Catalog(self.catalog.clone()));
        }
        self.phase = Phase::Ready(session);
        self.opts.branch = None;
        while let Some(setting) = self.settings.pop_front() {
            self.setting(setting, o);
        }
        self.flush(o);
    }

    /// A fresh conversation in place of this one (M11ay `/new`): the old one is cleared, its mode and options kept to
    /// ask for again, its session closed (`leave`), and `session/new` asked for in the same folder; held work waits for
    /// it.
    pub(super) fn start_fresh(&mut self, o: &mut Output) {
        let options = self
            .catalog
            .options
            .iter()
            .map(|opt| (opt.id.clone(), opt.current.clone()))
            .collect();
        self.keep = Some((self.catalog.current_mode.clone(), options));
        // The new session's open answer says its own menus; an agent whose model comes from `models` (Gemini) would
        // otherwise keep the old option and never be asked again.
        self.catalog.options.clear();
        self.models = None;
        self.messages.close(&mut o.events);
        self.stop_running_lanes(o);
        self.tools.clear();
        self.lanes.clear();
        self.lane_messages.clear();
        self.lane_by_call.clear();
        o.events.push(AcpEvent::Cleared);
        if let Phase::Ready(old) = std::mem::replace(&mut self.phase, Phase::Opening) {
            self.leave(old, o);
        }
        self.open_new(o);
    }

    /// What a fresh session must be told again: the kept mode and options its open answer doesn't already have, and
    /// none chosen since (`/new` came first); ahead of those choices.
    fn ask_again_for_kept(&mut self) {
        let Some((mode, options)) = self.keep.take() else {
            return;
        };
        let chosen = |s: &Setting| {
            self.settings.iter().any(|q| match (q, s) {
                (Setting::Mode(_), Setting::Mode(_)) => true,
                (Setting::Config { option: a, .. }, Setting::Config { option: b, .. }) => a == b,
                _ => false,
            })
        };
        let mut kept = Vec::new();
        if let Some(mode) = mode.filter(|m| self.catalog.current_mode.as_ref() != Some(m)) {
            kept.push(Setting::Mode(mode));
        }
        for (option, value) in options {
            let now = self.catalog.options.iter().find(|o| o.id == option);
            if now.is_none_or(|o| o.current != value) {
                kept.push(Setting::Config { option, value });
            }
        }
        kept.retain(|s| !chosen(s));
        for setting in kept.into_iter().rev() {
            self.settings.push_front(setting);
        }
    }

    /// The session can't open: said once, and every message held (and any sent later) fails with the same words,
    /// so nothing waits on a session that won't come. A branch is refused instead: the app goes back.
    fn fail(&mut self, e: AcpError, o: &mut Output) {
        let why = self.failure(&e);
        if self.opts.branch.is_some() {
            return self.refuse_branch(why, o);
        }
        self.phase = Phase::Failed(why.clone());
        o.events.push(AcpEvent::Error(why));
        self.flush(o);
    }

    /// Why the session can't open: the error's words, or how to log in for ACP's "auth required" (-32000), when the
    /// agent's profile knows.
    pub(super) fn failure(&self, e: &AcpError) -> String {
        let login = matches!(e, AcpError::Rpc { code: -32000, .. })
            .then(|| self.profile().login_hint())
            .flatten();
        login.map_or_else(|| e.to_string(), String::from)
    }
}
