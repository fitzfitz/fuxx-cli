//! A provider's event applied to the conversation (`Conversation::apply`), and a turn's end.

use super::*;

impl Conversation {
    #[allow(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "moved as is in Arch 2c; splitting it is a logic change, not part of the move"
    )]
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
