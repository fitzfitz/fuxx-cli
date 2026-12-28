//! fuxx's agent event language (M11aa): what a provider's translator says happened (`Event`, `Past`), the
//! questions, plans, pictures and todos inside it, and what fuxx asks an agent to do (`Action`).

use super::*;
use std::time::Instant;

/// What the host can do to one subagent, and how its agent tells of it, as the agent says when
/// it starts (M11ar; the lanes chore, 2026-11-24).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LaneControls {
    /// Stop this subagent alone (`Action::StopSubagent`).
    pub stop: bool,
    /// A message can reach it while it runs (`Action::Relay`, through Main): Claude's
    /// background subagents. A foreground one runs inside Main's step: Main can't pass a note
    /// on until it ends.
    pub message: bool,
    /// A step under it after its end means it works again (agy's woken subagents, whose
    /// transcript is the only sign). Claude says a resume itself (`Event::SubagentResumed`):
    /// a late step never reopens its lane.
    pub woken_by_steps: bool,
    /// No call of Main's stands for it: its steps leave Main from the start (an ACP agent's subagent is a session of
    /// its own, and the call that started it never reaches fuxx). Else they leave once the call that started it is
    /// there (Claude's Task row).
    pub without_call: bool,
}

/// How a subagent ended.
#[derive(Clone, Debug, PartialEq)]
pub enum LaneEnd {
    Done,
    Failed(String),
    Stopped,
}

/// One background shell in the agent's own list of what runs (M11bl).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveTask {
    pub id: String,
    pub description: String,
    /// ■ works on it, as `Event::ShellStarted::stop`.
    pub stop: bool,
}

/// How a background shell ended (chore 16).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellEnd {
    Done,
    Failed,
    /// Stopped (by ■, or the agent's own stop).
    Stopped,
}

/// One piece of a resumed conversation's history: something you said (with its id in the
/// agent's record, when it has one: batch 3, chore 2), or an event of the agent's.
#[derive(Clone, Debug, PartialEq)]
pub enum Past {
    You {
        text: String,
        id: Option<String>,
    },
    /// A message of yours fuxx asked Main to pass to subagent `to` (a lane), or (`about`) to
    /// answer about it; `text` is your words, never the frame round them (the lanes chore).
    Relay {
        text: String,
        id: Option<String>,
        to: String,
        about: bool,
    },
    Event(Event),
}

#[cfg(any(test, feature = "test-support", feature = "ui-shots"))]
impl Past {
    /// Something you said, with no id.
    pub fn you(text: impl Into<String>) -> Past {
        Past::You {
            text: text.into(),
            id: None,
        }
    }
}

/// The new text of one edit, as the provider read it from the call (M11ag).
#[derive(Clone, Debug, PartialEq)]
pub enum EditText {
    /// Text the edit put in the file.
    Inserted(String),
    /// The call replaced the whole file.
    WholeFile,
    /// The edit only removed text (its new text is empty).
    Removed,
    /// The call writes its file, and the provider says there is no note for it (a notebook
    /// edit, an edit with no new text given). Not the same as no texts at all: that is an agent
    /// that gives none, whose edits get their notes the light way.
    NoNote,
}

/// Where a compaction is (`Event::Compaction`; the compaction chore, 2026-12-05).
#[derive(Clone, Debug, PartialEq)]
pub enum Compaction {
    Running,
    Done,
    /// The agent's reason (empty when it gave none).
    Failed(String),
    Stopped,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// The agent cleared its conversation (Claude's `/clear`): what was said goes; a `Started`
    /// with the new id follows.
    Cleared,
    Started {
        conversation: String,
        model: Option<String>,
    },
    TextDelta {
        message: String,
        text: String,
        /// The tool call of the sub-agent that said it; `None` for the main agent.
        parent: Option<String>,
    },
    MessageDone {
        message: String,
        text: String,
        parent: Option<String>,
    },
    ToolStarted {
        id: String,
        name: String,
        summary: String,
        parent: Option<String>,
        detail: Option<ToolDetail>,
        /// The files the call writes, as the provider read them (absolute, or relative to the
        /// agent's cwd); empty for a call that writes none.
        writes: Vec<String>,
        /// What the call put in those files, for finding its lines (M11ag); empty for a call
        /// with no text to hand over.
        texts: Vec<EditText>,
    },
    ToolFinished {
        id: String,
        ok: bool,
        summary: String,
        output: Option<String>,
    },
    /// What tool call `id` does (the agent activity chore): sent right after its `ToolStarted`
    /// (the call as planned) and right after its `ToolFinished` (the final one); history
    /// replays the same pairs.
    Activity {
        id: String,
        activity: crate::agent_activity::Activity,
    },
    Todo(Vec<TodoItem>),
    Permission {
        id: String,
        tool: String,
        what: String,
        /// The tool's raw input, for a tool with no readable form (`what` alone can't say it);
        /// empty when `what` is all there is to read (chore 25: a Bash command).
        detail: String,
        always: Option<String>,
        /// What the call is for, in the agent's own words (chore 25: a Bash call's
        /// `description`): the card's title. None: "<agent> wants to run <tool>".
        about: Option<String>,
        /// The subagent (lane id) that asks; `None`: the main agent.
        by: Option<String>,
        /// The agent's plan, when this asks to leave plan mode with it (the 2026-11-25 chores:
        /// Claude's `ExitPlanMode`): its card shows the plan, and `AlwaysAllow` approves it
        /// with edits accepted from then on.
        plan: Option<PlanDraft>,
    },
    /// The agent asks you to choose (batch 3, chore 8: Claude's `AskUserQuestion`), answered by
    /// `Action::Answer` (or skipped by `Action::Deny`). `id`: the tool call's, whose own
    /// `ToolFinished` closes it. Not a tool row.
    Question {
        id: String,
        questions: Vec<Question>,
        /// The subagent (lane id) that asks; `None`: the main agent.
        by: Option<String>,
    },
    /// The agent stopped waiting on its ask `id` (a permission's or a question's, as the card
    /// is keyed) before you answered: Claude's `control_cancel_request` ("Permission request
    /// withdrawn unanswered", a Stop or the session ending). The card settles at once.
    AskWithdrawn {
        id: String,
    },
    /// A past question's reply as its result says it (the design review of batch 3, chore 8):
    /// your answers, one per question in order (`None`: you skipped it). Restored history only;
    /// a question closed already keeps its reply.
    QuestionReplied {
        id: String,
        answers: Option<Vec<QAnswer>>,
    },
    /// A subagent started (M11ar), its steps hanging under the tool call `id` (their `parent`);
    /// `parent`: the lane that started it, when nested.
    SubagentStarted {
        id: String,
        parent: Option<String>,
        label: String,
        kind: String,
        task: String,
        model: Option<String>,
        controls: LaneControls,
    },
    /// What a subagent has done so far, as far as its agent says.
    SubagentProgress {
        id: String,
        tokens: Option<u64>,
        tools: Option<u32>,
        last_tool: Option<String>,
    },
    SubagentEnded {
        id: String,
        end: LaneEnd,
    },
    /// Subagent `id` (a lane that started before) runs again (the lanes chore: Claude re-sends
    /// `task_started` for the same task when Main's SendMessage resumes it, or it wakes):
    /// its lane goes on, with `controls` as they are now and what Main `said` to it.
    SubagentResumed {
        id: String,
        controls: LaneControls,
        said: Option<String>,
    },
    /// Main's tool call `call` sent subagent `lane` a message (Claude's SendMessage): a
    /// relay to it is delivered.
    PassedOn {
        call: String,
        lane: String,
    },
    /// A background shell started (chore 16: Claude's `run_in_background` Bash): `id` its
    /// task's (what `Action::StopShell` names), `call` the tool call that started it, the
    /// agent's `description`, the `command`, and the file its output goes to, when said.
    ShellStarted {
        id: String,
        call: String,
        description: String,
        command: String,
        output: Option<PathBuf>,
        /// ■ works on it (`Action::StopShell`): the agent can stop it (M11bj).
        stop: bool,
        /// Its process, when only that is known (M11bj: Gemini's, watched by the tab for its end).
        pid: Option<u32>,
        /// When it started, when that was before it is told (M11bl: a command moved to the background); else now.
        since: Option<Instant>,
    },
    /// Every background shell the agent says runs now (M11bl: Claude's own list, sent whole on every change).
    ShellsLive(Vec<LiveTask>),
    /// Background shell `id`'s output's latest line, as the agent pushed it (M11bj: Codex).
    ShellLine {
        id: String,
        line: String,
    },
    /// Background shell `id` ended (`output`: its file, when said).
    ShellEnded {
        id: String,
        end: ShellEnd,
        output: Option<PathBuf>,
    },
    /// The agent read one of your messages (Claude's `--replay-user-messages` echo): in the
    /// turn running, or starting its own. `id`: the message's (`Action::Send`'s), when it says.
    Taken {
        id: Option<String>,
    },
    /// The answer to `Action::CancelQueued` for message `id` (batch 3, wave 3): whether it
    /// went (false: the agent had taken it in already, or refused).
    QueuedCancelled {
        id: String,
        cancelled: bool,
    },
    /// The answer to `Action::RewindFiles` for message `message` (batch 3, chore 2).
    FilesRewound {
        message: String,
        dry_run: bool,
        outcome: FileRewind,
    },
    /// Read this file's new lines as subagent `id`'s, through the translator's
    /// `decode_followed` (agy writes a subagent's steps to its own transcript). `main`: the
    /// main conversation's own record (agy's questions are only there), read as often as a
    /// working lane's; `id` then names no lane.
    Follow {
        id: String,
        path: PathBuf,
        main: bool,
    },
    Usage {
        context_pct: Option<u8>,
        cost_usd: Option<f64>,
    },
    TurnDone {
        ok: bool,
        message: Option<String>,
    },
    Notice(String),
    /// The agent compacts its conversation (`id`: which compaction): it began, or how it ended.
    Compaction {
        id: String,
        state: Compaction,
    },
    Error(String),
    /// A resumed conversation's history, sent by the agent itself (M11av: ACP's `session/load` replays it), shown
    /// as `Provider::history`'s is.
    History(Vec<Past>),
    /// Tool call `id` changed as it ran (M11av: ACP fills a call in over updates): its new `summary` and `detail`
    /// (None: as they were), and files it now writes that it hadn't named (named once).
    ToolChanged {
        id: String,
        summary: Option<String>,
        detail: Option<ToolDetail>,
        writes: Vec<String>,
        texts: Vec<EditText>,
        parent: Option<String>,
    },
    /// The provider's own start answered the catalog.
    Catalog(Catalog),
    /// The agent's guess at your next message, after a turn of the main conversation (Claude's
    /// `prompt_suggestion`); never empty.
    Suggestion(String),
    /// The logins the agent offers to run in a terminal (ACP terminal auth, M11aw), each a whole
    /// command: its tab's Log in runs the first.
    LoginMethods(Vec<Vec<String>>),
    /// The names of the skills the agent has (the cache marks those commands `Skill`).
    Skills(Vec<String>),
    /// A usage limit changed state.
    RateLimit(RateLimit),
    /// The permission mode the agent says it runs in now, also one it changed to itself (a
    /// plan approved leaves plan mode): the tab follows it unless a change of yours is pending.
    Mode(String),
    /// The agent refused mode `asked` for this account and runs in `running` instead (agy:
    /// "--mode auto is not available … continuing in the default mode"): the tab follows
    /// `running`, says so once, and new tabs of this agent start in `running` from then on.
    ModeRefused {
        asked: String,
        running: String,
    },
    /// The agent answered a live change (`Action::SetModel` …): `ok` with the value it now
    /// uses, else not, `value` saying why.
    Applied {
        kind: ChangeKind,
        value: String,
        ok: bool,
    },
}

/// One question of an `Event::Question`: its chip (`header`, maybe empty), its words (`text`,
/// kept exactly: the answer is keyed by them), its options, and whether several may be picked.
#[derive(Clone, Debug, PartialEq)]
pub struct Question {
    pub header: String,
    pub text: String,
    pub options: Vec<QOption>,
    pub multi: bool,
}

/// One option of a `Question`: its label, a line saying what it means (maybe empty), and what
/// it would look like (`preview`, shown in a monospace well; single-select only).
#[derive(Clone, Debug, PartialEq)]
pub struct QOption {
    pub label: String,
    pub description: String,
    pub preview: Option<String>,
}

/// Your answer to one `Question`: the labels picked (in the options' order) and any words of
/// your own ("Other"). Both empty: not answered (left out of what is sent).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct QAnswer {
    pub labels: Vec<String>,
    pub other: Option<String>,
}

impl QAnswer {
    /// Nothing picked and no words of your own.
    pub fn is_empty(&self) -> bool {
        self.labels.is_empty() && self.other.as_deref().is_none_or(|o| o.trim().is_empty())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ToolDetail {
    Diff { path: String, unified: String },
    Command(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct TodoItem {
    pub text: String,
    pub state: TodoState,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TodoState {
    Done,
    Active,
    Pending,
}

/// A task list entry as the ACP side reads it (an ACP plan, Codex's, agy's steps).
impl From<fuxx_acp::PlanEntry> for TodoItem {
    fn from(e: fuxx_acp::PlanEntry) -> Self {
        TodoItem {
            text: e.text,
            state: match e.state {
                fuxx_acp::PlanState::Done => TodoState::Done,
                fuxx_acp::PlanState::Active => TodoState::Active,
                fuxx_acp::PlanState::Pending => TodoState::Pending,
            },
        }
    }
}

/// An image to send with a message: its type (`image/png`), its bytes and the same as base64
/// (made once by `new`, which is for a background thread: encoding up to 5 MB is not for the
/// UI thread, so a translator only copies `data`).
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub media_type: &'static str,
    pub bytes: Arc<[u8]>,
    pub data: Arc<str>,
    /// The marker the message's text names it by (`[Image #1]`, a pasted image), sent just
    /// before it so the agent knows which picture the text means; none for a file's.
    pub label: Option<Arc<str>>,
}

impl Picture {
    pub fn new(media_type: &'static str, bytes: Vec<u8>) -> Self {
        let data = Arc::from(base64(&bytes));
        Picture {
            media_type,
            bytes: Arc::from(bytes),
            data,
            label: None,
        }
    }
}

/// The biggest image a provider takes, in bytes: of the file itself, or of its base64 (an
/// image sent in the message, whose limit is on the encoded size).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ImageLimit {
    Raw(usize),
    Encoded(usize),
}

impl ImageLimit {
    /// The biggest file that fits: base64 is 4 digits for every 3 bytes (or part of 3).
    pub fn raw_max(self) -> usize {
        match self {
            ImageLimit::Raw(max) => max,
            ImageLimit::Encoded(max) => max / 4 * 3,
        }
    }

    /// Whether an image of `len` bytes is taken (checked before it is encoded).
    pub fn fits(self, len: usize) -> bool {
        match self {
            ImageLimit::Raw(max) => len <= max,
            ImageLimit::Encoded(max) => len.div_ceil(3) * 4 <= max,
        }
    }

    /// The notice for image `name` that is too big for the agent called `label`: not attached.
    pub fn refusal(self, label: &str, name: &str) -> String {
        match self {
            ImageLimit::Raw(max) => format!("Image over {} MB: {name}", megabytes(max)),
            ImageLimit::Encoded(_) => format!(
                "Image too big for {label} ({} MB max): {name}",
                megabytes(self.raw_max())
            ),
        }
    }
}

/// `bytes` in MB (MiB), as few digits as it needs: `5`, `3.75`.
fn megabytes(bytes: usize) -> String {
    format!("{}", bytes as f64 / (1024.0 * 1024.0))
}

/// `bytes` as standard base64 (RFC 4648, padded).
pub fn base64(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(DIGITS[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// A plan the agent asks you to approve (the 2026-11-25 chores): its title (`plan_title`), its
/// markdown, and the file it was written to.
#[derive(Clone, Debug, PartialEq)]
pub struct PlanDraft {
    pub title: String,
    pub markdown: String,
    pub file: Option<std::path::PathBuf>,
}

/// A plan's title: its first `# ` heading, a leading "Plan:" taken off; else "Plan".
pub fn plan_title(markdown: &str) -> String {
    markdown
        .lines()
        .find_map(|l| l.strip_prefix("# "))
        .map(|t| {
            let t = t.trim();
            t.strip_prefix("Plan:").map_or(t, str::trim).to_string()
        })
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| "Plan".into())
}

/// How a tab starts a fresh conversation (M11ay `/new`, `/clear`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fresh {
    /// `Action::NewConversation` on the running agent, queued like a message.
    InPlace,
    /// A restart of the agent without resume, once the turn ends.
    Restart,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// A message; `images` go with it only for a provider that `sends_images` (the others get
    /// each image's path in `text`); `id` its id, from `Provider::fresh_message_id` (an agent
    /// that takes none ignores it).
    Send {
        text: String,
        images: Vec<Picture>,
        id: Option<String>,
        /// The `@`-picked files still in `text` (M11ay): sent as file references by an agent that takes them (Native
        /// agents); the others keep the paths in the text only.
        files: Vec<PathBuf>,
    },
    Allow {
        id: String,
    },
    AlwaysAllow {
        id: String,
    },
    /// Your answers to `Event::Question` `id`, one per question in its order (batch 3, chore 8).
    /// Skipping it is `Deny`. A provider that asked no such question writes nothing.
    Answer {
        id: String,
        answers: Vec<QAnswer>,
    },
    Deny {
        id: String,
        reason: Option<String>,
    },
    Interrupt,
    /// Read the account's usage windows now (View Usage opened; Codex answers, the others write nothing).
    ReadLimits,
    /// Start a fresh conversation in place (`/new`, `/clear`; M11ay), after whatever is queued before it: a provider
    /// whose `fresh` is `Fresh::InPlace` answers with `Event::Cleared`, the others write nothing.
    NewConversation,
    /// Compact the conversation (`/compact`) by the agent's own request: a provider whose `compacts` is true; the
    /// others write nothing.
    Compact,
    /// Stop subagent `lane` alone (a lane whose `controls.stop` is on).
    StopSubagent {
        lane: String,
    },
    /// Stop background shell `id` (an `Event::ShellStarted`'s; chore 16). A provider with no
    /// shells writes nothing.
    StopShell {
        id: String,
    },
    /// Your `text` for subagent `lane` (called `label`), sent to Main to pass on word for word
    /// (a provider that `relays_to_subagents`; the lanes chore): a message to Main in every
    /// other way (`id` as `Send`'s). Only the translator knows the lane's agent id.
    Relay {
        lane: String,
        label: String,
        text: String,
        id: Option<String>,
    },
    /// Your `text` to Main about subagent `lane` (called `label`), which it must not resume:
    /// finished, or (`live`) working inside Main's step.
    About {
        lane: String,
        label: String,
        text: String,
        id: Option<String>,
        live: bool,
    },
    /// Live changes (`Applies::Live`); a provider that can't take one writes nothing.
    SetModel {
        model: String,
    },
    SetEffort {
        effort: String,
    },
    SetMode {
        mode: String,
    },
    /// Allow request `id` and switch the session to `mode` with it (chore 26: a plan approved
    /// into `Provider::plan_into_mode`). A provider with no such answer writes nothing.
    AllowInto {
        id: String,
        mode: String,
    },
    /// Put the files back as they were before message `message` (`dry_run`: only say what would
    /// change); answered by `Event::FilesRewound`. A provider that can't writes nothing.
    RewindFiles {
        message: String,
        dry_run: bool,
    },
    /// Take back message `id`, sent but not read yet (batch 3, wave 3; a provider that
    /// `cancels_queued`); answered by `Event::QueuedCancelled`.
    CancelQueued {
        id: String,
    },
}
