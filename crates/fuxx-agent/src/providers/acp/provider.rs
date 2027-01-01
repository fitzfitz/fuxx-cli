//! The one `Provider` every ACP agent shares: what differs per agent comes in from `agents.rs` (its look — a stream
//! twin's or its own — and classic view, its client, its modes, how to install it). Owns: the `Provider` answers of
//! an ACP agent. Must not: parse anything (the adapter, `fuxx_acp` and `fuxx_codex` do).

use super::adapter::AcpTranslator;
use super::branching;
pub(super) use super::client::Client;
use super::tools::OwnStep;
use crate::model_news::ModelKey;
use crate::providers::{
    Applies, BranchPoint, Branching, Catalog, ChangeKind, Fresh, ModeChoice, ModelChoice, Probe,
    Provider, ProviderInfo, Start, Translator, UsageGroup, WorktreeLock,
};
use crate::updates::Updates;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;

/// For an agent whose limit isn't known: inside the minute most tool clients give a call.
const UNKNOWN_WAIT: Duration = Duration::from_secs(50);

/// How an agent looks and opens its classic view.
pub(super) enum Look {
    /// The same agent's stream-json provider: its look, its classic view.
    Twin(&'static dyn Provider),
    /// An agent fuxx runs only this way: its own look (its `modes` and `interrupts` are the provider's), and the
    /// command its CLI resumes a conversation with, the id after it (empty: no classic view).
    Own {
        info: &'static ProviderInfo,
        classic: &'static [&'static str],
        usage: OwnUsage,
        /// Where it keeps a session and how one goes (M11az); none: not recorded.
        sessions: Option<&'static crate::providers::SessionWays>,
    },
}

/// What such an agent's View Usage shows (the compaction chore, 2026-12-05).
pub(super) enum OwnUsage {
    /// Nothing (Gemini, an added agent): no usage icon.
    None,
    /// The windows it says when asked (Codex: `Action::ReadLimits`).
    Asked,
    /// A short process and its reader (opencode's stats).
    Probe {
        probe: fn() -> Probe,
        read: fn(&str) -> Result<Vec<UsageGroup>, String>,
    },
}

pub(super) struct AcpProvider {
    look: Look,
    client: Client,
    modes: &'static [ModeChoice],
    install: fn() -> Option<&'static str>,
    /// How its program is updated (M11bk).
    updates: Option<&'static Updates>,
    /// What makes a model the same one, when it isn't its id alone (M11bk).
    model_key: Option<fn(&ModelChoice) -> Option<ModelKey>>,
    /// How long a call of a tool fuxx gives it may take (M11bf).
    tool_wait: Duration,
    /// How it names a call of fuxx's own tools (M11bf).
    own_step: Option<OwnStep>,
    /// The mode fuxx answers yes in when it asks about one (None: it asks you).
    allows_ours_in: Option<&'static str>,
    /// Which helper of its own a process and all under it are, for an agent without a stream twin (M11bl).
    helper: Option<OwnHelper>,
    /// How it goes back in a conversation.
    branching: Branching,
    /// Built once from the look (leaked once per agent: it lives as long as the program).
    info: OnceLock<&'static ProviderInfo>,
}

/// `Provider::own_helper` of one agent.
type OwnHelper = fn(&[&str]) -> Option<&'static str>;

impl AcpProvider {
    pub(super) const fn new(
        look: Look,
        client: Client,
        modes: &'static [ModeChoice],
        install: fn() -> Option<&'static str>,
    ) -> Self {
        AcpProvider {
            look,
            client,
            modes,
            install,
            updates: None,
            model_key: None,
            tool_wait: UNKNOWN_WAIT,
            own_step: None,
            allows_ours_in: None,
            helper: None,
            branching: Branching {
                rewind: false,
                fork: false,
                files: false,
            },
            info: OnceLock::new(),
        }
    }

    /// The same agent, its program updated as `updates` says.
    pub(super) const fn updated_by(mut self, updates: &'static Updates) -> Self {
        self.updates = Some(updates);
        self
    }

    /// The same agent, a model told from another by `key`.
    pub(super) const fn models_by(mut self, key: fn(&ModelChoice) -> Option<ModelKey>) -> Self {
        self.model_key = Some(key);
        self
    }

    /// The same agent, a call of fuxx's tools taking up to `minutes`.
    pub(super) const fn waits(mut self, minutes: u64) -> Self {
        self.tool_wait = Duration::from_secs(minutes * 60);
        self
    }

    /// The same agent, its calls of fuxx's tools read by `own`.
    pub(super) const fn names_ours(mut self, own: OwnStep) -> Self {
        self.own_step = Some(own);
        self
    }

    /// The same agent, its asks about fuxx's own tools answered yes in `mode`.
    pub(super) const fn allows_ours_in(mut self, mode: &'static str) -> Self {
        self.allows_ours_in = Some(mode);
        self
    }

    /// The same agent, the helpers it runs for itself told by `helper`.
    pub(super) const fn runs_helpers(mut self, helper: OwnHelper) -> Self {
        self.helper = Some(helper);
        self
    }

    /// The same agent, going back in a conversation as `branching` says (it announces cursors a fork can end at).
    pub(super) const fn branches(mut self, branching: Branching) -> Self {
        self.branching = branching;
        self
    }

    /// The agent's name (its look's).
    pub(super) fn agent(&self) -> &'static str {
        match &self.look {
            Look::Twin(twin) => twin.info().name,
            Look::Own { info, .. } => info.name,
        }
    }

    /// How fuxx talks to it (ACP, or Codex's own app-server).
    pub(super) fn client(&self) -> Client {
        self.client
    }

    /// Whether fuxx runs this agent only this way (it has no stream twin).
    pub(super) fn native_only(&self) -> bool {
        matches!(self.look, Look::Own { .. })
    }
}

impl Provider for AcpProvider {
    fn info(&self) -> &'static ProviderInfo {
        self.info.get_or_init(|| {
            let look = match &self.look {
                Look::Twin(twin) => twin.info(),
                Look::Own { info, .. } => info,
            };
            Box::leak(Box::new(ProviderInfo {
                name: look.name,
                label: look.label,
                badge: look.badge,
                who: look.who,
                badge_rgb: look.badge_rgb,
                logo: look.logo,
                interrupts: true,
                modes: self.modes,
                default_mode: None,
            }))
        })
    }

    fn argv(&self, _start: &Start) -> Vec<String> {
        self.client.command()
    }

    fn classic_argv(&self, conversation: &str) -> Vec<String> {
        match &self.look {
            Look::Twin(twin) => twin.classic_argv(conversation),
            Look::Own { classic, .. } => classic
                .iter()
                .map(|w| w.to_string())
                .chain([conversation.to_string()])
                .collect(),
        }
    }

    fn program(&self) -> &'static str {
        self.client.program()
    }

    /// Its twin's (Claude's `get_usage`, agy's `/usage`): read outside any conversation, the same CLI and login.
    fn usage_probe(&self) -> Option<Probe> {
        match &self.look {
            Look::Twin(twin) => twin.usage_probe(),
            Look::Own {
                usage: OwnUsage::Probe { probe, .. },
                ..
            } => Some(probe()),
            Look::Own { .. } => None,
        }
    }

    /// Its twin's answer, its own, else the id.
    fn model_key(&self, model: &ModelChoice) -> Option<ModelKey> {
        match (&self.look, self.model_key) {
            (Look::Twin(twin), _) => twin.model_key(model),
            (Look::Own { .. }, Some(key)) => key(model),
            (Look::Own { .. }, None) => Some(ModelKey::by_id(model)),
        }
    }

    fn updates(&self) -> Option<&'static Updates> {
        self.updates
    }

    /// The client's handshake; a line with a `result` answers it.
    fn hello_probe(&self) -> Option<Probe> {
        self.updates
            .map(|_| self.client.hello_probe(self.translator().hello()))
    }

    /// Codex names a skill `$name` (M11ay Task 0); the others as a command.
    fn skill_text(&self, name: &str) -> String {
        match self.client {
            Client::Codex => format!("${name}"),
            Client::Acp(_) => format!("/{name}"),
        }
    }

    /// A new session on the same connection (M11ay).
    fn fresh(&self) -> Fresh {
        Fresh::InPlace
    }

    /// Codex compacts by its own request; the others get a listed `/compact` as text.
    fn compacts(&self) -> bool {
        matches!(self.client, Client::Codex)
    }

    fn has_usage(&self) -> bool {
        match &self.look {
            Look::Twin(twin) => twin.has_usage(),
            Look::Own { usage, .. } => !matches!(usage, OwnUsage::None),
        }
    }

    fn read_usage(&self, output: &str) -> Result<Vec<UsageGroup>, String> {
        match &self.look {
            Look::Twin(twin) => twin.read_usage(output),
            Look::Own {
                usage: OwnUsage::Probe { read, .. },
                ..
            } => read(output),
            Look::Own { .. } => Err("Usage isn't available".into()),
        }
    }

    fn is_conversation_id(&self, id: &str) -> bool {
        match &self.look {
            Look::Twin(twin) => twin.is_conversation_id(id),
            // Typed into a shell after the CLI's resume words: letters, digits, `-` and `_` only (Codex's ids are
            // UUIDs, opencode's `ses_…`).
            Look::Own { classic, .. } => {
                !classic.is_empty()
                    && !id.is_empty()
                    && id
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            }
        }
    }

    fn process_env(&self, _suggestions: bool) -> Vec<(String, String)> {
        self.client.process_env()
    }

    fn tool_wait(&self) -> Option<Duration> {
        Some(self.tool_wait)
    }

    fn translator(&self) -> Box<dyn Translator> {
        let start = Start {
            tools: None,
            env: Vec::new(),
            cwd: PathBuf::from("/"),
            resume: None,
            new_id: None,
            mode: None,
            model: None,
            effort: None,
            extra_args: Vec::new(),
            branch: None,
        };
        self.translator_for(&start, true)
    }

    fn translator_for(&self, start: &Start, suggestions: bool) -> Box<dyn Translator> {
        let client = self.client.open(AcpTranslator::options(start, suggestions));
        let mut t = AcpTranslator::new(client, start);
        // Its own shell reader and folder (M11bj).
        t.signals = match &self.look {
            Look::Twin(twin) => twin.shell_signals(),
            Look::Own { .. } => None,
        };
        t.own_step = self.own_step;
        t.own_calls.allowed_in = self.allows_ours_in;
        t.branches = self.branching.any();
        t.agent_home =
            fuxx_base::paths::home().and_then(|home| self.session_home(&start.env, &home));
        Box::new(t)
    }

    /// Its stream twin's answer (the same agent runs under the adapter), or its own.
    fn own_helper(&self, group: &[&str]) -> Option<&'static str> {
        match &self.look {
            Look::Twin(twin) => twin.own_helper(group),
            Look::Own { .. } => self.helper?(group),
        }
    }

    /// Its stream twin's answer; an agent of its own locks none.
    fn worktree_lock(&self, reason: &str) -> Option<WorktreeLock> {
        match &self.look {
            Look::Twin(twin) => twin.worktree_lock(reason),
            Look::Own { .. } => None,
        }
    }

    fn branching(&self) -> Branching {
        self.branching
    }

    /// fuxx's own name for the message, until the agent says where it is (`Event::MessageNamed`).
    fn fresh_message_id(&self) -> Option<String> {
        self.branching
            .any()
            .then(crate::providers::new_uuid)
            .flatten()
    }

    /// Its id says it all: no file is read.
    fn branch_point(
        &self,
        _home: &std::path::Path,
        _start: &Start,
        message: &str,
    ) -> Result<BranchPoint, String> {
        if !self.branching.any() {
            return Err("This agent can't go back in a conversation".into());
        }
        branching::point(message)
    }

    fn replays_history(&self) -> bool {
        true
    }

    fn sends_images(&self) -> bool {
        true
    }

    fn catalog_on_start(&self) -> bool {
        true
    }

    /// Only for a client that lists its models without a session (M11bk: asked once after an update).
    fn catalog_probes(&self) -> Vec<Probe> {
        self.client.models_probe().into_iter().collect()
    }

    fn read_catalog(&self, outputs: &[String]) -> Result<Catalog, String> {
        self.client.read_models(outputs)
    }

    fn applies(&self, change: ChangeKind) -> Applies {
        match change {
            ChangeKind::Model | ChangeKind::Effort | ChangeKind::Mode => Applies::Live,
            ChangeKind::Folder => Applies::Restart,
        }
    }

    /// A stream twin's sessions are its twin's (the same folder); an agent of its own asks its client.
    fn session_home(&self, env: &[(String, String)], home: &std::path::Path) -> Option<PathBuf> {
        match &self.look {
            Look::Twin(twin) => twin.session_home(env, home),
            Look::Own { .. } => self.client.session_home(env, home),
        }
    }

    fn session_files(
        &self,
        home: &std::path::Path,
        project: &std::path::Path,
        id: &str,
    ) -> Vec<PathBuf> {
        match &self.look {
            Look::Twin(twin) => twin.session_files(home, project, id),
            Look::Own { sessions, .. } => {
                sessions.map_or_else(Vec::new, |s| (s.files)(home, project, id))
            }
        }
    }

    fn delete_way(&self, id: &str) -> crate::providers::DeleteWay {
        match &self.look {
            Look::Twin(twin) => twin.delete_way(id),
            Look::Own { sessions, .. } => {
                sessions.map_or(crate::providers::DeleteWay::None, |s| (s.delete)(id))
            }
        }
    }

    fn catalog_key(&self) -> String {
        crate::providers::protocol::tab_provider(self.agent(), crate::providers::Protocol::Acp)
    }

    fn spawn_failure(&self, message: &str, start: &Start) -> Option<String> {
        // A folder that's gone fails the same way ("os error 2"): only a missing program is said this way.
        if !start.cwd.is_dir() {
            return None;
        }
        let missing = message.contains("os error 2") || message.contains("No such file");
        let install = (self.install)()?;
        missing.then(|| {
            format!(
                "`{}` isn't installed. Install it with: `{install}`",
                self.program()
            )
        })
    }
}
