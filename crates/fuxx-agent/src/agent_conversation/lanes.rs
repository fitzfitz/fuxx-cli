//! The conversation's lanes (subagents): what they hold and ask, and how they and the turn settle when a
//! lane ends, the process ends or the tab pauses.

use super::*;

impl Conversation {
    /// The subagents, in start order.
    pub fn lanes(&self) -> &[Lane] {
        &self.lanes
    }

    pub fn lane(&self, id: &str) -> Option<&Lane> {
        self.lanes.iter().find(|l| l.id == id)
    }

    pub(super) fn lane_mut(&mut self, id: &str) -> Option<&mut Lane> {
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
    pub(super) fn reopen(&mut self, parent: Option<&str>) {
        if let Some(lane) = parent.and_then(|p| self.lane_mut(p))
            && lane.controls.woken_by_steps
            && lane.status == LaneStatus::Done
        {
            lane.status = LaneStatus::Working;
        }
    }

    /// Subagent `by` asks: it waits on you — only while it runs (an ask after its end changes
    /// nothing: the lanes chore).
    pub(super) fn mark_waiting(&mut self, by: Option<&str>) {
        if let Some(lane) = by.and_then(|b| self.lane_mut(b))
            && lane.status.live()
        {
            lane.status = LaneStatus::Waiting;
        }
    }

    /// Each relay still waiting to be passed on that `which` picks (by it and whether Main has
    /// read it) settles `so`, where it is now.
    pub(super) fn settle_relays(&mut self, which: impl Fn(&Relay, bool) -> bool, so: RelayState) {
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
    pub(super) fn settle_lane(&mut self, id: &str) {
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
        self.forget_stop();
        self.shells_gone();
        self.stop_lanes(LaneStatus::Stopped);
        self.settle();
    }

    /// The process is gone: every lane still going ends `so` (Stopped by fuxx, else Ended:
    /// no report came). A compaction still running stopped with it.
    pub(super) fn stop_lanes(&mut self, so: LaneStatus) {
        for lane in &mut self.lanes {
            if lane.status.live() {
                lane.status = so.clone();
            }
        }
        let stopped = self.compactions.turn_ended();
        self.compaction_line(stopped);
    }

    pub fn process_ended(&mut self, code: Option<i32>, stderr_tail: &str) {
        self.forget_stop();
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
        self.forget_stop();
        self.shells_gone();
        self.stop_lanes(LaneStatus::Stopped);
        self.settle();
        self.items.push(Item::Notice(notice.into()));
    }

    /// A turn is over: nothing is still running and no question is still open — except under
    /// a lane still going (a background subagent outlives Main's turn; its own end settles it).
    pub(super) fn settle(&mut self) {
        let live: Vec<String> = self
            .lanes
            .iter()
            .filter(|l| l.status.live())
            .map(|l| l.id.clone())
            .collect();
        let under_live = |p: &Option<String>| p.as_ref().is_some_and(|p| live.contains(p));
        let by_message = self.by_message;
        let shells = &self.shells;
        // Only what changes is touched (each change lays its row out again). A call that is a running shell (M11bj)
        // runs on.
        let picked = |i: &Item| match i {
            Item::Tool {
                running: true,
                parent,
                id,
                ..
            } => !under_live(parent) && shells.running_for_call(id).is_none(),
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
}
