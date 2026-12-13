//! The conversation model (M11aa): folds a provider's `Event`s into chat items and a status.
//! Pure and GPUI-free.

use crate::agent_activity::{Activity, announces_failure};
use crate::providers::{
    Event, LaneControls, LaneEnd, Past, QAnswer, Question, TodoItem, ToolDetail,
};
use fuxx_term::status::Status;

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

#[derive(Clone, Default)]
pub struct Conversation {
    /// Changed only through `Items`' methods: each change is noted (the perf chore).
    items: crate::agent_items::Items,
    /// Your latest message's index (the chat's latest-prompt strip, chore after M11ar): kept as
    /// items come, so nothing scans the conversation for it.
    latest_you: Option<usize>,
    /// The agent's todo list's index (it is updated in place), for the plan tab (the 2026-11-24
    /// chores): read without a scan.
    todo_at: Option<usize>,
    /// The open questions' indexes, oldest first (batch 3, chore 8): kept as items come and
    /// rebuilt after anything moves them, so `status` scans nothing for them.
    open_asks: Vec<usize>,
    /// The subagents, in start order.
    lanes: Vec<Lane>,
    /// Where each lane started (`items.len()` then), by the lanes' order: a cut keeps the lanes
    /// started before it (batch 3, chore 2).
    lane_starts: Vec<usize>,
    conversation: Option<String>,
    model: Option<String>,
    cost_usd: Option<f64>,
    context_pct: Option<u8>,
    /// Messages sent and not yet read. Claude says when it reads one (`Taken`, its echo): a
    /// note sent mid-turn may be read in that same turn, with no `result` of its own (your
    /// report, 2026-11-22: Main stayed "Cultivating…" and Esc stuck on "Stopping…"). An agent
    /// that doesn't say (agy) answers each with its own turn: a `TurnDone` counts one.
    outstanding: u32,
    /// The agent says when it reads a message (a `Taken` has come).
    echoes: bool,
    /// Main's own activity (its words, its tools, reading a message) since the last `TurnDone`;
    /// a subagent's steps don't count.
    busy: bool,
    ended: bool,
    /// A turn has finished since the last `you`.
    finished: bool,
    /// Main's tool calls that delivered a relay, and the lane each went to (the lanes chore).
    passed_on: std::collections::HashMap<String, String>,
    /// The agent's questions are answered by a message (`Provider::questions_by_message`:
    /// agy, 2026-11-24): it went on without waiting, so an open one waits on nothing, and
    /// only you close it (an answer, a skip, another message).
    by_message: bool,
    /// Where the restored history ends (`items.len()` after `past`; 0: none restored): the
    /// agent activity chore's ledger shows only for a live turn.
    live_from: usize,
    /// Bumped whenever the lanes or the relays passed on change (the perf chore): which rows
    /// each view has and which tool rows stand alone follow them, so the tab's caches start
    /// again; the pill labels too.
    shape: u64,
    /// The background shells (chore 16): the shells tab and its popover.
    shells: crate::agent_shells::Shells,
    /// The agent's compactions (the compaction chore): the one running, those that ended.
    compactions: crate::agent_compaction::Compactions,
}

/// What `Conversation::cut_before` cut (batch 3, chore 2): kept for Undo Rewind until the next
/// send.
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)] // Batch 3 wave 2 (the Rewind/Fork UI) calls it.
pub struct Cut {
    /// Where it was cut (`restore` drops what came after it first).
    at: usize,
    items: Vec<Item>,
    lanes: Vec<Lane>,
    lane_starts: Vec<usize>,
}

#[allow(dead_code)] // Batch 3 wave 2 (the Rewind/Fork UI) calls it.
impl Cut {
    /// The cut items, your message first.
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    /// Your message the cut was made before (its text and attachments go back in the box).
    pub fn message(&self) -> Option<&Item> {
        self.items.first()
    }
}

impl Conversation {
    pub fn new() -> Self {
        Self::default()
    }

    /// The agent's questions are answered by a message (`by_message`).
    pub fn set_questions_by_message(&mut self, on: bool) {
        self.by_message = on;
    }

    /// The open questions are answered by a message (the card sends your picks as one).
    pub fn questions_by_message(&self) -> bool {
        self.by_message
    }

    /// Your message (not the card's) while a question the agent didn't wait on is open: it is
    /// left not answered (`Reply::Expired`).
    fn passed_over(&mut self) {
        if !self.by_message {
            return;
        }
        let open: Vec<String> = self
            .open_asks
            .iter()
            .filter_map(|&ix| match &self.items[ix] {
                Item::Question { id, .. } => Some(id.clone()),
                _ => None,
            })
            .collect();
        for id in open {
            self.reply(&id, Reply::Expired);
        }
    }

    pub fn apply(&mut self, event: Event) {
        // Main working: its own words or tools (not a subagent's). Not `Started`: agy says
        // `init` as it starts up, before anything is sent; a turn is counted by what was sent.
        if matches!(
            &event,
            Event::TextDelta { parent: None, .. }
                | Event::MessageDone { parent: None, .. }
                | Event::ToolStarted { parent: None, .. }
        ) {
            self.busy = true;
        }
        match event {
            Event::Cleared => {
                self.shape += 1;
                self.items.clear();
                self.open_asks.clear();
                self.latest_you = None;
                self.lanes.clear();
                self.lane_starts.clear();
                self.passed_on.clear();
                self.cost_usd = None;
                self.context_pct = None;
                self.finished = false;
                self.live_from = 0;
            }
            Event::Started {
                conversation,
                model,
            } => {
                self.conversation = Some(conversation);
                if model.is_some() {
                    self.model = model;
                }
            }
            Event::TextDelta {
                message,
                text,
                parent,
            } => {
                // A finished block is closed: a later block of the same message starts anew.
                match self.open_text(&message) {
                    Some(ix) => {
                        if let Item::Agent { text: t, .. } = &mut *self.items.get_mut(ix) {
                            t.push_str(&text);
                        }
                    }
                    None => self.items.push(Item::Agent {
                        message,
                        text,
                        done: false,
                        parent,
                        ends_turn: false,
                    }),
                }
            }
            Event::MessageDone {
                message,
                text,
                parent,
            } => match self.open_text(&message) {
                Some(ix) => {
                    if let Item::Agent { text: t, done, .. } = &mut *self.items.get_mut(ix) {
                        *t = text;
                        *done = true;
                    }
                }
                None => self.items.push(Item::Agent {
                    message,
                    text,
                    done: true,
                    parent,
                    ends_turn: false,
                }),
            },
            Event::ToolStarted {
                id,
                name,
                summary,
                parent,
                detail,
                writes: _,
                texts: _,
            } => {
                self.reopen(parent.as_deref());
                self.items.push(Item::Tool {
                    id,
                    name,
                    summary,
                    parent,
                    running: true,
                    ok: None,
                    result: String::new(),
                    detail,
                    output: None,
                    dropped_lines: 0,
                    activity: None,
                })
            }
            Event::Activity { id, activity } => self.set_activity(&id, activity),
            // Only into a chat that shows nothing of the conversation yet: a respawn's replay is already on screen (I1).
            Event::History(past) => {
                let shown = self.items.iter().any(|i| {
                    matches!(i, Item::You { .. } | Item::Agent { .. } | Item::Tool { .. })
                });
                if !shown {
                    self.past(past);
                }
            }
            Event::ToolChanged {
                id,
                summary,
                detail,
                ..
            } => self.change_tool(&id, summary, detail),
            Event::ToolFinished {
                id,
                ok,
                summary,
                output,
            } => {
                let call = self
                    .items
                    .iter()
                    .position(|i| matches!(i, Item::Tool { id: t, .. } if *t == id));
                if let Some(ix) = call {
                    if let Item::Tool {
                        running,
                        ok: tok,
                        result,
                        output: tout,
                        dropped_lines,
                        ..
                    } = &mut *self.items.get_mut(ix)
                    {
                        *running = false;
                        *tok = Some(ok);
                        *result = summary;
                        let (kept, dropped) = match output {
                            Some(o) => {
                                let (k, d) = cap_output(&o);
                                (Some(k), d)
                            }
                            None => (None, 0),
                        };
                        *tout = kept;
                        *dropped_lines = dropped;
                    }
                    return;
                }
                // A question's own tool (batch 3, chore 8) has no row: its result closes it.
                let asked = self.open_asks.iter().copied().find(
                    |&ix| matches!(&self.items[ix], Item::Question { id: q, .. } if *q == id),
                );
                if asked.is_some() {
                    let reply = if ok {
                        Reply::Answered(Vec::new())
                    } else {
                        Reply::Expired
                    };
                    self.reply(&id, reply);
                }
            }
            // A restored question's reply (the design review): what you chose, or skipped.
            Event::QuestionReplied { id, answers } => {
                let open = self
                    .open_asks
                    .iter()
                    .any(|&ix| matches!(&self.items[ix], Item::Question { id: q, .. } if *q == id));
                if open {
                    let reply = match answers {
                        Some(a) => Reply::Answered(a),
                        None => Reply::Skipped,
                    };
                    self.reply(&id, reply);
                }
            }
            Event::ShellStarted {
                id,
                call,
                description,
                command,
                output,
            } => {
                self.touch_call(&call);
                self.shells.start(crate::agent_shells::Shell {
                    id,
                    call,
                    description,
                    command,
                    output,
                    started: std::time::Instant::now(),
                    ended: None,
                    last_line: None,
                });
            }
            Event::ShellEnded { id, end, output } => {
                let now = std::time::Instant::now();
                if let Some(call) = self
                    .shells
                    .end(&id, end, output, now)
                    .map(|s| s.call.clone())
                {
                    self.touch_call(&call);
                }
            }
            Event::Todo(list) => match self.items.iter().position(|i| matches!(i, Item::Todo(_))) {
                Some(ix) => {
                    *self.items.get_mut(ix) = Item::Todo(list);
                    self.todo_at = Some(ix);
                }
                None => {
                    self.todo_at = Some(self.items.len());
                    self.items.push(Item::Todo(list));
                }
            },
            Event::Permission {
                id,
                tool,
                what,
                detail,
                always,
                about,
                by,
                plan,
            } => {
                self.mark_waiting(by.as_deref());
                self.items.push(Item::Permission {
                    id,
                    tool,
                    what,
                    detail,
                    always,
                    about,
                    answer: None,
                    by,
                    plan: plan.map(Box::new),
                })
            }
            Event::SubagentStarted {
                id,
                parent,
                label,
                kind,
                task,
                model,
                controls,
            } => {
                let lane = Lane {
                    id: id.clone(),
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
                };
                self.shape += 1;
                match self.lane_mut(&id) {
                    Some(old) => *old = lane,
                    None => {
                        self.lanes.push(lane);
                        self.lane_starts.push(self.items.len());
                    }
                }
            }
            Event::SubagentProgress {
                id,
                tokens,
                tools,
                last_tool,
            } => {
                if let Some(lane) = self.lane_mut(&id) {
                    if tokens.is_some() {
                        lane.tokens = tokens;
                    }
                    if tools.is_some() {
                        lane.tools = tools;
                    }
                    if last_tool.is_some() {
                        lane.last_tool = last_tool;
                    }
                }
            }
            Event::SubagentEnded { id, end } => {
                if let Some(lane) = self.lane_mut(&id) {
                    // A late report wins over a stop (agy's transcript can lag a poll).
                    let keep = matches!(lane.status, LaneStatus::Done | LaneStatus::Failed(_))
                        && end == LaneEnd::Stopped;
                    if !keep {
                        lane.status = match end {
                            LaneEnd::Done => LaneStatus::Done,
                            LaneEnd::Failed(why) => LaneStatus::Failed(why),
                            LaneEnd::Stopped => LaneStatus::Stopped,
                        };
                    }
                    self.settle_lane(&id);
                    // A relay Main hadn't passed on yet came too late.
                    self.settle_relays(|r, _| r.lane == id, RelayState::LaneEnded);
                }
            }
            // It runs again (the lanes chore): in its own lane, its place and label kept, its
            // old end a divider there.
            Event::SubagentResumed { id, controls, said } => {
                if let Some(lane) = self.lane_mut(&id) {
                    let ended = std::mem::replace(&mut lane.status, LaneStatus::Working);
                    lane.controls = controls;
                    lane.runs += 1;
                    let run = lane.runs;
                    self.items.push(Item::Resumed {
                        lane: id,
                        ended,
                        said,
                        run,
                    });
                }
            }
            // Main messaged a subagent: the oldest relay to it waiting is delivered.
            Event::PassedOn { call, lane } => {
                let at = self.items.len();
                let waiting = self.items.iter().position(|i| {
                    matches!(i, Item::You { to: Some(r), .. }
                        if r.lane == lane && !r.about && r.state == RelayState::Sent)
                });
                if let Some(ix) = waiting {
                    if let Item::You { to: Some(r), .. } = &mut *self.items.get_mut(ix) {
                        r.state = RelayState::Delivered;
                        r.settled_at = Some(at);
                    }
                    self.passed_on.insert(call, lane);
                    self.shape += 1;
                }
            }
            Event::Question { id, questions, by } => {
                self.mark_waiting(by.as_deref());
                self.open_asks.push(self.items.len());
                self.items.push(Item::Question {
                    id,
                    questions,
                    reply: None,
                    by,
                })
            }
            // The tab follows the file; nothing to show yet.
            Event::Follow { .. } => {}
            // The agent read one of your messages (in this turn, or starting its own): the one
            // of that id, or (none said) the oldest not read yet.
            Event::Taken { id } => {
                self.echoes = true;
                self.outstanding = self.outstanding.saturating_sub(1);
                self.busy = true;
                self.mark_taken(id.as_deref());
            }
            // The tab acts on a file rewind's answer (batch 3, chore 2); nothing to show here.
            Event::FilesRewound { .. } => {}
            // The tab acts on it (`cancel_unread`).
            Event::QueuedCancelled { .. } => {}
            // The agent stopped waiting (Claude's `control_cancel_request`): the card settles
            // now, not at the turn's end. One answered already keeps its answer.
            Event::AskWithdrawn { id } => {
                let open_permission = self
                    .items
                    .iter()
                    .any(|i| matches!(i, Item::Permission { id: p, answer: None, .. } if *p == id));
                if open_permission {
                    self.answered(&id, Answer::Withdrawn);
                } else {
                    self.reply(&id, Reply::Expired);
                }
            }
            Event::Usage {
                context_pct,
                cost_usd,
            } => {
                if context_pct.is_some() {
                    self.context_pct = context_pct;
                }
                if cost_usd.is_some() {
                    self.cost_usd = cost_usd;
                }
            }
            Event::TurnDone { ok, message } => {
                // An agent that says when it reads each message (`Taken`: Claude's echo) has
                // counted already; one that doesn't answers each with its own turn (agy). A
                // failed or stopped turn drops what was queued behind it.
                self.outstanding = if !ok {
                    0
                } else if self.echoes {
                    self.outstanding
                } else {
                    self.outstanding.saturating_sub(1)
                };
                // A relay Main read in this turn (or any, when the turn failed: what was
                // queued is dropped) and didn't pass on.
                self.settle_relays(|_, taken| taken || !ok, RelayState::NotPassed);
                self.busy = false;
                self.finished = true;
                self.mark_turn_end();
                let stopped = self.compactions.turn_ended();
                self.compaction_line(stopped);
                self.settle();
                if !ok && let Some(text) = message {
                    // The translator reports one failure as `Error` then `TurnDone`.
                    let dup = matches!(self.items.last(), Some(Item::Error(e)) if *e == text);
                    if !dup {
                        self.items.push(Item::Error(text));
                    }
                }
            }
            Event::Notice(text) => self.items.push(Item::Notice(text)),
            Event::Compaction { id, state } => {
                let change = self.compactions.on(&id, &state);
                self.compaction_line(change);
            }
            // The catalog, the skills, the limits and the mode are the tab's, not the
            // conversation's.
            Event::Catalog(_)
            | Event::Suggestion(_)
            | Event::LoginMethods(_)
            | Event::Skills(_)
            | Event::RateLimit(_)
            | Event::Mode(_)
            | Event::ModeRefused { .. } => {}
            // A live model switch the agent confirmed: the id it now runs.
            Event::Applied {
                kind: crate::providers::ChangeKind::Model,
                value,
                ok: true,
            } => self.model = Some(value),
            Event::Applied { .. } => {}
            Event::Error(text) => self.items.push(Item::Error(text)),
        }
    }

    /// Main's last words since your latest message marked as ending the turn the agent just
    /// ended (`Item::Agent::ends_turn`), unless they are already: a turn with no words of its
    /// own marks nothing new.
    fn mark_turn_end(&mut self) {
        let from = self.latest_you.map_or(0, |you| you + 1);
        let last = (from..self.items.len())
            .rev()
            .find(|&ix| matches!(&self.items[ix], Item::Agent { parent: None, .. }));
        let Some(ix) = last else {
            return;
        };
        if matches!(
            &self.items[ix],
            Item::Agent {
                ends_turn: true,
                ..
            }
        ) {
            return;
        }
        if let Item::Agent { ends_turn, .. } = &mut *self.items.get_mut(ix) {
            *ends_turn = true;
        }
    }

    /// Message `message`'s block still streaming (the newest), if any.
    fn open_text(&self, message: &str) -> Option<usize> {
        self.items.open_text(message)
    }

    pub fn you(&mut self, text: String, attachments: Vec<String>) {
        self.you_as(text, attachments, None);
    }

    /// `you`, the message sent under `id` (`Provider::fresh_message_id`; batch 3, chore 2).
    pub fn you_as(&mut self, text: String, attachments: Vec<String>, id: Option<String>) {
        self.you_to(text, attachments, id, None);
    }

    /// Your `text` for subagent `lane`, sent to Main (the lanes chore): to pass on, or
    /// (`about`) to answer about it. A message to Main in every other way.
    pub fn relay(&mut self, text: String, id: Option<String>, lane: String, about: bool) {
        let to = Relay {
            lane,
            about,
            state: RelayState::Sent,
            settled_at: None,
        };
        self.you_to(text, Vec::new(), id, Some(to));
    }

    fn you_to(
        &mut self,
        text: String,
        attachments: Vec<String>,
        id: Option<String>,
        to: Option<Relay>,
    ) {
        self.passed_over();
        self.shells.you_sent();
        self.latest_you = Some(self.items.len());
        self.items.push(Item::You {
            text,
            attachments,
            id,
            taken: false,
            to,
        });
        self.outstanding += 1;
        self.ended = false;
        self.finished = false;
    }

    /// Your message `id`, not read yet, cancelled (batch 3, wave 3: the agent dropped it from
    /// its queue, or fuxx never wrote it): it goes, and no turn is waited on for it. False (and
    /// nothing changes) when there is no such unread message.
    pub fn cancel_unread(&mut self, id: &str) -> bool {
        let Some(ix) = self
            .items
            .iter()
            .rposition(|i| matches!(i, Item::You { id: Some(x), taken: false, .. } if x == id))
        else {
            return false;
        };
        self.items.remove(ix);
        for at in &mut self.lane_starts {
            if *at > ix {
                *at -= 1;
            }
        }
        let after = |i: &Item| matches!(i, Item::You { to: Some(Relay { settled_at: Some(at), .. }), .. } if *at > ix);
        self.items.change_where(after, |i| {
            if let Item::You {
                to:
                    Some(Relay {
                        settled_at: Some(at),
                        ..
                    }),
                ..
            } = i
            {
                *at -= 1;
            }
        });
        self.rebuild_asks();
        self.latest_you = self
            .items
            .iter()
            .rposition(|i| matches!(i, Item::You { .. }));
        self.outstanding = self.outstanding.saturating_sub(1);
        true
    }

    /// Your message `id` was read (none said: the oldest not read yet). Looked for from the
    /// newest back when named (it is nearly always the last), from the oldest when not.
    fn mark_taken(&mut self, id: Option<&str>) {
        let unread = |i: &Item| matches!(i, Item::You { taken: false, .. });
        let found = match id {
            Some(id) => self
                .items
                .iter()
                .rposition(|i| matches!(i, Item::You { id: Some(x), .. } if x == id)),
            None => self.items.iter().position(unread),
        };
        if let Some(ix) = found
            && let Item::You { taken, .. } = &mut *self.items.get_mut(ix)
        {
            *taken = true;
        }
    }

    /// Tool call `id`'s row as it now stands (M11av: ACP fills a call in over updates).
    fn change_tool(&mut self, id: &str, summary: Option<String>, detail: Option<ToolDetail>) {
        if let Some(ix) = self.items.tool_index(id)
            && let Item::Tool {
                summary: s,
                detail: d,
                ..
            } = &mut *self.items.get_mut(ix)
        {
            if let Some(summary) = summary {
                *s = summary;
            }
            if detail.is_some() {
                *d = detail;
            }
        }
    }

    /// A resumed conversation's history: what you said (shown, but not counted as a send
    /// waiting for its turn) and the agent's events, then settled (nothing in it runs or waits):
    /// it reads Done when anything was said.
    pub fn past(&mut self, past: Vec<Past>) {
        for piece in past {
            match piece {
                Past::You { text, id } => {
                    self.latest_you = Some(self.items.len());
                    self.items.push(Item::You {
                        text,
                        attachments: Vec::new(),
                        id,
                        taken: true,
                        to: None,
                    })
                }
                Past::Relay {
                    text,
                    id,
                    to,
                    about,
                } => {
                    self.relay(text, id, to, about);
                    self.mark_taken(None);
                }
                Past::Event(event) => self.apply(event),
            }
        }
        self.outstanding = 0;
        self.busy = false;
        // A relay never passed on in the history stays so.
        self.settle_relays(|_, _| true, RelayState::NotPassed);
        // A subagent with no end in the history was cut off (the app quit mid-run).
        self.stop_lanes(LaneStatus::Ended);
        self.settle();
        self.live_from = self.items.len();
    }

    /// Tool call `id`'s activity (the agent activity chore). A finished check that failed is
    /// "as planned" when the call's own words or the narration before its run announced it.
    fn set_activity(&mut self, id: &str, mut activity: Activity) {
        let Some(ix) = self
            .items
            .iter()
            .rposition(|i| matches!(i, Item::Tool { id: t, .. } if t == id))
        else {
            return;
        };
        let finished = matches!(&self.items[ix], Item::Tool { running: false, .. });
        if finished && activity.check_failed() {
            let announced = activity.said.as_deref().is_some_and(announces_failure)
                || self.narration_before(ix).is_some_and(announces_failure);
            // Only the first red run of a check in the run is the announced one: the same check
            // failing again after it is a real failure.
            let again = activity.check.as_ref().is_some_and(|check| {
                self.items[self.run_start(ix)..ix].iter().any(|i| match i {
                    Item::Tool {
                        activity: Some(a), ..
                    } => {
                        a.check_failed()
                            && a.check
                                .as_ref()
                                .is_some_and(|c| c.what == check.what && c.scope == check.scope)
                    }
                    _ => false,
                })
            });
            activity.planned_failure = activity.planned_failure || announced && !again;
        }
        if let Item::Tool { activity: slot, .. } = &mut *self.items.get_mut(ix) {
            *slot = Some(Box::new(activity));
        }
    }

    /// The agent's text just before the run of tool calls holding item `ix`, from the same
    /// agent (Main's, or the same lane's); None when your message comes first.
    pub fn narration_before(&self, ix: usize) -> Option<&str> {
        match self.run_head(ix)? {
            (at, true) => match &self.items[at] {
                Item::Agent { text, .. } => Some(text),
                _ => None,
            },
            _ => None,
        }
    }

    /// Where the run of tool calls holding item `ix` starts: just after its narration, your
    /// message or its lane's resume.
    fn run_start(&self, ix: usize) -> usize {
        self.run_head(ix).map_or(0, |(at, _)| at + 1)
    }

    /// The item that leads the run of tool calls holding item `ix`, and whether it is the
    /// agent's narration (else your message or the lane's resume); None for a non-tool or a run
    /// from the start.
    fn run_head(&self, ix: usize) -> Option<(usize, bool)> {
        let Some(Item::Tool { parent, .. }) = self.items.get(ix) else {
            return None;
        };
        self.items[..ix]
            .iter()
            .enumerate()
            .rev()
            .find_map(|(at, item)| match item {
                Item::Agent { parent: p, .. } if p == parent => Some((at, true)),
                Item::You { .. } => Some((at, false)),
                Item::Resumed { lane, .. } if parent.as_deref() == Some(lane.as_str()) => {
                    Some((at, false))
                }
                _ => None,
            })
    }

    /// Where the restored history ends (0: none restored).
    pub fn live_from(&self) -> usize {
        self.live_from
    }

    /// The agent couldn't be started: one error row, and the conversation is over (Done).
    pub fn failed_to_start(&mut self, message: &str) {
        self.ended = true;
        self.outstanding = 0;
        self.busy = false;
        self.stop_lanes(LaneStatus::Stopped);
        self.settle();
        self.items.push(Item::Error(message.to_string()));
    }

    /// Keep only the first `len` items (a resume that failed: what that run said goes, and a
    /// new conversation follows what came before). Nothing is left running or waiting.
    pub fn keep_first(&mut self, len: usize) {
        self.items.truncate(len);
        self.live_from = self.live_from.min(len);
        // Rare (a failed resume): the one still there is looked for once.
        if self.latest_you.is_some_and(|i| i >= len) {
            self.latest_you = self
                .items
                .iter()
                .rposition(|i| matches!(i, Item::You { .. }));
        }
        self.lanes.clear();
        self.lane_starts.clear();
        self.shape += 1;
        self.outstanding = 0;
        self.busy = false;
        self.ended = false;
        self.settle();
    }

    /// Rewind (batch 3, chore 2): the conversation cut before your message at `ix` — it and
    /// everything after it go, handed back as a `Cut` (for Undo Rewind, `restore`); the lanes
    /// started before it stay; nothing is left running or waiting. None (nothing cut) unless
    /// `ix` is a message of yours.
    #[allow(dead_code)] // Batch 3 wave 2 (the Rewind/Fork UI) calls it.
    pub fn cut_before(&mut self, ix: usize) -> Option<Cut> {
        if !matches!(self.items.get(ix), Some(Item::You { .. })) {
            return None;
        }
        // A lane's start is how many items there were then: one at `ix` or before began before
        // your message at `ix` was added.
        let keep = self.lane_starts.iter().take_while(|&&at| at <= ix).count();
        self.live_from = self.live_from.min(ix);
        self.shape += 1;
        let cut = Cut {
            at: ix,
            items: self.items.split_off(ix),
            lanes: self.lanes.split_off(keep),
            lane_starts: self.lane_starts.split_off(keep),
        };
        // Once, on a cut: the message before it.
        self.latest_you = self
            .items
            .iter()
            .rposition(|i| matches!(i, Item::You { .. }));
        self.outstanding = 0;
        self.busy = false;
        self.ended = false;
        self.finished = false;
        self.settle();
        Some(cut)
    }

    /// Fork (batch 3, chore 2): a copy of this conversation cut before your message at `ix`,
    /// with `head` as its first row and no conversation id of its own (the fork's comes when it
    /// starts). None unless `ix` is a message of yours. This one is left as it is.
    pub fn forked_before(&self, ix: usize, head: Item) -> Option<Conversation> {
        let mut fork = self.clone();
        fork.cut_before(ix)?;
        fork.items.insert(0, head);
        for at in &mut fork.lane_starts {
            *at += 1;
        }
        fork.rebuild_asks();
        fork.latest_you = fork.latest_you.map(|i| i + 1);
        fork.conversation = None;
        fork.cost_usd = None;
        fork.context_pct = None;
        Some(fork)
    }

    /// Undo Rewind (or a rewind that failed): what `cut_before` cut, back after what it kept;
    /// what was added since the cut (its "Rewound" notice, a send that failed) goes first. Lanes
    /// started since go too.
    pub fn restore(&mut self, cut: Cut) {
        self.items.truncate(cut.at);
        let keep = self
            .lane_starts
            .iter()
            .take_while(|&&at| at <= cut.at)
            .count();
        self.lanes.truncate(keep);
        self.lane_starts.truncate(keep);
        self.items.extend(cut.items);
        self.lanes.extend(cut.lanes);
        self.lane_starts.extend(cut.lane_starts);
        self.shape += 1;
        // Found again, not taken from the cut: something before the cut may have gone since
        // (an unread message cancelled), and the turn starts after your latest (the perf
        // chore's property test found it).
        self.latest_you = self
            .items
            .iter()
            .rposition(|i| matches!(i, Item::You { .. }));
        self.rebuild_asks();
    }

    /// A compaction's report on the chat: a new line, or the "Compacting…" one settled.
    fn compaction_line(&mut self, change: crate::agent_compaction::Change) {
        use crate::agent_compaction::{COMPACTING, Change};
        match change {
            Change::Nothing => {}
            Change::Add(line) => self.items.push(Item::Notice(line)),
            Change::Settle(line) => self.replace_notice(COMPACTING, &line),
        }
    }

    /// Notice `old` (its last one) says `new` instead, in its place; without one, `new` is added.
    pub fn replace_notice(&mut self, old: &str, new: &str) {
        let found = self
            .items
            .iter()
            .rposition(|i| matches!(i, Item::Notice(t) if t == old));
        match found {
            Some(ix) => *self.items.get_mut(ix) = Item::Notice(new.to_string()),
            None => self.items.push(Item::Notice(new.to_string())),
        }
    }

    pub fn answered(&mut self, id: &str, answer: Answer) {
        let mut asker = None;
        let found = self
            .items
            .iter()
            .position(|i| matches!(i, Item::Permission { id: pid, .. } if pid == id));
        if let Some(ix) = found
            && let Item::Permission { answer: a, by, .. } = &mut *self.items.get_mut(ix)
        {
            *a = Some(answer);
            asker = by.clone();
        }
        self.wake(asker.as_deref());
    }

    /// Question `id` answered, skipped or expired (batch 3, chore 8); one already closed keeps
    /// its reply.
    pub fn reply(&mut self, id: &str, reply: Reply) {
        let Some(k) = self
            .open_asks
            .iter()
            .position(|&ix| matches!(&self.items[ix], Item::Question { id: q, .. } if q == id))
        else {
            return;
        };
        let ix = self.open_asks.remove(k);
        let mut asker = None;
        if let Item::Question { reply: r, by, .. } = &mut *self.items.get_mut(ix) {
            *r = Some(reply);
            asker = by.clone();
        }
        self.wake(asker.as_deref());
    }

    /// Subagent `asker` works again once none of its questions (permissions or the agent's own
    /// questions) is open.
    fn wake(&mut self, asker: Option<&str>) {
        let Some(b) = asker else {
            return;
        };
        let still_asks = self.items.iter().any(|i| match i {
            Item::Permission {
                answer: None,
                by: Some(x),
                ..
            }
            | Item::Question {
                reply: None,
                by: Some(x),
                ..
            } => x == b,
            _ => false,
        });
        if !still_asks
            && let Some(lane) = self.lane_mut(b)
            && lane.status == LaneStatus::Waiting
        {
            lane.status = LaneStatus::Working;
        }
    }

    /// The open questions' indexes, from a scan: after anything moves items (rare).
    fn rebuild_asks(&mut self) {
        self.open_asks = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, i)| matches!(i, Item::Question { reply: None, .. }))
            .map(|(ix, _)| ix)
            .collect();
    }

    /// The subagents, in start order.
    pub fn lanes(&self) -> &[Lane] {
        &self.lanes
    }

    pub fn lane(&self, id: &str) -> Option<&Lane> {
        self.lanes.iter().find(|l| l.id == id)
    }

    fn lane_mut(&mut self, id: &str) -> Option<&mut Lane> {
        self.lanes.iter_mut().find(|l| l.id == id)
    }

    /// How many tool calls lane `id` has made.
    pub fn lane_steps(&self, id: &str) -> usize {
        self.items.steps(id)
    }

    /// How many items hang under tool call `id` (`parent_of`: its subagent's words, steps and
    /// resumes).
    pub fn kids(&self, id: &str) -> usize {
        self.items.kids(id)
    }

    /// The items under tool call `id` (`parent_of`), in order.
    pub fn under(&self, id: &str) -> Option<&std::collections::BTreeSet<usize>> {
        self.items.under(id)
    }

    /// Your messages relayed to a lane, in order.
    pub fn relays(&self) -> &std::collections::BTreeSet<usize> {
        self.items.relays()
    }

    /// The permissions and questions lane `lane` asked, in order.
    pub fn asked_by(&self, lane: &str) -> Option<&std::collections::BTreeSet<usize>> {
        self.items.asked_by(lane)
    }

    /// The open questions' indexes, oldest first.
    pub fn open_asks(&self) -> &[usize] {
        &self.open_asks
    }

    /// The open permissions' indexes, oldest first.
    pub fn open_permissions(&self) -> &std::collections::BTreeSet<usize> {
        self.items.open_permissions()
    }

    /// Tool call `id`'s index (its first).
    pub fn tool_index(&self, id: &str) -> Option<usize> {
        self.items.tool_index(id)
    }

    /// There is a tool call `id`.
    pub fn has_tool(&self, id: &str) -> bool {
        self.items.has_tool(id)
    }

    /// Whether `lane`'s steps leave Main for its own view: the call that started it is there, or no call ever stands
    /// for it (`LaneControls::without_call`, an ACP agent's subagent).
    pub fn steps_leave_main(&self, lane: &Lane) -> bool {
        lane.controls.without_call || self.has_tool(&lane.id)
    }

    /// The running tool calls' indexes, in order.
    pub fn running_tools(&self) -> &std::collections::BTreeSet<usize> {
        self.items.running()
    }

    /// Item `ix`'s version: bumped by every change to it (the perf chore).
    pub fn version(&self, ix: usize) -> u64 {
        self.items.version(ix)
    }

    /// The lowest item index changed since the last call (None: nothing changed): the tab
    /// derives its rows again from there.
    pub fn take_dirty(&mut self) -> Option<usize> {
        self.items.take_dirty()
    }

    /// Bumped when the lanes or the relays passed on change (`shape`).
    pub fn shape(&self) -> u64 {
        self.shape
    }

    /// Where the current turn starts: just after your latest message (0: none), as
    /// `agent_steps::turn_start` finds by a scan.
    pub fn turn_start(&self) -> usize {
        self.latest_you.map_or(0, |ix| ix + 1)
    }

    /// A step under a done lane whose agent wakes it by steps (agy): it works again. A stopped
    /// or failed one stays so (its lagging lines don't revive it), and so does any of Claude's
    /// (it says a resume itself: the lanes chore).
    fn reopen(&mut self, parent: Option<&str>) {
        if let Some(lane) = parent.and_then(|p| self.lane_mut(p))
            && lane.controls.woken_by_steps
            && lane.status == LaneStatus::Done
        {
            lane.status = LaneStatus::Working;
        }
    }

    /// Subagent `by` asks: it waits on you — only while it runs (an ask after its end changes
    /// nothing: the lanes chore).
    fn mark_waiting(&mut self, by: Option<&str>) {
        if let Some(lane) = by.and_then(|b| self.lane_mut(b))
            && lane.status.live()
        {
            lane.status = LaneStatus::Waiting;
        }
    }

    /// Each relay still waiting to be passed on that `which` picks (by it and whether Main has
    /// read it) settles `so`, where it is now.
    fn settle_relays(&mut self, which: impl Fn(&Relay, bool) -> bool, so: RelayState) {
        let at = self.items.len();
        let picked = |i: &Item| {
            matches!(i, Item::You { to: Some(r), taken, .. }
                if !r.about && r.state == RelayState::Sent && which(r, *taken))
        };
        self.items.change_where(picked, |i| {
            if let Item::You { to: Some(r), .. } = i {
                r.state = so.clone();
                r.settled_at = Some(at);
            }
        });
    }

    /// The lane Main's tool call `call` delivered a relay to (its row says so).
    pub fn passed_on(&self, call: &str) -> Option<&str> {
        self.passed_on.get(call).map(String::as_str)
    }

    /// Lane `id` ended: its steps stop running and its questions expire.
    fn settle_lane(&mut self, id: &str) {
        let under = |p: &Option<String>| p.as_deref() == Some(id);
        // Only what changes is touched (each change lays its row out again).
        let picked = |i: &Item| match i {
            Item::Tool {
                running: true,
                parent,
                ..
            } => under(parent),
            Item::Agent {
                done: false,
                parent,
                ..
            } => under(parent),
            Item::Permission {
                answer: None, by, ..
            }
            | Item::Question {
                reply: None, by, ..
            } => under(by),
            _ => false,
        };
        self.items.change_where(picked, |i| match i {
            Item::Tool { running, .. } => *running = false,
            Item::Agent { done, .. } => *done = true,
            Item::Permission { answer, .. } => *answer = Some(Answer::Expired),
            Item::Question { reply, .. } => *reply = Some(Reply::Expired),
            _ => {}
        });
        self.rebuild_asks();
    }

    /// The process was ended from here (Force stop, a restart for a change): its subagents
    /// stop, and nothing of theirs runs or waits on (no `process_ended` follows).
    pub fn process_gone(&mut self) {
        self.shells_gone();
        self.stop_lanes(LaneStatus::Stopped);
        self.settle();
    }

    /// The process is gone: every lane still going ends `so` (Stopped by fuxx, else Ended:
    /// no report came). A compaction still running stopped with it.
    fn stop_lanes(&mut self, so: LaneStatus) {
        for lane in &mut self.lanes {
            if lane.status.live() {
                lane.status = so.clone();
            }
        }
        let stopped = self.compactions.turn_ended();
        self.compaction_line(stopped);
    }

    pub fn process_ended(&mut self, code: Option<i32>, stderr_tail: &str) {
        self.ended = true;
        self.outstanding = 0;
        self.busy = false;
        self.shells_gone();
        self.stop_lanes(LaneStatus::Ended);
        self.settle();
        let tail = stderr_tail.trim();
        let what = match code {
            Some(c) => format!("The agent exited (code {c})"),
            None => "The agent was terminated".to_string(),
        };
        if code == Some(0) {
            // A clean exit is not an error, whatever it wrote to stderr.
            self.items.push(Item::Notice("The agent exited".into()));
        } else if tail.is_empty() {
            self.items.push(Item::Error(what));
        } else {
            self.items.push(Item::Error(format!("{what}: {tail}")));
        }
    }

    /// The tab's process was stopped for "Open in classic view" (R13): nothing runs or waits,
    /// one notice says so, and it reads Done. Not an exit: no error row.
    pub fn paused(&mut self) {
        self.paused_with(PAUSED_NOTICE);
    }

    /// `paused` with its own notice (a resumed tab that won't start because another process
    /// holds its conversation, R13).
    pub fn paused_with(&mut self, notice: &str) {
        self.ended = true;
        self.outstanding = 0;
        self.busy = false;
        self.stop_lanes(LaneStatus::Stopped);
        self.settle();
        self.items.push(Item::Notice(notice.into()));
    }

    /// A turn is over: nothing is still running and no question is still open — except under
    /// a lane still going (a background subagent outlives Main's turn; its own end settles it).
    fn settle(&mut self) {
        let live: Vec<String> = self
            .lanes
            .iter()
            .filter(|l| l.status.live())
            .map(|l| l.id.clone())
            .collect();
        let under_live = |p: &Option<String>| p.as_ref().is_some_and(|p| live.contains(p));
        let by_message = self.by_message;
        // Only what changes is touched (each change lays its row out again).
        let picked = |i: &Item| match i {
            Item::Tool {
                running: true,
                parent,
                ..
            } => !under_live(parent),
            Item::Agent {
                done: false,
                parent,
                ..
            } => !under_live(parent),
            Item::Permission {
                answer: None, by, ..
            } => !under_live(by),
            // One the agent didn't wait on stays open: only you close it.
            Item::Question {
                reply: None, by, ..
            } => !under_live(by) && !by_message,
            _ => false,
        };
        self.items.change_where(picked, |i| match i {
            Item::Tool { running, .. } => *running = false,
            Item::Agent { done, .. } => *done = true,
            Item::Permission { answer, .. } => *answer = Some(Answer::Expired),
            Item::Question { reply, .. } => *reply = Some(Reply::Expired),
            _ => {}
        });
        self.rebuild_asks();
    }

    pub fn items(&self) -> &[Item] {
        &self.items
    }

    /// Your latest message's index in `items`, if you said anything.
    pub fn latest_you(&self) -> Option<usize> {
        self.latest_you
    }

    /// The background shells (chore 16).
    pub fn shells(&self) -> &crate::agent_shells::Shells {
        &self.shells
    }

    /// The background shells, to note what their files say or that the popover was opened.
    pub fn shells_mut(&mut self) -> &mut crate::agent_shells::Shells {
        &mut self.shells
    }

    /// Scenes: the shells changed by `f` (dated back, given last lines), their rows drawn again.
    #[cfg(feature = "ui-shots")]
    pub fn shot_shells(&mut self, f: impl FnOnce(&mut Vec<crate::agent_shells::Shell>)) {
        f(self.shells.list_mut());
        let calls: Vec<String> = self
            .shells
            .list_mut()
            .iter()
            .map(|s| s.call.clone())
            .collect();
        for call in calls {
            self.touch_call(&call);
        }
    }

    /// The process is gone: its shells stopped, their rows drawn again.
    fn shells_gone(&mut self) {
        for call in self.shells.gone(std::time::Instant::now()) {
            self.touch_call(&call);
        }
    }

    /// Tool call `call`'s row is drawn again (its shell started or ended).
    fn touch_call(&mut self, call: &str) {
        if let Some(ix) = self.items.tool_index(call) {
            let _ = self.items.get_mut(ix);
        }
    }

    /// The agent's todo list, if it keeps one (the plan tab).
    pub fn todos(&self) -> Option<&[crate::providers::TodoItem]> {
        let at = self.todo_at?;
        match self.items.get(at) {
            Some(Item::Todo(list)) => Some(list),
            // An item before it was taken out (a cancelled message, a rewind): found again.
            _ => self.items.iter().rev().find_map(|i| match i {
                Item::Todo(list) => Some(list.as_slice()),
                _ => None,
            }),
        }
    }

    pub fn pending_permission(&self) -> Option<&Item> {
        let ix = *self.items.open_permissions().first()?;
        Some(&self.items[ix])
    }

    /// The oldest open question's index (batch 3, chore 8).
    pub fn pending_ask(&self) -> Option<usize> {
        self.open_asks.first().copied()
    }

    /// The oldest open ask of either kind (a permission or a question): the one the box and
    /// Enter answer.
    pub fn oldest_ask(&self) -> Option<usize> {
        let permission = self.items.open_permissions().first().copied();
        match (permission, self.pending_ask()) {
            (Some(p), Some(q)) => Some(p.min(q)),
            (p, q) => p.or(q),
        }
    }

    pub fn status(&self) -> Status {
        if self.ended {
            Status::Done
        } else if (!self.open_asks.is_empty() && !self.by_message)
            || self.pending_permission().is_some()
        {
            Status::Waiting
        } else if self.outstanding > 0 || self.busy {
            Status::Working
        } else if self.finished || !self.items.is_empty() {
            // Anything said (even replayed history) with no turn running reads Done.
            Status::Done
        } else {
            Status::Idle
        }
    }

    pub fn conversation(&self) -> Option<&str> {
        self.conversation.as_deref()
    }

    pub fn model(&self) -> Option<&str> {
        self.model.as_deref()
    }

    pub fn cost_usd(&self) -> Option<f64> {
        self.cost_usd
    }

    pub fn context_pct(&self) -> Option<u8> {
        self.context_pct
    }

    /// The first line of the first thing you said: at most 40 characters, then "…".
    pub fn title(&self) -> Option<String> {
        let text = self.items.iter().find_map(|i| match i {
            Item::You { text, .. } => Some(text),
            _ => None,
        })?;
        let line = text.lines().next()?.trim();
        if line.is_empty() {
            return None;
        }
        if line.chars().count() > 40 {
            Some(line.chars().take(40).collect::<String>() + "…")
        } else {
            Some(line.to_string())
        }
    }
}

/// Keep the last `OUTPUT_KEEP_LINES` lines and at most `OUTPUT_KEEP_BYTES` bytes (whole lines);
/// also report how many lines were dropped.
fn cap_output(output: &str) -> (String, usize) {
    let lines: Vec<&str> = output.lines().collect();
    let total = lines.len();
    let mut start = total.saturating_sub(OUTPUT_KEEP_LINES);
    // Drop whole lines from the front until the rest fits in the byte budget.
    let mut bytes: usize = lines[start..].iter().map(|l| l.len() + 1).sum::<usize>();
    bytes = bytes.saturating_sub(1);
    while start + 1 < total && bytes > OUTPUT_KEEP_BYTES {
        bytes = bytes.saturating_sub(lines[start].len() + 1);
        start += 1;
    }
    let mut kept = lines[start..].join("\n");
    if kept.len() > OUTPUT_KEEP_BYTES {
        // One line alone is over budget: keep its tail, cut forward to a char boundary.
        let mut cut = kept.len() - OUTPUT_KEEP_BYTES;
        while !kept.is_char_boundary(cut) {
            cut += 1;
        }
        kept.drain(..cut);
    }
    (kept, start)
}

#[cfg(test)]
#[path = "agent_conversation_tests.rs"]
mod tests;
