//! The conversation model (M11aa): folds a provider's `Event`s into chat items and a status.
//! Pure and GPUI-free.

use crate::agent_activity::{Activity, announces_failure};
use crate::providers::{
    Event, LaneControls, LaneEnd, Past, QAnswer, Question, TodoItem, ToolDetail,
};
use fuxx_term::status::Status;

mod apply;
mod background;
mod item;
mod lanes;

pub use item::*;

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
    /// You pressed Stop in the running turn (M11bj: its running calls end with it, no shell kept).
    stopping: bool,
    /// History is being replayed (M11bj: no turn-end rule; what never ended reads stopped).
    replaying: bool,
    /// The agent's compactions (the compaction chore): the one running, those that ended.
    compactions: crate::agent_compaction::Compactions,
}

/// What `Conversation::cut_before` cut (batch 3, chore 2): kept for Undo Rewind until the next
/// send.
#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    /// Where it was cut (`restore` drops what came after it first).
    at: usize,
    items: Vec<Item>,
    lanes: Vec<Lane>,
    lane_starts: Vec<usize>,
}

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

    /// Your message sent as `message` is `id` in the agent's record, so it was read.
    fn message_named(&mut self, message: &str, id: String) {
        let found = self
            .items
            .iter()
            .rposition(|i| matches!(i, Item::You { id: Some(x), .. } if x == message));
        if let Some(ix) = found
            && let Item::You { id: now, taken, .. } = &mut *self.items.get_mut(ix)
        {
            *now = Some(id);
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
        self.replaying = true;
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
        self.replaying = false;
        // A subagent with no end in the history was cut off (the app quit mid-run), and so was a call.
        self.stop_lanes(LaneStatus::Ended);
        self.stop_replayed_calls();
        // And so was a shell it started (M11bj): not this session's to watch.
        self.shells_gone();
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
        title_line(self.first_said()?)
    }

    /// The first thing you said.
    pub fn first_said(&self) -> Option<&str> {
        self.items.iter().find_map(|i| match i {
            Item::You { text, .. } => Some(text.as_str()),
            _ => None,
        })
    }
}

/// `said`'s first line as a title: at most 40 characters, then "…"; none when it is empty.
pub fn title_line(said: &str) -> Option<String> {
    let line = said.lines().next()?.trim();
    if line.is_empty() {
        return None;
    }
    if line.chars().count() > 40 {
        Some(line.chars().take(40).collect::<String>() + "…")
    } else {
        Some(line.to_string())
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
mod tests;
