//! Claude's stream as fuxx events: the translator's state and how it reads each record (assistant and
//! user messages, tool calls and results, control requests, subagents).

use super::*;

#[derive(Default)]
pub(super) struct ClaudeTranslator {
    /// Open permission requests by request id: the tool input, the suggestions to send back,
    /// and the tool call's id (a denied call is "not run": the agent activity chore).
    pub(super) pending: HashMap<String, (Value, Value, Option<String>)>,
    /// The agent activity chore: each tool call between its start and its result.
    pub(super) calls: HashMap<String, activity::Call>,
    /// The tool calls whose permission was denied.
    pub(super) denied: HashSet<String>,
    /// The model named by `system/init`, whose `modelUsage` entry sizes the context.
    pub(super) model: Option<String>,
    /// The context window the last finished turn reported (for when no model is named).
    pub(super) window: Option<u64>,
    /// The live changes asked and not answered yet, by request id (`fuxx-set-<n>`).
    pub(super) asked: HashMap<String, Asked>,
    /// The last `fuxx-set-<n>` written.
    pub(super) sets: u32,
    /// File rewinds asked and not answered yet (batch 3, chore 2), by request id
    /// (`fuxx-rewind-<n>`): the message and whether it was a dry run.
    pub(super) rewinds: HashMap<String, (String, bool)>,
    /// Open questions (batch 3, chore 8: AskUserQuestion), by their tool call's id (the
    /// `Event::Question`'s): the request to answer and the tool's input, sent back with the
    /// answers.
    pub(super) asks: HashMap<String, (String, Value)>,
    /// `cancel_async_message` requests asked and not yet answered: request id → message id.
    pub(super) cancels: HashMap<String, String>,
    /// Subagents (M11ar): Claude's task id → the lane (its Agent call's id), and back.
    pub(super) lanes: HashMap<String, String>,
    pub(super) tasks: HashMap<String, String>,
    /// The foreground subagents still going (a background one may outlive the turn).
    pub(super) foreground: HashSet<String>,
    /// The lanes chore: a resuming call's id (Main's SendMessage, or a wake's) → the lane it
    /// resumed, for steps that name it as their parent.
    pub(super) aliases: HashMap<String, String>,
    /// Main's SendMessage calls by id: what each said (a resume's `said`).
    pub(super) sends: HashMap<String, String>,
    /// Each lane by the names SendMessage may give it (`to`: its agent id is its task id, in
    /// `lanes`; else its name).
    pub(super) names: HashMap<String, String>,
    /// Background shells (chore 16).
    pub(super) shells: shells::Shells,
    /// The session's task list from the Task tools (M11bj).
    pub(super) task_list: tasks::Tasks,
    /// The last compaction line's number (`compact-<n>`; M11ay), and the one running now.
    pub(super) compactions: u32,
    pub(super) compacting: Option<String>,
    /// `/clear` and `/compact` fuxx wrote itself (their id, their words): their echo is no message of yours.
    pub(super) own: Vec<(Option<String>, &'static str)>,
}

impl ClaudeTranslator {
    /// `/clear` or `/compact` written by fuxx, under an id of its own (kept to know its echo).
    pub(super) fn own_line(&mut self, text: &'static str) -> String {
        let id = new_uuid();
        self.own.push((id.clone(), text));
        user_line(text, &[], id.as_deref())
    }

    /// Whether replayed line `v` echoes one of fuxx's own (by its id or its words): then it is forgotten.
    pub(super) fn own_echo(&mut self, v: &Value) -> bool {
        let id = s(&v["uuid"]);
        let words = said_text(&v["message"]["content"]);
        let at = self.own.iter().position(|(own, text)| {
            (id.is_some() && *own == id) || words.as_deref() == Some(*text)
        });
        at.map(|i| self.own.remove(i)).is_some()
    }

    /// The next request id for a live change.
    pub(super) fn set_id(&mut self) -> String {
        self.sets += 1;
        format!("fuxx-set-{}", self.sets)
    }

    /// A live change's request under `id`, kept as `asked` until its answer.
    pub(super) fn ask(&mut self, id: String, request: Value, asked: Asked) -> String {
        let line = control_request(&id, request);
        self.asked.insert(id, asked);
        line
    }

    /// The answer to a live change fuxx asked (any other control response is not one).
    pub(super) fn answered(&mut self, v: &Value) -> Vec<Event> {
        let response = &v["response"];
        let Some(asked) = response["request_id"]
            .as_str()
            .and_then(|id| self.asked.remove(id))
        else {
            return Vec::new();
        };
        let kind = match &asked {
            Asked::Model(_) => ChangeKind::Model,
            Asked::Mode(_) => ChangeKind::Mode,
            Asked::Effort { .. } | Asked::ReadEffort(_) => ChangeKind::Effort,
        };
        if response["subtype"] != "success" {
            if let Asked::Effort { read_back } = &asked {
                // Its read-back would only say the effort that stayed.
                self.asked.remove(read_back);
            }
            let why = s(&response["error"]).unwrap_or_else(|| "Claude refused it".into());
            return vec![Event::Applied {
                kind,
                value: why,
                ok: false,
            }];
        }
        let body = &response["response"];
        let value = match asked {
            Asked::Model(asked) => {
                let model = s(&body["model"]).unwrap_or(asked);
                // The context is measured against the model it now runs.
                self.model = Some(model.clone());
                model
            }
            Asked::Mode(asked) => s(&body["mode"]).unwrap_or(asked),
            Asked::Effort { .. } => return Vec::new(),
            Asked::ReadEffort(asked) => s(&body["applied"]["effort"]).unwrap_or(asked),
        };
        vec![Event::Applied {
            kind,
            value,
            ok: true,
        }]
    }

    /// The answer to a file rewind fuxx asked (`rewind_files`): `{canRewind, error?,
    /// filesChanged?, insertions?, deletions?}` (Claude Code 2.1.330's schema), or an error.
    pub(super) fn rewound(&mut self, v: &Value) -> Vec<Event> {
        let response = &v["response"];
        let Some((message, dry_run)) = response["request_id"]
            .as_str()
            .and_then(|id| self.rewinds.remove(id))
        else {
            return Vec::new();
        };
        let outcome = if response["subtype"] == "success" {
            let body = &response["response"];
            FileRewind {
                can_rewind: body["canRewind"] == true,
                error: s(&body["error"]),
                files: body["filesChanged"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(s)
                    .collect(),
                insertions: body["insertions"].as_u64(),
                deletions: body["deletions"].as_u64(),
            }
        } else {
            FileRewind {
                error: Some(s(&response["error"]).unwrap_or_else(|| "Claude refused it".into())),
                ..FileRewind::default()
            }
        };
        vec![Event::FilesRewound {
            message,
            dry_run,
            outcome,
        }]
    }

    /// The session model's context window, as a finished turn (in any tab) reported it; with no
    /// model named, the last turn's.
    pub(super) fn known_window(&self) -> Option<u64> {
        match &self.model {
            Some(m) => learned_window(m),
            None => self.window,
        }
    }

    /// A step's parent: the tool call it names, or the lane that call resumed (the lanes chore).
    pub(super) fn parent_of(&self, v: &Value) -> Option<String> {
        s(&v["parent_tool_use_id"]).map(|p| self.aliases.get(&p).cloned().unwrap_or(p))
    }

    /// The lane SendMessage's `to` names: its agent id (the task's), else its name.
    pub(super) fn lane_named(&self, to: &str) -> Option<String> {
        self.lanes.get(to).or_else(|| self.names.get(to)).cloned()
    }

    pub(super) fn assistant(&mut self, v: &Value) -> Vec<Event> {
        let message = s(&v["message"]["id"]).unwrap_or_default();
        let parent = self.parent_of(v);
        let mut out = Vec::new();
        // Each main-thread call says how much context it read: the meter moves during the turn.
        // (A sub-agent's calls run in their own context.)
        if parent.is_none()
            && let Some(window) = self.known_window()
            && v["message"]["usage"].is_object()
        {
            out.push(Event::Usage {
                context_pct: Some(share(tokens_in(&v["message"]["usage"]), window)),
                cost_usd: None,
            });
        }
        for item in v["message"]["content"].as_array().into_iter().flatten() {
            match item["type"].as_str() {
                Some("text") => {
                    let text = item["text"].as_str().unwrap_or("");
                    if !text.is_empty() {
                        out.push(Event::MessageDone {
                            message: message.clone(),
                            text: text.into(),
                            parent: parent.clone(),
                        });
                    }
                }
                Some("tool_use") => {
                    let name = s(&item["name"]).unwrap_or_default();
                    let input = &item["input"];
                    if name == "TodoWrite" {
                        // A subagent's own TodoWrite is its scratch list, not the tab's (M11bj).
                        if parent.is_none() {
                            out.push(Event::Todo(todos(input)));
                        }
                    } else if name == ASK_TOOL {
                        // Its card is the question (`can_use_tool`), never a tool row.
                    } else {
                        let id = s(&item["id"]).unwrap_or_default();
                        // Main messaging a subagent (the lanes chore): what it said is a
                        // resume's `said`, and a relay to that lane is delivered.
                        let passed = (name == SEND_TOOL && parent.is_none())
                            .then(|| {
                                if let Some(said) = s(&input["message"]) {
                                    self.sends.insert(id.clone(), said);
                                }
                                input["to"].as_str().and_then(|to| self.lane_named(to))
                            })
                            .flatten();
                        self.shells.call(&id, &name, input);
                        self.task_list.call(&id, &name, input);
                        let (planned, call) = activity::call_started(&name, input);
                        self.calls.insert(id.clone(), call);
                        out.push(Event::ToolStarted {
                            id: id.clone(),
                            summary: tool_summary(&name, input),
                            detail: tool_detail(&name, input),
                            writes: tool_writes(&name, input),
                            texts: tool_texts(&name, input),
                            parent: parent.clone(),
                            name: tool_name(&name, input),
                        });
                        out.push(Event::Activity {
                            id: id.clone(),
                            activity: planned,
                        });
                        if let Some(lane) = passed {
                            out.push(Event::PassedOn { call: id, lane });
                        }
                    }
                }
                _ => {}
            }
        }
        out
    }

    pub(super) fn user(&mut self, v: &Value) -> Vec<Event> {
        let Some(items) = v["message"]["content"].as_array() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let results = items.iter().filter(|i| i["type"] == "tool_result");
        // The structured result belongs to the message's one tool_result (a message carries one).
        // `tool_use_result` on the stream, `toolUseResult` in Claude's own record (a resume's history).
        let structured = (results.clone().count() == 1)
            .then(|| [&v["tool_use_result"], &v["toolUseResult"]])
            .and_then(|r| r.into_iter().find(|r| r.is_object()));
        for i in results {
            let text = result_text(&i["content"]);
            let id = s(&i["tool_use_id"]).unwrap_or_default();
            let ok = !i["is_error"].as_bool().unwrap_or(false);
            // The call's final activity, read from the result (the agent activity chore).
            let shell = self.shells.result(&id, &text);
            let done = self.calls.remove(&id).map(|call| {
                let not_run = self.denied.remove(&id);
                let mut done = activity::call_finished(call, ok, &text, not_run);
                // Chore 16: a background shell's result only says it started; a check it runs
                // has no outcome yet.
                if let (Some(_), Some(check)) = (&shell, done.check.as_mut()) {
                    check.outcome = crate::agent_activity::Outcome::Unknown;
                }
                done
            });
            let list = self.task_list.result(&id, structured, &text, ok);
            out.push(Event::ToolFinished {
                id: id.clone(),
                ok,
                summary: short(&text, 60),
                output: (!text.is_empty()).then_some(text),
            });
            out.extend(shell);
            out.extend(list.map(Event::Todo));
            if let Some(activity) = done {
                out.push(Event::Activity { id, activity });
            }
        }
        out
    }

    /// The compaction line from a status (M11ay Task 0, Claude Code 2.1.337): `compacting` starts it, a
    /// `compact_result` ends it (`success`: done; else failed with the result).
    pub(super) fn compaction(&mut self, v: &Value) -> Option<Event> {
        if v["status"] == "compacting" {
            if self.compacting.is_some() {
                return None;
            }
            self.compactions += 1;
            let id = format!("compact-{}", self.compactions);
            self.compacting = Some(id.clone());
            return Some(Event::Compaction {
                id,
                state: Compaction::Running,
            });
        }
        let result = s(&v["compact_result"])?;
        let id = self.compacting.take().unwrap_or_else(|| {
            self.compactions += 1;
            format!("compact-{}", self.compactions)
        });
        let state = if result == "success" {
            Compaction::Done
        } else {
            Compaction::Failed(result)
        };
        Some(Event::Compaction { id, state })
    }

    /// A `system` record: the session's start, its mode and compactions, subagents' starts,
    /// progress and ends, background shells, denials and failed hooks.
    pub(super) fn system(&mut self, v: &Value) -> Vec<Event> {
        match v["subtype"].as_str() {
            Some("init") => self.init(v),
            // The mode it runs in, also one it changed to itself (R9); a status without one
            // (`requesting`, …) says nothing.
            Some("status") => {
                let mut out: Vec<Event> = s(&v["permissionMode"])
                    .map(Event::Mode)
                    .into_iter()
                    .collect();
                out.extend(self.compaction(v));
                out
            }
            // Subagents (M11ar): a `local_agent` task is one (a subagent's own Bash is a
            // `local_bash` task: not a lane).
            Some("task_started") if v["task_type"] == "local_agent" => self.task_started(v),
            Some("task_progress") => self.task_progress(v).into_iter().collect(),
            // Chore 16: a background shell, held until its call's result names its file.
            Some("task_started") if self.shells.started(v) => Vec::new(),
            // M11bl: a command moved to the background, and Claude's own list of what runs.
            Some("task_updated") => self.shells.updated(v).into_iter().collect(),
            Some("background_tasks_changed") => vec![self.shells.list(v)],
            Some("task_notification") => self.task_notification(v),
            Some("permission_denied") => s(&v["message"])
                .or_else(|| s(&v["tool_name"]).map(|t| format!("{t} was denied")))
                .map(Event::Notice)
                .into_iter()
                .collect(),
            Some("hook_response") => hook_failure(v).into_iter().collect(),
            _ => Vec::new(),
        }
    }

    /// `init`: the session's id and model, its skills and the mode it starts in.
    fn init(&mut self, v: &Value) -> Vec<Event> {
        self.model = s(&v["model"]);
        let mut out = vec![Event::Started {
            conversation: s(&v["session_id"]).unwrap_or_default(),
            model: s(&v["model"]),
        }];
        if let Some(skills) = v["skills"].as_array() {
            out.push(Event::Skills(skills.iter().filter_map(s).collect()));
        }
        out.extend(s(&v["permissionMode"]).map(Event::Mode));
        out
    }

    /// A subagent's task starts: a new lane, or (the same task again) its lane resumed.
    fn task_started(&mut self, v: &Value) -> Vec<Event> {
        let (Some(task), Some(call)) = (s(&v["task_id"]), s(&v["tool_use_id"])) else {
            return Vec::new();
        };
        let background = v["is_backgrounded"] == true;
        let controls = LaneControls {
            stop: true,
            message: background,
            woken_by_steps: false,
            without_call: false,
        };
        // The same task again (the lanes chore): Main's SendMessage resumed it (or it
        // woke). Its lane goes on; the resuming call's steps are its steps.
        if let Some(lane) = self.lanes.get(&task).cloned() {
            if call != lane {
                self.aliases.insert(call.clone(), lane.clone());
            }
            if background {
                self.foreground.remove(&lane);
            } else {
                self.foreground.insert(lane.clone());
            }
            // What Main's SendMessage said (else the run's prompt); a wake, under the
            // first call's id, says nothing new.
            let said = self
                .sends
                .remove(&call)
                .or_else(|| s(&v["prompt"]).filter(|_| call != lane));
            return vec![Event::SubagentResumed {
                id: lane,
                controls,
                said,
            }];
        }
        let lane = call;
        self.lanes.insert(task.clone(), lane.clone());
        self.tasks.insert(lane.clone(), task);
        if !background {
            self.foreground.insert(lane.clone());
        }
        let kind = s(&v["subagent_type"]).unwrap_or_default();
        let description = s(&v["description"]).unwrap_or_default();
        let label = lane_label(&kind, &description);
        self.names.insert(label.clone(), lane.clone());
        vec![Event::SubagentStarted {
            id: lane,
            parent: s(&v["parent_task_id"]).and_then(|p| self.lanes.get(&p).cloned()),
            label,
            kind,
            task: s(&v["prompt"]).unwrap_or(description),
            model: None,
            controls,
        }]
    }

    /// A subagent's progress: its tokens, tool uses and last tool, when its task is a lane.
    fn task_progress(&self, v: &Value) -> Option<Event> {
        let lane = s(&v["task_id"]).and_then(|t| self.lanes.get(&t))?;
        Some(Event::SubagentProgress {
            id: lane.clone(),
            tokens: v["usage"]["total_tokens"].as_u64(),
            tools: v["usage"]["tool_uses"].as_u64().map(|n| n as u32),
            last_tool: s(&v["last_tool_name"]),
        })
    }

    /// A task ends: a subagent's lane (done, failed or stopped), else a background shell's.
    fn task_notification(&mut self, v: &Value) -> Vec<Event> {
        let Some(lane) = s(&v["task_id"]).and_then(|t| self.lanes.get(&t)).cloned() else {
            return self.shells.ended(v);
        };
        self.foreground.remove(&lane);
        let end = match v["status"].as_str() {
            Some("failed") => {
                LaneEnd::Failed(s(&v["summary"]).unwrap_or_else(|| "It failed".into()))
            }
            Some("killed") | Some("stopped") => LaneEnd::Stopped,
            _ => LaneEnd::Done,
        };
        vec![Event::SubagentEnded { id: lane, end }]
    }

    pub(super) fn stream_event(&self, v: &Value) -> Vec<Event> {
        let delta = &v["event"]["delta"];
        if v["event"]["type"] != "content_block_delta" || delta["type"] != "text_delta" {
            return Vec::new();
        }
        vec![Event::TextDelta {
            message: s(&v["api_message_id"]).unwrap_or_default(),
            text: s(&delta["text"]).unwrap_or_default(),
            parent: self.parent_of(v),
        }]
    }

    pub(super) fn result(&mut self, v: &Value) -> Vec<Event> {
        let is_error = v["is_error"].as_bool().unwrap_or(false);
        let errors: Vec<&str> = v["errors"]
            .as_array()
            .map(|e| e.iter().filter_map(|m| m.as_str()).collect())
            .unwrap_or_default();
        let aborted = v["terminal_reason"]
            .as_str()
            .is_some_and(|r| r.starts_with("aborted"));
        let mut out = Vec::new();
        let mut message = s(&v["result"]).filter(|m| !m.is_empty());
        if aborted {
            // Stop: the `errors` are an internal diagnostic, not for the user.
            out.push(Event::Notice("Stopped".into()));
            message = None;
        } else if is_error && !errors.is_empty() {
            let joined = errors.join("; ");
            out.push(Event::Error(joined.clone()));
            message = Some(joined);
        } else if is_error && message.is_none() {
            // A failure with no text (e.g. `error_max_turns`): say which kind it was.
            message = Some(s(&v["subtype"]).unwrap_or_else(|| "The turn failed".into()));
        }
        if let Some(window) = result_window(v, self.model.as_deref()) {
            self.window = Some(window);
            if let Some(model) = &self.model {
                learn_window(model, window);
            }
        }
        out.push(Event::Usage {
            context_pct: context_pct(v, self.model.as_deref()),
            cost_usd: v["total_cost_usd"].as_f64(),
        });
        // A foreground subagent can't outlive the turn: one still open was cut off (an
        // interrupt). A background one goes on to its own `task_notification`.
        let mut cut: Vec<String> = self.foreground.drain().collect();
        cut.sort();
        out.extend(cut.into_iter().map(|id| Event::SubagentEnded {
            id,
            end: LaneEnd::Stopped,
        }));
        out.push(Event::TurnDone {
            ok: !is_error,
            message,
        });
        out
    }

    /// Claude withdrew a pending ask (`control_cancel_request`, Claude Code 2.1.330: "Permission
    /// request withdrawn unanswered", a Stop or the session ending; `{type, request_id}`, with
    /// `takes_late_allow`/`tool_use_id`/`session_id` at times, unread). The card goes by its own
    /// id: a permission's is the request's, a question's its tool call's. An id not asked says
    /// nothing; an answer to it after writes nothing.
    pub(super) fn withdrawn(&mut self, v: &Value) -> Vec<Event> {
        let Some(rid) = v["request_id"].as_str() else {
            return Vec::new();
        };
        if self.pending.remove(rid).is_some() {
            return vec![Event::AskWithdrawn {
                id: rid.to_string(),
            }];
        }
        let ask = self
            .asks
            .iter()
            .find(|(_, (r, _))| r == rid)
            .map(|(ask, _)| ask.clone());
        match ask {
            Some(ask) => {
                self.asks.remove(&ask);
                vec![Event::AskWithdrawn { id: ask }]
            }
            None => Vec::new(),
        }
    }

    pub(super) fn permission(&mut self, v: &Value) -> Vec<Event> {
        let req = &v["request"];
        let Some(id) = s(&v["request_id"]) else {
            return Vec::new();
        };
        let name = req["tool_name"].as_str().unwrap_or("");
        let input = req["input"].clone();
        let by = s(&req["agent_id"]).and_then(|a| self.lanes.get(&a).cloned());
        // A question it can read is a question card; one it can't stays the generic card.
        if name == ASK_TOOL
            && let Some(questions) = questions_of(&input)
        {
            let ask = s(&req["tool_use_id"]).unwrap_or_else(|| id.clone());
            self.asks.insert(ask.clone(), (id, input));
            return vec![Event::Question {
                id: ask,
                questions,
                by,
            }];
        }
        // Its plan, when it asks to leave plan mode (the 2026-11-25 chores): the card shows it,
        // and "Approve · auto-accept edits" (`AlwaysAllow`) sends the switch Claude Code itself
        // offers there (it sends no suggestion for it).
        let plan = (name == PLAN_TOOL)
            .then(|| s(&input["plan"]))
            .flatten()
            .map(|markdown| crate::providers::PlanDraft {
                title: crate::providers::plan_title(&markdown),
                markdown,
                file: s(&input["planFilePath"]).map(|f| expand_home(&f)),
            });
        let suggestions = if plan.is_some() {
            json!([{"type": "setMode", "mode": "acceptEdits", "destination": "session"}])
        } else {
            req["permission_suggestions"].clone()
        };
        // Chore 25: a Bash call reads as its command, titled by its own description; nothing
        // else of its input (timeout, background) is worth a raw block. Any other tool keeps its
        // input for "Show input".
        let command = (name == "Bash").then(|| s(&input["command"])).flatten();
        let about = command
            .as_ref()
            .and_then(|_| s(&input["description"]).or_else(|| s(&req["description"])))
            .filter(|d| !d.trim().is_empty());
        let detail = if command.is_some() {
            String::new()
        } else {
            serde_json::to_string_pretty(&input).unwrap_or_default()
        };
        let ours = own_step(name, &|| input.clone());
        let what = command
            .or_else(|| ours.as_ref().map(|step| step.line().to_string()))
            .or_else(|| s(&req["description"]))
            .unwrap_or_else(|| tool_summary(name, &input));
        let event = Event::Permission {
            id: id.clone(),
            tool: ours
                .map(|step| step.name.to_string())
                .or_else(|| s(&req["display_name"]))
                .unwrap_or_else(|| name.to_string()),
            what,
            detail,
            about,
            always: suggestions
                .as_array()
                .and_then(|a| a.first())
                .map(describe_suggestion),
            // A subagent's request names it (`agent_id` is its task id).
            by,
            plan,
        };
        self.pending
            .insert(id, (input, suggestions, s(&req["tool_use_id"])));
        vec![event]
    }
}

/// A hook that failed (a nonzero exit): its name and what it said (or its exit code), short.
fn hook_failure(v: &Value) -> Option<Event> {
    match v["exit_code"].as_i64() {
        Some(code) if code != 0 => {
            let name = v["hook_name"].as_str().unwrap_or("hook");
            let why = [&v["stderr"], &v["output"]]
                .iter()
                .filter_map(|f| f.as_str())
                .find(|t| !t.trim().is_empty())
                .map(|t| short(t, 120))
                .unwrap_or_else(|| format!("exit {code}"));
            Some(Event::Notice(format!("{name}: {why}")))
        }
        _ => None,
    }
}
