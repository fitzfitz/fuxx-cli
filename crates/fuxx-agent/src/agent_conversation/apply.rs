//! A provider's event applied to the conversation (`Conversation::apply`): one short arm per event,
//! the work in a method named for what it does (words, tools, questions, shells, lanes, the turn).
//! The widest events go to their method whole (`e @ Event::X { .. }`), which takes them apart.

use std::path::PathBuf;

use super::*;
use crate::agent_shells::Shell;
use crate::providers::{ChangeKind, ShellEnd};

impl Conversation {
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
            Event::Cleared => self.clear(),
            e @ Event::Started { .. } => self.started(e),
            Event::TextDelta {
                message,
                text,
                parent,
            } => self.text_delta(message, text, parent),
            Event::MessageDone {
                message,
                text,
                parent,
            } => self.message_done(message, text, parent),
            Event::ToolStarted {
                id,
                name,
                summary,
                parent,
                detail,
                ..
            } => self.tool_started(id, name, summary, parent, detail),
            Event::Activity { id, activity } => self.set_activity(&id, activity),
            Event::History(past) => self.history(past),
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
            } => self.tool_finished(&id, ok, summary, output),
            Event::QuestionReplied { id, answers } => self.question_replied(&id, answers),
            Event::ShellStarted {
                id,
                call,
                description,
                command,
                output,
            } => self.shell_started(id, call, description, command, output),
            Event::ShellEnded { id, end, output } => self.shell_ended(&id, end, output),
            Event::Todo(list) => self.todo(list),
            e @ Event::Permission { .. } => self.permission(e),
            e @ Event::SubagentStarted { .. } => self.subagent_started(e),
            Event::SubagentProgress {
                id,
                tokens,
                tools,
                last_tool,
            } => self.subagent_progress(&id, tokens, tools, last_tool),
            Event::SubagentEnded { id, end } => self.subagent_ended(&id, end),
            Event::SubagentResumed { id, controls, said } => {
                self.subagent_resumed(id, controls, said)
            }
            Event::PassedOn { call, lane } => self.deliver_relay(call, lane),
            Event::Question { id, questions, by } => self.question(id, questions, by),
            // The tab acts on these (it follows the file, a rewind's answer, `cancel_unread`).
            Event::Follow { .. } | Event::FilesRewound { .. } | Event::QueuedCancelled { .. } => {}
            Event::Taken { id } => self.taken(id.as_deref()),
            Event::AskWithdrawn { id } => self.ask_withdrawn(&id),
            e @ Event::Usage { .. } => self.usage(e),
            Event::TurnDone { ok, message } => self.turn_done(ok, message),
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
                kind: ChangeKind::Model,
                value,
                ok: true,
            } => self.model = Some(value),
            Event::Applied { .. } => {}
            Event::Error(text) => self.items.push(Item::Error(text)),
        }
    }

    /// `Event::Started`: the conversation's id, and its model when said.
    fn started(&mut self, event: Event) {
        let Event::Started {
            conversation,
            model,
        } = event
        else {
            return;
        };
        self.conversation = Some(conversation);
        if model.is_some() {
            self.model = model;
        }
    }

    /// `Event::Permission`: the agent waits for your yes or no on a tool call.
    fn permission(&mut self, event: Event) {
        let Event::Permission {
            id,
            tool,
            what,
            detail,
            always,
            about,
            by,
            plan,
        } = event
        else {
            return;
        };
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

    /// `Event::Usage`: what the agent says of its context and cost (an unsaid one is kept).
    fn usage(&mut self, event: Event) {
        let Event::Usage {
            context_pct,
            cost_usd,
        } = event
        else {
            return;
        };
        if context_pct.is_some() {
            self.context_pct = context_pct;
        }
        if cost_usd.is_some() {
            self.cost_usd = cost_usd;
        }
    }

    /// `/clear`: the conversation starts over, its id and model kept.
    fn clear(&mut self) {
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

    /// More of a message's words. A finished block is closed: a later block of the same message
    /// starts anew.
    fn text_delta(&mut self, message: String, text: String, parent: Option<String>) {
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

    /// A message's whole words: its open block finished with them, else a finished block.
    fn message_done(&mut self, message: String, text: String, parent: Option<String>) {
        match self.open_text(&message) {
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
        }
    }

    /// A tool call starts: a running row (its lane reopened if it was done).
    fn tool_started(
        &mut self,
        id: String,
        name: String,
        summary: String,
        parent: Option<String>,
        detail: Option<ToolDetail>,
    ) {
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

    /// The conversation so far, read on resuming: only into a chat that shows nothing of it yet
    /// (a respawn's replay is already on screen, I1).
    fn history(&mut self, past: Vec<Past>) {
        let shown = self
            .items
            .iter()
            .any(|i| matches!(i, Item::You { .. } | Item::Agent { .. } | Item::Tool { .. }));
        if !shown {
            self.past(past);
        }
    }

    /// A tool call ends: its row settles with its result and output (capped). A question's own
    /// tool (batch 3, chore 8) has no row: its result closes the question.
    fn tool_finished(&mut self, id: &str, ok: bool, summary: String, output: Option<String>) {
        let call = self
            .items
            .iter()
            .position(|i| matches!(i, Item::Tool { id: t, .. } if t == id));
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
        let asked = self
            .open_asks
            .iter()
            .copied()
            .find(|&ix| matches!(&self.items[ix], Item::Question { id: q, .. } if q == id));
        if asked.is_some() {
            let reply = if ok {
                Reply::Answered(Vec::new())
            } else {
                Reply::Expired
            };
            self.reply(id, reply);
        }
    }

    /// A restored question's reply (the design review): what you chose, or skipped.
    fn question_replied(&mut self, id: &str, answers: Option<Vec<QAnswer>>) {
        let open = self
            .open_asks
            .iter()
            .any(|&ix| matches!(&self.items[ix], Item::Question { id: q, .. } if q == id));
        if open {
            let reply = match answers {
                Some(a) => Reply::Answered(a),
                None => Reply::Skipped,
            };
            self.reply(id, reply);
        }
    }

    /// A background shell starts, under the call that started it.
    fn shell_started(
        &mut self,
        id: String,
        call: String,
        description: String,
        command: String,
        output: Option<PathBuf>,
    ) {
        self.touch_call(&call);
        self.shells.start(Shell {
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

    /// A background shell ends; its call's row is redrawn.
    fn shell_ended(&mut self, id: &str, end: ShellEnd, output: Option<PathBuf>) {
        let now = std::time::Instant::now();
        if let Some(call) = self
            .shells
            .end(id, end, output, now)
            .map(|s| s.call.clone())
        {
            self.touch_call(&call);
        }
    }

    /// The todo list: the one item, replaced in place.
    fn todo(&mut self, list: Vec<TodoItem>) {
        match self.items.iter().position(|i| matches!(i, Item::Todo(_))) {
            Some(ix) => {
                *self.items.get_mut(ix) = Item::Todo(list);
                self.todo_at = Some(ix);
            }
            None => {
                self.todo_at = Some(self.items.len());
                self.items.push(Item::Todo(list));
            }
        }
    }

    /// `Event::SubagentStarted`: its lane (a restart of one keeps its place).
    fn subagent_started(&mut self, event: Event) {
        let Event::SubagentStarted {
            id,
            parent,
            label,
            kind,
            task,
            model,
            controls,
        } = event
        else {
            return;
        };
        let lane = Lane::started(id, parent, label, kind, task, model, controls);
        self.shape += 1;
        let id = lane.id.clone();
        match self.lane_mut(&id) {
            Some(old) => *old = lane,
            None => {
                self.lanes.push(lane);
                self.lane_starts.push(self.items.len());
            }
        }
    }

    /// A subagent's progress: what it says of its tokens, tools and last tool.
    fn subagent_progress(
        &mut self,
        id: &str,
        tokens: Option<u64>,
        tools: Option<u32>,
        last_tool: Option<String>,
    ) {
        if let Some(lane) = self.lane_mut(id) {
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

    /// A subagent ends. A late report wins over a stop (agy's transcript can lag a poll); a relay
    /// Main hadn't passed on yet came too late.
    fn subagent_ended(&mut self, id: &str, end: LaneEnd) {
        if let Some(lane) = self.lane_mut(id) {
            let keep = matches!(lane.status, LaneStatus::Done | LaneStatus::Failed(_))
                && end == LaneEnd::Stopped;
            if !keep {
                lane.status = match end {
                    LaneEnd::Done => LaneStatus::Done,
                    LaneEnd::Failed(why) => LaneStatus::Failed(why),
                    LaneEnd::Stopped => LaneStatus::Stopped,
                };
            }
            self.settle_lane(id);
            self.settle_relays(|r, _| r.lane == id, RelayState::LaneEnded);
        }
    }

    /// It runs again (the lanes chore): in its own lane, its place and label kept, its old end a
    /// divider there.
    fn subagent_resumed(&mut self, id: String, controls: LaneControls, said: Option<String>) {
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

    /// Main's call `call` messaged subagent `lane`: the oldest relay to it waiting is delivered.
    fn deliver_relay(&mut self, call: String, lane: String) {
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

    /// The agent asks you something: an open question card.
    fn question(&mut self, id: String, questions: Vec<Question>, by: Option<String>) {
        self.mark_waiting(by.as_deref());
        self.open_asks.push(self.items.len());
        self.items.push(Item::Question {
            id,
            questions,
            reply: None,
            by,
        })
    }

    /// The agent read one of your messages (in this turn, or starting its own): the one of that
    /// id, or (none said) the oldest not read yet.
    fn taken(&mut self, id: Option<&str>) {
        self.echoes = true;
        self.outstanding = self.outstanding.saturating_sub(1);
        self.busy = true;
        self.mark_taken(id);
    }

    /// The agent stopped waiting (Claude's `control_cancel_request`): the card settles now, not
    /// at the turn's end. One answered already keeps its answer.
    fn ask_withdrawn(&mut self, id: &str) {
        let open_permission = self
            .items
            .iter()
            .any(|i| matches!(i, Item::Permission { id: p, answer: None, .. } if p == id));
        if open_permission {
            self.answered(id, Answer::Withdrawn);
        } else {
            self.reply(id, Reply::Expired);
        }
    }

    /// The turn ends. An agent that says when it reads each message (`Taken`: Claude's echo) has
    /// counted already; one that doesn't answers each with its own turn (agy). A failed or
    /// stopped turn drops what was queued behind it, and a relay Main read in this turn (or any,
    /// when it failed) and didn't pass on is settled.
    fn turn_done(&mut self, ok: bool, message: Option<String>) {
        self.outstanding = if !ok {
            0
        } else if self.echoes {
            self.outstanding
        } else {
            self.outstanding.saturating_sub(1)
        };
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

    /// Main's last words since your latest message marked as ending the turn the agent just
    /// ended (`Item::Agent::ends_turn`), unless they are already: a turn with no words of its
    /// own marks nothing new.
    pub(super) fn mark_turn_end(&mut self) {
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
}
