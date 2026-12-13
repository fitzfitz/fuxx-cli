//! What a conversation is made of: its items (your messages, the agent's words, tools, asks, permissions,
//! notices), your answers and replies, relays to a subagent, and its lanes and their status.

use super::*;

pub const OUTPUT_KEEP_LINES: usize = 2_000;
pub const OUTPUT_KEEP_BYTES: usize = 256 * 1024;
/// The notice an agent tab shows once its conversation is opened in a terminal (R13): its own
/// process has stopped until you send from it again.
pub const PAUSED_NOTICE: &str = "Open in classic view — this tab is paused";

#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    Allowed,
    AlwaysAllowed,
    Denied(Option<String>),
    /// Allowed, and the session switched to mode `mode` (`label`, its picker name) with it: a
    /// plan approved into Auto (chore 26, note 93).
    ApprovedInto {
        mode: String,
        label: String,
    },
    /// The turn ended (or the process died) before you answered.
    Expired,
    /// The agent stopped waiting before you answered (it withdrew the ask).
    Withdrawn,
}

impl Answer {
    /// The request was allowed (any way).
    pub fn allows(&self) -> bool {
        matches!(
            self,
            Answer::Allowed | Answer::AlwaysAllowed | Answer::ApprovedInto { .. }
        )
    }
}

/// How a question of the agent's ended (batch 3, chore 8).
#[derive(Clone, Debug, PartialEq)]
pub enum Reply {
    /// Your answers, one per question (empty: answered elsewhere, or in a past session).
    Answered(Vec<QAnswer>),
    Skipped,
    /// The turn ended (or the process died, or its tool failed) before you answered.
    Expired,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    You {
        text: String,
        attachments: Vec<String>,
        /// Its id in the agent's record (batch 3, chore 2: `Provider::fresh_message_id`, or the
        /// history's), when the agent takes one: what Rewind and Fork name it by.
        id: Option<String>,
        /// The agent has read it (its echo, `Event::Taken`; anything in the history): only then
        /// can it be rewound or forked from.
        taken: bool,
        /// For a subagent (the lanes chore): Main is to pass it on, or answer about it.
        to: Option<Relay>,
    },
    /// Subagent `lane` runs again (the lanes chore): its last run `ended` so (a divider in its
    /// lane), and what Main `said` to it; `run` is the run it starts (2 for the first resume).
    Resumed {
        lane: String,
        ended: LaneStatus,
        said: Option<String>,
        run: u32,
    },
    Agent {
        message: String,
        text: String,
        done: bool,
        /// The tool call of the sub-agent that said it; `None` for the main agent.
        parent: Option<String>,
        /// Main's last words in a turn the agent said it ended (`TurnDone`; your report,
        /// 2026-12-11): the turn fold starts a new turn after it when the agent goes on by
        /// itself (a background task's report coming in) rather than after your message.
        ends_turn: bool,
    },
    Tool {
        id: String,
        name: String,
        summary: String,
        parent: Option<String>,
        running: bool,
        ok: Option<bool>,
        result: String,
        detail: Option<ToolDetail>,
        output: Option<String>,
        dropped_lines: usize,
        /// What the call does (the agent activity chore): its provider's, set at its start and
        /// replaced at its finish; None until the provider sends one.
        activity: Option<Box<Activity>>,
    },
    Todo(Vec<TodoItem>),
    Permission {
        id: String,
        tool: String,
        what: String,
        detail: String,
        always: Option<String>,
        /// What the call is for (`Event::Permission::about`, chore 25).
        about: Option<String>,
        answer: Option<Answer>,
        /// The subagent (lane id) that asks; `None`: the main agent.
        by: Option<String>,
        /// The plan it asks to approve (the 2026-11-25 chores); its card shows it.
        plan: Option<Box<crate::providers::PlanDraft>>,
    },
    /// The agent asks you to choose (batch 3, chore 8): open while `reply` is None.
    Question {
        id: String,
        questions: Vec<Question>,
        reply: Option<Reply>,
        /// The subagent (lane id) that asks; `None`: the main agent.
        by: Option<String>,
    },
    Notice(String),
    Error(String),
}

/// A message of yours for a subagent (the lanes chore, 2026-11-24): sent to Main, which passes
/// it on word for word (a relay), or answers about it (`about`, a lane it must not resume).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Relay {
    pub lane: String,
    pub about: bool,
    pub state: RelayState,
    /// Its place in its lane's rows once it settled (`items.len()` then): from then on it
    /// never moves; until then it is the lane's last row.
    pub settled_at: Option<usize>,
}

/// Where a relay is (`Relay::state`); read with `Item::You::taken` (held or taken).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum RelayState {
    /// Sent to Main, not passed on yet.
    Sent,
    /// Main's SendMessage to its subagent was seen.
    Delivered,
    /// Main's turn ended without passing it on.
    NotPassed,
    /// Its subagent finished before Main passed it on.
    LaneEnded,
}

/// A subagent (M11ar): its steps are the items whose `parent` is its `id`.
#[derive(Clone, Debug, PartialEq)]
pub struct Lane {
    pub id: String,
    /// The lane that started it, when nested (drawn flat for now).
    pub parent: Option<String>,
    pub label: String,
    pub kind: String,
    pub task: String,
    pub model: Option<String>,
    pub status: LaneStatus,
    pub tokens: Option<u64>,
    pub tools: Option<u32>,
    pub last_tool: Option<String>,
    pub controls: LaneControls,
    /// How many times it has started: 1, and one more for each resume (the lanes chore).
    pub runs: u32,
}

impl Lane {
    /// A subagent's lane as it starts: working, its first run, nothing counted yet.
    pub fn started(
        id: String,
        parent: Option<String>,
        label: String,
        kind: String,
        task: String,
        model: Option<String>,
        controls: LaneControls,
    ) -> Self {
        Lane {
            id,
            parent,
            label,
            kind,
            task,
            model,
            status: LaneStatus::Working,
            tokens: None,
            tools: None,
            last_tool: None,
            controls,
            runs: 1,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum LaneStatus {
    Working,
    /// It asked you something (a permission) and waits.
    Waiting,
    Done,
    Failed(String),
    Stopped,
    /// Its source stopped with no end said (the agent exited, a history cut off): it ended
    /// without a report (the lanes chore; never left spinning).
    Ended,
}

impl LaneStatus {
    /// Still going (working or waiting on you).
    pub fn live(&self) -> bool {
        matches!(self, LaneStatus::Working | LaneStatus::Waiting)
    }
}
