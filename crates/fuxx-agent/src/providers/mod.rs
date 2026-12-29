//! Agent providers (M11aa): fuxx's own event language for an agent conversation, and the
//! translators that turn one agent's wire format into it. Pure and GPUI-free, and it knows no
//! agent by name here: each agent lives in its own file.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use fuxx_acp::ToolServer;

pub mod acp;
pub mod addresses;
pub mod agy;
pub mod answers;
mod carry;
pub mod claude;
pub mod codex;
mod commit_message;
mod event;
pub mod gemini;
pub mod logo;
pub mod opencode;
pub mod protocol;
mod shell_signals;

pub use carry::Carry;
pub use commit_message::*;
pub use event::*;
pub use logo::Logo;
pub use protocol::Protocol;
pub use shell_signals::ShellSignals;

/// What fuxx shows and decides about a provider without starting it.
pub struct ProviderInfo {
    /// Matches a preset name.
    pub name: &'static str,
    pub label: &'static str,
    /// The two-letter tab badge.
    pub badge: &'static str,
    /// How a sidebar row's line two names it, glyph then name ("✳ Claude", M11al §2.4).
    pub who: (&'static str, &'static str),
    pub badge_rgb: u32,
    /// Its logo, drawn in place of the badge (spec B-A); none keeps the letters.
    pub logo: Option<Logo>,
    /// Whether a turn can be stopped by asking the agent (`Action::Interrupt`); if not, Stop
    /// offers Force stop (ending the process) at once.
    pub interrupts: bool,
    pub modes: &'static [ModeChoice],
    pub default_mode: Option<&'static str>,
}

/// One permission mode a provider offers: the id it is passed as, the name the menu shows, and
/// a line saying what it does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModeChoice {
    pub id: &'static str,
    pub label: &'static str,
    pub about: &'static str,
}

/// What a provider can say about itself without a conversation: its models (with their effort
/// levels), its slash commands and the mode it runs in.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Catalog {
    pub models: Vec<ModelChoice>,
    /// The provider's built-in list stood in (it gave none): the menu says "(default list)".
    pub fallback_models: bool,
    pub commands: Vec<AgentCommand>,
    /// The mode the agent says it runs in.
    pub mode: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModelChoice {
    /// What the provider takes as the model (`--model <id>`).
    pub id: String,
    pub label: String,
    /// The full model name an alias stands for, when the provider says.
    pub resolves_to: Option<String>,
    pub efforts: Vec<EffortChoice>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EffortChoice {
    pub level: String,
    /// The model id that carries this effort, when the provider builds the effort into the id.
    pub model_id: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandKind {
    Command,
    Skill,
    Agent,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AgentCommand {
    pub name: String,
    pub about: String,
    pub kind: CommandKind,
    pub aliases: Vec<String>,
}

/// How a session an agent tab started is deleted (M11az).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeleteWay {
    /// It can't be: not recorded.
    None,
    /// Its `session_files`, removed (inside the agent's folder only).
    Files,
    /// The agent's own command (opencode: its database).
    Run(Vec<String>),
    /// Codex's own `thread/delete`, on a one-shot app-server.
    CodexThread,
}

/// Where an agent run only the Native way keeps a session, and how one is deleted (M11az).
pub struct SessionWays {
    /// The files and folders named by session `id` under the agent's folder `home`. Reads the disk.
    pub files: fn(home: &Path, project: &Path, id: &str) -> Vec<PathBuf>,
    pub delete: fn(id: &str) -> DeleteWay,
}

/// A short-lived process that answers part of the catalog: its command line, the lines to write
/// to its stdin, (when it keeps running) the stdout line that is the answer, and the environment
/// it runs with besides the login one (none for most).
#[derive(Clone, Debug)]
pub struct Probe {
    pub argv: Vec<String>,
    pub stdin: Vec<String>,
    pub until: Option<fn(&str) -> bool>,
    pub env: Vec<(String, String)>,
}

/// What a provider can do to go back in a conversation (batch 3, chore 2): cut it before one of
/// your messages in place (`rewind`), start a new conversation from that point (`fork`), and
/// undo the file changes made after it (`files`, through the agent's own checkpoints).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Branching {
    pub rewind: bool,
    pub fork: bool,
    pub files: bool,
}

impl Branching {
    /// Whether it can go back at all.
    pub fn any(self) -> bool {
        self.rewind || self.fork
    }
}

/// Where a new conversation branches off an old one (`Start::branch`): conversation `from`, kept
/// up to and including chain entry `at` (`BranchPoint::parent`); `at` None (the first message
/// cut): nothing kept, a fresh conversation. The new one starts under `Start::new_id`.
#[derive(Clone, Debug, PartialEq)]
pub struct Branch {
    pub from: String,
    pub at: Option<String>,
}

/// One of your messages in its conversation's record: its id, and the entry before it (where a
/// branch that cuts the message resumes; None for the first).
#[derive(Clone, Debug, PartialEq)]
pub struct BranchPoint {
    pub message: String,
    pub parent: Option<String>,
}

/// The agent's answer to `Action::RewindFiles` (Claude's `rewind_files`): whether it can (or, not
/// a dry run, did) put the files back as they were before the message, why not, and what it
/// changes. `files` empty when it doesn't say.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FileRewind {
    pub can_rewind: bool,
    pub error: Option<String>,
    pub files: Vec<String>,
    pub insertions: Option<u64>,
    pub deletions: Option<u64>,
}

/// One group of usage limits (agy names its groups; Claude's lines make one nameless group).
#[derive(Clone, Debug, PartialEq)]
pub struct UsageGroup {
    pub name: String,
    pub about: Option<String>,
    pub limits: Vec<UsageLimit>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum UsageLimit {
    /// A limit fuxx could read: how much is left, and when it resets.
    Read {
        name: String,
        left_pct: u8,
        resets: Option<Reset>,
    },
    /// A line fuxx couldn't read, kept as the agent wrote it (never turned into a number).
    Text(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Reset {
    /// Unix seconds.
    At(i64),
    /// The agent's own words (`Nov 17 at 8:09pm`).
    Words(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LimitState {
    Fine,
    Close,
    Reached,
}

/// A change in a limit's state the agent announced while it ran.
#[derive(Clone, Debug, PartialEq)]
pub struct RateLimit {
    /// The limit's name, as its usage listing shows it.
    pub limit: String,
    pub state: LimitState,
    pub resets_at: Option<i64>,
    /// How much of it is used, when the agent says (Claude's stream does: M11ap, live usage).
    pub used_pct: Option<u8>,
}

/// What a change in the agent box changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChangeKind {
    Model,
    Effort,
    Mode,
    Folder,
}

/// How a provider takes a change (`Provider::applies`): in place on its running process, by
/// starting it again on the same conversation, or only in a new conversation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Applies {
    Live,
    Restart,
    /// No provider answers it today (Task 0: both carry a conversation on); the box's menus
    /// then say "applies to a new conversation".
    NextConversation,
}

/// How to start (or resume) a conversation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Start {
    pub cwd: PathBuf,
    pub resume: Option<String>,
    /// A new conversation's id, chosen by fuxx (`Provider::fresh_conversation_id`): the
    /// provider starts it under that id when `resume` is None.
    pub new_id: Option<String>,
    pub mode: Option<String>,
    /// The model and effort chosen (as `Provider::model_flags` gives them); None: the agent's own.
    pub model: Option<String>,
    pub effort: Option<String>,
    pub extra_args: Vec<String>,
    /// Start a new conversation branched off an old one (batch 3, chore 2: Rewind and Fork),
    /// under `new_id`; it wins over `resume`. None: as `resume` and `new_id` say.
    pub branch: Option<Branch>,
    /// fuxx's own tools for the tab's agent (M11bf; none: it can't take them, or the start is no tab's).
    pub tools: Option<Tools>,
    /// What points the agent at the tab's account (M11aw; none: System): every process, probe and
    /// transcript of the tab uses it.
    pub env: Vec<(String, String)>,
}

/// A tool server handed to an agent: over its stdin as the session opens, or in a file its command line names
/// (`Provider::tools_file`). Either way the server's secret is in no command line and not in the agent's environment.
#[derive(Clone, Debug, PartialEq)]
pub enum Tools {
    Server(ToolServer),
    File(PathBuf),
}

/// Who locked a git worktree, as an agent's own reason says (`Provider::worktree_lock`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorktreeLock {
    pub pid: u32,
    /// The conversation itself moved there; else only a helper of its own works there.
    pub moved: bool,
}

pub trait Provider: Sync {
    fn info(&self) -> &'static ProviderInfo;
    /// The full command line, program first.
    fn argv(&self, start: &Start) -> Vec<String>;
    /// The command line that opens a conversation in the agent's own terminal UI.
    fn classic_argv(&self, conversation: &str) -> Vec<String>;
    /// The name its processes run as (`procs::program_name` of their command line).
    fn program(&self) -> &'static str;
    /// The conversation a running process of this agent works on, as `ps` shows its command
    /// line (`args`): Some only when its arguments name one by an id of this agent's shape.
    /// None is not "another conversation": the arguments may not say (or may be hidden).
    fn conversation_in_args(&self, _args: &str) -> Option<String> {
        None
    }
    /// Whether `id` has the shape of this agent's conversation ids: only such an id is typed
    /// into a shell (`classic_argv`, the classic view). None is, unless the provider says.
    fn is_conversation_id(&self, _id: &str) -> bool {
        false
    }
    /// An id for a new conversation, when the agent can be told to start one under it (R13,
    /// Ruling 40: `ps` then names the conversation from its first moment, so a process left
    /// running after a crash is seen as its holder). None: the agent picks its own id.
    fn fresh_conversation_id(&self) -> Option<String> {
        None
    }
    /// The model chip's text for the model the agent reports (`model`): as it is, unless the
    /// provider knows a shorter name for it.
    fn model_label(&self, model: &str) -> String {
        model.to_string()
    }
    /// Whether catalog model `id` stands for "the agent's own default" rather than naming a
    /// model (the chip then names the model it stands for by another entry).
    fn stands_for_default(&self, _id: &str) -> bool {
        false
    }
    /// What was said before in a resumed conversation (empty unless the provider can read it).
    /// Reads a file: call it off the UI thread.
    fn history(&self, _start: &Start) -> Vec<Past> {
        Vec::new()
    }
    /// How long a call of a tool fuxx gives it (`Start::tools`) may take, well inside the agent's own limit. None: it
    /// can't take a tool server for one session.
    fn tool_wait(&self) -> Option<Duration> {
        None
    }
    /// The file that gives it `server`, when it reads one (`Tools::File`). Default: it takes `Tools::Server`.
    fn tools_file(&self, _server: &ToolServer) -> Option<String> {
        None
    }
    fn translator(&self) -> Box<dyn Translator>;
    /// The translator for a run that starts as `start` says (M11av: an ACP translator opens or resumes its session
    /// itself; `suggestions`: fuxx's "Prompt suggestions" setting). Default: `translator`.
    fn translator_for(&self, _start: &Start, _suggestions: bool) -> Box<dyn Translator> {
        self.translator()
    }
    /// Whether the agent replays a resumed conversation's history itself (M11av: ACP's `session/load`), so the tab
    /// waits for it rather than saying the history couldn't be read. Default: no.
    fn replays_history(&self) -> bool {
        false
    }
    /// The key its menus (the catalog) are kept under for a folder (M11av: a protocol's menus are its own, so an ACP
    /// tab's never mix with a stream tab's). Default: its name.
    fn catalog_key(&self) -> String {
        self.info().name.to_string()
    }
    /// The line to show when its process couldn't start (`message`: the OS's words), when the provider can say it
    /// better (M11av: an ACP adapter that isn't installed). Default: none.
    fn spawn_failure(&self, _message: &str, _start: &Start) -> Option<String> {
        None
    }
    /// Whether the agent takes an image in the message itself (`Action::Send`'s `images`); if
    /// not, an image goes as its path in the text.
    fn sends_images(&self) -> bool {
        false
    }
    /// The biggest image it takes: by default 5 MB of the file (an agent told the image's path).
    fn image_limit(&self) -> ImageLimit {
        ImageLimit::Raw(5 * 1024 * 1024)
    }
    /// The short processes that answer the catalog, in the order `read_catalog` takes their
    /// outputs. None: the provider can't be asked.
    fn catalog_probes(&self) -> Vec<Probe> {
        Vec::new()
    }
    /// Its own process's start answers the catalog (`Event::Catalog`), so no probe runs while
    /// it runs.
    fn catalog_on_start(&self) -> bool {
        false
    }
    /// The catalog from the probes' outputs (stdout of each, in order).
    fn read_catalog(&self, _outputs: &[String]) -> Result<Catalog, String> {
        Err("no list".into())
    }
    /// The models to offer when the provider gave none.
    fn fallback_models(&self) -> Vec<ModelChoice> {
        Vec::new()
    }
    /// A model choice and an effort level to the `(model, effort)` values to start with
    /// (`Start::model`, `Start::effort`). Default: the model's id and the effort as chosen.
    fn model_flags(&self, model: &ModelChoice, effort: Option<&str>) -> (String, Option<String>) {
        (model.id.clone(), effort.map(String::from))
    }
    /// The command that asks the agent, once, for a commit message from `prompt` (M11aq's ✦),
    /// its answer on stdout as text; none for an agent that can't.
    fn message_probe(&self, _prompt: &str) -> Option<Probe> {
        None
    }
    /// The short process that prints the agent's usage limits ($0, outside any conversation).
    /// None: the agent has no usage command.
    fn usage_probe(&self) -> Option<Probe> {
        None
    }
    /// What makes `model` the same one from list to list (M11bk); None: never news. Default: its id.
    fn model_key(&self, model: &ModelChoice) -> Option<crate::model_news::ModelKey> {
        Some(crate::model_news::ModelKey::by_id(model))
    }
    /// How its program is updated (M11bk). Default: not by fuxx.
    fn updates(&self) -> Option<&'static crate::updates::Updates> {
        None
    }
    /// fuxx's first message to a program just updated, and its answer (it opens no conversation).
    fn hello_probe(&self) -> Option<Probe> {
        None
    }
    /// The usage limits from the probe's stdout; Err is the line to show.
    fn read_usage(&self, _output: &str) -> Result<Vec<UsageGroup>, String> {
        Err("Usage isn't available".into())
    }
    /// Whether View Usage has anything to show (a probe, or windows the agent says when asked): without, the box has
    /// no usage icon (the compaction chore, 2026-12-05).
    fn has_usage(&self) -> bool {
        self.usage_probe().is_some()
    }
    /// How a picked skill is written in the box (M11ay). Default `/name`.
    fn skill_text(&self, name: &str) -> String {
        format!("/{name}")
    }
    /// How the tab starts a fresh conversation (`/new`, `/clear`). Default: by a restart without resume.
    fn fresh(&self) -> Fresh {
        Fresh::Restart
    }
    /// Whether the agent compacts on `Action::Compact` (its own request, not a typed `/compact`).
    fn compacts(&self) -> bool {
        false
    }
    /// Whether what a resumed run said on its way out (its stderr tail, or an error row) means
    /// the conversation to resume doesn't exist: only then does the tab start a new one.
    fn unknown_conversation(&self, _said: &str) -> bool {
        false
    }
    /// How a change of `change` reaches a running conversation. Default: by a restart on the
    /// same conversation (the new flags).
    fn applies(&self, _change: ChangeKind) -> Applies {
        Applies::Restart
    }
    /// A live mode change reaches the running agent mid-turn too: its next tool call is asked
    /// in the new mode (chore 27, note 93). Default: no, it waits for the turn to end.
    fn mode_mid_turn(&self) -> bool {
        false
    }
    /// The mode a plan can be approved into (chore 26: Claude Code's own "approve and use auto
    /// mode"), one of `ProviderInfo::modes`. Default: none.
    fn plan_into_mode(&self) -> Option<&'static str> {
        None
    }
    /// The folders the agent itself knows (its own list of projects), under your `home`.
    /// Reads files: call it off the UI thread. Default: none.
    fn known_folders(&self, _home: &Path) -> Vec<PathBuf> {
        Vec::new()
    }
    /// The agent's own folder for a tab started with `env` (its account's, else yours under `home`), where its
    /// sessions are kept (M11az). Default: none — its sessions aren't recorded (agy, added agents).
    fn session_home(&self, _env: &[(String, String)], _home: &Path) -> Option<PathBuf> {
        None
    }
    /// The files and folders named by session `id` under the agent's folder `home` (M11az). Reads the disk: off the
    /// UI thread. Default: none.
    fn session_files(&self, _home: &Path, _project: &Path, _id: &str) -> Vec<PathBuf> {
        Vec::new()
    }
    /// How session `id` is deleted (M11az). Default: it can't be.
    fn delete_way(&self, _id: &str) -> DeleteWay {
        DeleteWay::None
    }
    /// The flags that ask the agent to guess your next message after each turn
    /// (`Event::Suggestion`), added while fuxx's "Prompt suggestions" is on. Default: none (the
    /// agent can't).
    fn suggestion_flags(&self) -> Vec<String> {
        Vec::new()
    }
    /// The environment set on the agent's own process (besides the login one): what it always
    /// needs (batch 3, chore 2: Claude's file checkpoints), and with `suggestions` (fuxx's
    /// "Prompt suggestions" on) what its guesses need. Default: none.
    fn process_env(&self, _suggestions: bool) -> Vec<(String, String)> {
        Vec::new()
    }
    /// A resumed conversation's state for its translator (`Translator::carry_on`), read off the UI thread beside its
    /// history (M11bj: Claude's task list). Default: none.
    fn resume_state(&self, _start: &Start) -> Option<Carry> {
        None
    }
    /// A reader of the agent's own background-shell messages on its native path (M11bj: Claude's). Default: none.
    fn shell_signals(&self) -> Option<Box<dyn ShellSignals>> {
        None
    }
    /// The name of the helper of the agent's own that a process and everything under it are, when they are nothing else
    /// (`group`: their command lines, the top one's first; M11bl): such a helper never keeps a quiet tab awake. Default: none.
    fn own_helper(&self, _group: &[&str]) -> Option<&'static str> {
        None
    }
    /// The process a git worktree's lock names, when `reason` is how this agent locks one (M11bm). Default: none.
    fn worktree_lock(&self, _reason: &str) -> Option<WorktreeLock> {
        None
    }
    /// What it can do to go back in a conversation (batch 3, chore 2). Default: nothing.
    fn branching(&self) -> Branching {
        Branching::default()
    }
    /// An id for a message about to be sent (`Action::Send`'s `id`), when the agent takes one and
    /// names the message by it after (its echo, `Event::Taken`; its record, `Past::You`). None:
    /// the agent names messages its own way, or not at all.
    fn fresh_message_id(&self) -> Option<String> {
        None
    }
    /// Where message `message` sits in the conversation `start` resumes (`Start::resume`), under
    /// your `home`: for a `Branch` that cuts it. Reads a file: call it off the UI thread. Err: the
    /// line to show. Default: it can't.
    fn branch_point(
        &self,
        _home: &Path,
        _start: &Start,
        _message: &str,
    ) -> Result<BranchPoint, String> {
        Err("This agent can't go back in a conversation".into())
    }
    /// A one-off process that undoes the file changes made since message `message` in the
    /// conversation `start` resumes, for when its own process isn't running (the live way is
    /// `Action::RewindFiles`). None: it can't (or `start` names no conversation of its shape).
    fn rewind_files_probe(&self, _start: &Start, _message: &str) -> Option<Probe> {
        None
    }
    /// Whether it can take back a message of yours it hasn't read yet (batch 3, wave 3:
    /// `Action::CancelQueued`, answered by `Event::QueuedCancelled`). Default: it can't (a
    /// message fuxx still holds can always be dropped).
    fn cancels_queued(&self) -> bool {
        false
    }
    /// The Edit hover action's tooltip on your message, for an agent that can't go back from
    /// fuxx (batch 3, chore 2): where its own rewind is. None: the generic words.
    fn edit_tip(&self) -> Option<&'static str> {
        None
    }
    /// Whether Main can pass your message to a running subagent (`Action::Relay`; the lanes
    /// chore). Default: it can't (the box in a lane talks to Main).
    fn relays_to_subagents(&self) -> bool {
        false
    }
    /// Whether a subagent's `kind` names nothing in particular (the subagent row chore: its
    /// row's tooltip then says just "Subagent"). Default: only an empty one.
    fn generic_lane_kind(&self, kind: &str) -> bool {
        kind.trim().is_empty()
    }
    /// Whether the agent's questions (`Event::Question`) are answered by an ordinary message
    /// rather than `Action::Answer`: it asked, didn't wait, and went on (agy's print mode skips
    /// its own `ask_question`; 2026-11-24). The card then sends your picks as a message, the tab
    /// doesn't wait on it, and Skip only closes it. Default: it waits for `Action::Answer`.
    fn questions_by_message(&self) -> bool {
        false
    }
    /// The card's footer line in that mode: why the agent went on, in its own words. None: no
    /// line.
    fn question_note(&self) -> Option<&'static str> {
        None
    }
}

pub trait Translator: Send {
    /// Lines written before the first message.
    fn hello(&mut self) -> Vec<String>;
    /// Which run of its tab this translator serves (1 for the first, then each respawn): the ids
    /// it gives cards are unique across a tab's runs (I6). Default: nothing to number.
    fn set_run(&mut self, _run: u64) {}
    /// One stdout line to zero or more events.
    fn decode(&mut self, line: &str) -> Vec<Event>;
    /// One action to the lines to write.
    fn encode(&mut self, action: &Action) -> Vec<String>;
    /// One line of a file the translator asked to have followed (`Event::Follow`) for subagent
    /// `lane`, to events (M11ar: agy's subagent transcripts). None by default.
    fn decode_followed(&mut self, _lane: &str, _line: &str) -> Vec<Event> {
        Vec::new()
    }
    /// One stderr line of the agent's process, to events (agy says there that it refused a
    /// mode: `Event::ModeRefused`). None by default.
    fn decode_stderr(&mut self, _line: &str) -> Vec<Event> {
        Vec::new()
    }
    /// Lines to write that `decode` produced (M11av: ACP answers the agent from what it reads). None by default.
    fn take_lines(&mut self) -> Vec<String> {
        Vec::new()
    }
    /// Its own state for the next translator of the conversation (a restart; M11bj). Default: none.
    fn carried(&self) -> Option<Carry> {
        None
    }
    /// The state the conversation's earlier translator (or its resume) left. Default: ignored.
    fn carry_on(&mut self, _carry: Carry) {}
    /// Events an action was answered with at once (`encode`), taken right after it is written; else they come
    /// with the next `decode`. None by default.
    fn take_events(&mut self) -> Vec<Event> {
        Vec::new()
    }
}

/// `extra` without the flags a provider sets itself (`owned`: each flag, and whether it takes a
/// value): a word naming one is dropped, with its value.
fn pass_through(extra: &[String], owned: &[(&str, bool)]) -> Vec<String> {
    let mut out = Vec::new();
    let mut skip_value = false;
    for arg in extra {
        if std::mem::take(&mut skip_value) {
            continue;
        }
        let name = arg.split_once('=').map_or(arg.as_str(), |(n, _)| n);
        match owned.iter().find(|(f, _)| *f == name) {
            // `--flag=value` carries its value; `--flag value` borrows the next word.
            Some((_, takes_value)) => skip_value = *takes_value && name == arg,
            None => out.push(arg.clone()),
        }
    }
    out
}

/// The value `args` give `flag` (`--flag value` or `--flag=value`), the last if several.
pub(crate) fn flag_value(args: &[String], flag: &str) -> Option<String> {
    let mut found = None;
    for (i, arg) in args.iter().enumerate() {
        if arg == flag {
            found = args.get(i + 1).cloned();
        } else if let Some(value) = arg.strip_prefix(flag).and_then(|r| r.strip_prefix('=')) {
            found = Some(value.to_string());
        }
    }
    found
}

/// Whether `word` has a UUID's shape (8-4-4-4-12 hex digits), as conversation ids have.
fn uuid_shaped(word: &str) -> bool {
    let groups: Vec<&str> = word.split('-').collect();
    groups.len() == 5
        && groups
            .iter()
            .zip([8, 4, 4, 4, 12])
            .all(|(g, n)| g.len() == n && g.chars().all(|c| c.is_ascii_hexdigit()))
}

/// A random (version 4) UUID, lower-case, from the system's random source; None if it can't
/// be read.
pub fn new_uuid() -> Option<String> {
    let mut b: [u8; 16] = fuxx_base::os::random_bytes()?;
    b[6] = (b[6] & 0x0f) | 0x40; // version 4
    b[8] = (b[8] & 0x3f) | 0x80; // the RFC 4122 variant
    let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
    Some(format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    ))
}

/// The conversation a command line (`ps`'s `args`) names after one of `flags` (`--flag <id>` or
/// `--flag=<id>`), the id of the provider's shape (`is_id`); any other word after one (a word of
/// a prompt `ps` joined in, a search) names nothing, and the search goes on.
fn conversation_after(args: &str, flags: &[&str], is_id: fn(&str) -> bool) -> Option<String> {
    let mut words = args.split_whitespace().peekable();
    while let Some(word) = words.next() {
        let value = match word.split_once('=') {
            Some((flag, value)) if flags.contains(&flag) => Some(value),
            _ if flags.contains(&word) => words.peek().copied(),
            _ => None,
        };
        if let Some(id) = value.filter(|v| is_id(v)) {
            return Some(id.to_string());
        }
    }
    None
}

fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or("")
}

/// `text`'s first line, cut to `max` characters with an ellipsis.
fn short(text: &str, max: usize) -> String {
    let line = first_line(text.trim_start());
    if line.chars().count() <= max {
        line.to_string()
    } else {
        let mut t: String = line.chars().take(max - 1).collect();
        t.push('…');
        t
    }
}

/// Every provider fuxx can run an agent tab with.
pub fn all() -> &'static [&'static dyn Provider] {
    static ALL: [&dyn Provider; 2] = [&claude::CLAUDE, &agy::AGY];
    &ALL
}

/// What the providers learned for every tab (Claude's context windows by model), forgotten: each
/// screenshot scene starts from nothing, whatever ran before it in the process.
pub fn forget_learned() {
    claude::forget_learned();
}

/// Whether this build stands a scrubbed home in for yours: the crate's own tests, the app's tests
/// (`test-support`) and the screenshot scenes (`ui-shots`) never read or show your folders.
pub const SCRUBBED_HOME: bool = cfg!(any(test, feature = "test-support", feature = "ui-shots"));

/// Your home folder as every provider sees it (`~` in a plan's path, Claude's transcripts, agy's
/// data folder): in a scrubbed build the fixtures' `/Users/me`, else `$HOME`.
pub fn here_home() -> Option<PathBuf> {
    if SCRUBBED_HOME {
        return Some(PathBuf::from("/Users/me"));
    }
    fuxx_base::paths::home()
}

/// The provider of a tab's provider id: `claude` is today's, `claude+acp` its ACP twin (M11av, `protocol`).
pub fn by_name(name: &str) -> Option<&'static dyn Provider> {
    match protocol::split(name) {
        (agent, Protocol::Acp) => acp::by_name(agent),
        // An agent fuxx runs only the Native way answers to its plain name too (its preset's).
        (agent, Protocol::Stream) => all()
            .iter()
            .copied()
            .find(|p| p.info().name == agent)
            .or_else(|| {
                acp::native_only(agent)
                    .then(|| acp::by_name(agent))
                    .flatten()
            }),
    }
}

/// Whether `command` is a program on `path_env` (the login PATH; none: this process's).
pub fn on_path(command: &str, path_env: Option<&str>) -> bool {
    program_path(command, path_env).is_some()
}

/// Where `command` is found first on `path_env` (none: this process's PATH).
pub fn program_path(command: &str, path_env: Option<&str>) -> Option<PathBuf> {
    let path = match path_env {
        Some(p) => p.to_string(),
        None => std::env::var("PATH").unwrap_or_default(),
    };
    std::env::split_paths(&path)
        .filter(|dir| !dir.as_os_str().is_empty())
        .map(|dir| dir.join(command))
        .find(|file| file.is_file())
}

#[cfg(test)]
mod commit_message_tests;

#[cfg(any(test, feature = "test-support"))]
pub mod test_support;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod pins_tests;

#[cfg(test)]
mod fixtures_tests;

#[cfg(test)]
mod tab_steps_tests;

#[cfg(test)]
mod tools_tests;
