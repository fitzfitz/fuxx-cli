//! agy's stream as fuxx events and fuxx's actions as agy's lines: the translator, step by step (a reply's
//! text, tools, subagents' followed transcripts, questions asked in the stream).

use super::*;

/// agy's events: `init` (the conversation id), `step_update` (one step of a turn, `ACTIVE`
/// while it runs and `DONE` at its end) and `result` (the turn's end).
#[derive(Default)]
pub(super) struct AgyTranslator {
    /// Each reply's text so far, by its message id (`<conversation>:<step_index>`).
    pub(super) said: HashMap<String, String>,
    /// The tool steps started and not finished.
    pub(super) running: HashSet<String>,
    /// The agent activity chore: each tool call (a step's, or a lane's) between its start and
    /// its result.
    pub(super) activities: HashMap<String, activity::Call>,
    /// The error rows of this turn (a `result` repeating one adds none).
    pub(super) errors: Vec<String>,
    /// This conversation's id (a subagent reports to it).
    pub(super) conversation: Option<String>,
    /// Subagents (M11ar) started and not yet reported, by lane id.
    pub(super) unreported: HashSet<String>,
    /// Each lane's tool calls waiting for their result (a transcript's `GENERIC` line).
    pub(super) calls: HashMap<String, Vec<String>>,
    /// agy's data folder (`gemini_dir`): where the main transcript is; None: not followed.
    pub(super) gemini_dir: Option<PathBuf>,
    /// The conversation whose main transcript is followed (a new one, after `/clear`, gets
    /// its own `Follow`).
    pub(super) followed: Option<String>,
    /// The step index of the first stdout `step_update` this process saw: the transcript's
    /// older steps (a resumed conversation's) never ask again.
    pub(super) first_step: Option<i64>,
    /// The main transcript's `ask_question` calls waiting for their result, oldest first.
    pub(super) asks: VecDeque<Ask>,
    /// Skipped asks read before the first step said where this run starts.
    pub(super) held: Vec<Ask>,
    /// The question cards sent, so none shows twice.
    pub(super) shown: HashSet<String>,
    /// A mode refusal was reported (it is said once).
    pub(super) refused: bool,
    /// Daemons the main transcript tells of (M11bj).
    pub(super) daemons: super::shells::DaemonShells,
}

/// The file a subagent's `log_uri` names, if it is a local `file://` one (percent-decoded).
pub(super) fn followed_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    if rest.is_empty() {
        return None;
    }
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(b) = u8::from_str_radix(&rest[i + 1..i + 3], 16)
        {
            out.push(b);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    Some(PathBuf::from(String::from_utf8_lossy(&out).into_owned()))
}

/// A step's id: `<conversation>:<step_index>` (step indexes go on across a resumed run).
fn step_id(step: &Value) -> String {
    format!(
        "{}:{}",
        step["conversation_id"].as_str().unwrap_or(""),
        step["step_index"]
    )
}

/// A tool step's one-line target: the file name, else the command's first line, else the
/// tool's name.
fn tool_summary(name: &str, params: &Value) -> String {
    if let Some(p) = params["Path"].as_str() {
        return Path::new(p)
            .file_name()
            .map_or_else(|| p.to_string(), |f| f.to_string_lossy().into_owned());
    }
    if let Some(c) = params["CommandLine"].as_str() {
        return first_line(c).to_string();
    }
    name.to_string()
}

/// The file an agy `edit_file` or `write_file` step writes: its `Path` parameter, as agy gave
/// it (it may start with `~`); none for any other tool.
fn tool_writes(name: &str, params: &Value) -> Vec<String> {
    match name {
        "edit_file" | "write_file" => s(&params["Path"]).into_iter().collect(),
        _ => Vec::new(),
    }
}

/// A `run_command` step's output is agy's header (`Created At`, `Completed At`, `Command
/// exited with code N.`), then `Command output:` and what the command printed: what it
/// printed, and its exit code (None: no header).
pub(super) fn command_output(output: &str) -> (String, Option<i32>) {
    let code = output.lines().find_map(|l| {
        l.strip_prefix("Command exited with code ")
            .and_then(|rest| rest.trim_end_matches('.').trim().parse().ok())
    });
    let printed = output
        .split_once("Command output:\n")
        .map_or(output, |(_, rest)| rest)
        .replace("\r\n", "\n");
    (printed, code)
}

impl AgyTranslator {
    /// A message of yours as agy's line: a turn runs from here (M11bj: no daemon's end in it is a wake-up).
    fn user_message(&mut self, content: &str) -> Vec<String> {
        self.daemons.turn(true);
        vec![json!({"event": "user", "message": {"content": content}}).to_string()]
    }

    fn step(&mut self, step: &Value) -> Vec<Event> {
        self.daemons.saw_step(step["step_index"].as_i64());
        let done = step["state"] == "DONE";
        if let Some(c) = s(&step["conversation_id"]) {
            self.conversation = Some(c);
        }
        match step["step_type"].as_str() {
            Some("agent_response") => self.response(step, done),
            Some("subagent") => self.subagent(step, done),
            // A tool step that ends in `ERROR` (a denial) is over too, as failed (M11bj).
            Some("tool") => self.tool(step, done || step["state"] == "ERROR"),
            Some("error_message") => {
                // The recordings' error steps carry no text: the `result` brings it.
                let text = ["error", "message", "text_delta"]
                    .iter()
                    .find_map(|k| s(&step[k]).filter(|t| !t.trim().is_empty()));
                text.map(|t| self.error(t)).unwrap_or_default()
            }
            _ => Vec::new(),
        }
    }

    /// A reply streams as `text_delta`s of one step; its `DONE` ends it. A step that only plans
    /// a tool streams nothing and says nothing.
    fn response(&mut self, step: &Value, done: bool) -> Vec<Event> {
        let message = step_id(step);
        let mut out = Vec::new();
        if let Some(text) = s(&step["text_delta"]).filter(|t| !t.is_empty()) {
            self.said
                .entry(message.clone())
                .or_default()
                .push_str(&text);
            out.push(Event::TextDelta {
                message: message.clone(),
                text,
                parent: None,
            });
        }
        if done {
            let text = self.said.remove(&message).unwrap_or_default();
            let text = text.trim_end();
            if !text.is_empty() {
                out.push(Event::MessageDone {
                    message,
                    text: text.to_string(),
                    parent: None,
                });
            }
        }
        out
    }

    /// A tool is one step: `ACTIVE` starts it, `DONE` finishes it (a `DONE` alone does both).
    fn tool(&mut self, step: &Value, done: bool) -> Vec<Event> {
        let id = step_id(step);
        let info = &step["tool_info"];
        let name = s(&step["tool_name"])
            .or_else(|| s(&info["name"]))
            .unwrap_or_default();
        let params = &info["parameters"];
        let mut out = Vec::new();
        if self.running.insert(id.clone()) {
            // Main's stream has no `toolSummary`: fuxx's own words.
            let (planned, call) = activity::call_started(&name, params, None);
            self.activities.insert(id.clone(), call);
            out.push(Event::ToolStarted {
                id: id.clone(),
                summary: tool_summary(&name, params),
                detail: params["CommandLine"]
                    .as_str()
                    .map(|c| ToolDetail::Command(c.to_string())),
                parent: None,
                writes: tool_writes(&name, params),
                // M11ag Task 0 checked every agy recording: edit_file / write_file carry only
                // `Path`, never the new text, so agy edits hand over none.
                texts: Vec::new(),
                name: name.clone(),
            });
            out.push(Event::Activity {
                id: id.clone(),
                activity: planned,
            });
        }
        if done {
            self.running.remove(&id);
            let raw = s(&info["output"]).unwrap_or_default();
            let (output, exit) = if name == "run_command" {
                command_output(&raw)
            } else {
                (raw, None)
            };
            // agy 1.5.30's tool error is `{type, message}` (M11bj's recordings); an `ERROR` step failed either way.
            let error = s(&info["error"])
                .or_else(|| s(&info["error"]["message"]))
                .or_else(|| s(&step["error"]));
            let ok = error.is_none() && exit.is_none_or(|c| c == 0) && step["state"] != "ERROR";
            let done = self
                .activities
                .remove(&id)
                .map(|call| activity::call_finished(call, ok, exit, &output, error));
            out.push(Event::ToolFinished {
                id: id.clone(),
                ok,
                summary: short(&output, 60),
                output: (!output.trim().is_empty()).then_some(output),
            });
            out.extend(done.map(|activity| Event::Activity { id, activity }));
            if ok && name == "update_steps" {
                out.extend(super::steps::list(params).map(Event::Todo));
            }
        }
        out
    }

    /// A `subagent` step (M11ar): per entry a row and a lane (`<step id>#<n>`); `DONE` means
    /// spawned — the row finishes and its transcript is followed (it runs on, in the
    /// background, and reports to this conversation).
    fn subagent(&mut self, step: &Value, done: bool) -> Vec<Event> {
        let mut out = Vec::new();
        let subs = step["subagent_info"]["subagents"].as_array();
        for (n, sub) in subs.into_iter().flatten().enumerate() {
            let lane = format!("{}#{n}", step_id(step));
            let role = s(&sub["role"]).unwrap_or_else(|| "Subagent".into());
            if self.running.insert(lane.clone()) {
                self.unreported.insert(lane.clone());
                out.push(Event::ToolStarted {
                    id: lane.clone(),
                    name: "Subagent".into(),
                    summary: role.clone(),
                    parent: None,
                    detail: None,
                    writes: Vec::new(),
                    texts: Vec::new(),
                });
                out.push(Event::Activity {
                    id: lane.clone(),
                    activity: activity::activity_at_start("Subagent", &Value::Null, None),
                });
                out.push(Event::SubagentStarted {
                    id: lane.clone(),
                    parent: None,
                    label: role,
                    kind: s(&sub["type_name"]).unwrap_or_default(),
                    task: s(&sub["initial_prompt"]).unwrap_or_default(),
                    model: None,
                    // Its transcript's steps are the only sign it woke (the lanes chore).
                    controls: LaneControls {
                        woken_by_steps: true,
                        ..LaneControls::default()
                    },
                });
            }
            if done {
                self.running.remove(&lane);
                out.push(Event::ToolFinished {
                    id: lane.clone(),
                    ok: true,
                    summary: String::new(),
                    output: None,
                });
                out.push(Event::Activity {
                    id: lane.clone(),
                    activity: activity::activity_at_start("Subagent", &Value::Null, None),
                });
                if let Some(path) = sub["log_uri"].as_str().and_then(followed_path) {
                    out.push(Event::Follow {
                        id: lane,
                        path,
                        main: false,
                    });
                }
            }
        }
        out
    }

    /// `init` (2026-11-24): follow the conversation's main transcript, once per conversation
    /// id; a new id (`/clear`) is a new transcript whose steps count from its own start.
    fn follow_main(&mut self, conversation: &str) -> Vec<Event> {
        if self.followed.as_deref() == Some(conversation) || !uuid_shaped(conversation) {
            return Vec::new();
        }
        let Some(dir) = &self.gemini_dir else {
            return Vec::new();
        };
        let path = transcript_path(dir, conversation);
        self.followed = Some(conversation.to_string());
        self.first_step = None;
        self.asks.clear();
        self.held.clear();
        vec![Event::Follow {
            id: MAIN_FOLLOW.to_string(),
            path,
            main: true,
        }]
    }

    /// A stdout step: the first says where this run starts; the skipped asks held until then
    /// show if they are this run's.
    fn note_step(&mut self, step: &Value) -> Vec<Event> {
        let Some(at) = step["step_index"].as_i64() else {
            return Vec::new();
        };
        if self.first_step.is_some() {
            return Vec::new();
        }
        self.first_step = Some(at);
        std::mem::take(&mut self.held)
            .into_iter()
            .flat_map(|ask| self.show(ask))
            .collect()
    }

    /// A skipped ask's card, if it is this run's and not shown yet; held while the run's
    /// first step isn't known.
    fn show(&mut self, ask: Ask) -> Vec<Event> {
        let Some(first) = self.first_step else {
            self.held.push(ask);
            return Vec::new();
        };
        if ask.step < first || ask.questions.is_empty() || !self.shown.insert(ask.id.clone()) {
            return Vec::new();
        }
        vec![Event::Question {
            id: ask.id,
            questions: ask.questions,
            by: None,
        }]
    }

    /// A line of the main transcript: only question cards (stdout gives the rows). An
    /// `ask_question` call waits for its result; a result with answer lines settles the oldest,
    /// and one you skipped (print mode always does) becomes its card.
    fn main_line(&mut self, line: &str) -> Vec<Event> {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            return Vec::new();
        };
        let Some(step) = v["step_index"].as_i64() else {
            return Vec::new();
        };
        let conversation = self.conversation.clone().unwrap_or_default();
        let daemons = self.daemons.line(&conversation, &v);
        if !daemons.is_empty() {
            return daemons;
        }
        match v["type"].as_str() {
            Some("PLANNER_RESPONSE") => {
                let conversation = self.followed.clone().unwrap_or_default();
                for (n, call) in v["tool_calls"].as_array().into_iter().flatten().enumerate() {
                    if call["name"] == "ask_question" {
                        self.asks.push_back(Ask {
                            step,
                            id: format!("ask:{conversation}:{step}:{n}"),
                            questions: read_questions(&call["args"]),
                        });
                    }
                }
                Vec::new()
            }
            Some("GENERIC") => {
                let (answered, skipped) = answer_lines(v["content"].as_str().unwrap_or(""));
                if !answered {
                    return Vec::new();
                }
                match self.asks.pop_front() {
                    Some(ask) if skipped => self.show(ask),
                    _ => Vec::new(),
                }
            }
            _ => Vec::new(),
        }
    }

    /// agy refused a mode (said once).
    fn refusal(&mut self, line: &str) -> Vec<Event> {
        if self.refused {
            return Vec::new();
        }
        match mode_refusal(line) {
            Some((asked, running)) => {
                self.refused = true;
                vec![Event::ModeRefused { asked, running }]
            }
            None => Vec::new(),
        }
    }

    fn error(&mut self, text: String) -> Vec<Event> {
        if self.errors.contains(&text) {
            return Vec::new();
        }
        self.errors.push(text.clone());
        vec![Event::Error(text)]
    }

    /// The turn's end: an error row (unless one said it already), its usage (agy reports
    /// tokens, no context window or cost), then the turn's outcome.
    fn result(&mut self, result: &Value) -> Vec<Event> {
        self.daemons.turn(false);
        let ok = result["status"] == "SUCCESS";
        let message = s(&result["error"]).filter(|e| !e.trim().is_empty());
        let message = match (ok, message) {
            (false, None) => Some(s(&result["finished_reason"]).map_or_else(
                || "The turn failed".into(),
                |r| format!("The turn failed ({r})"),
            )),
            (_, m) => m,
        };
        let mut out = Vec::new();
        if let (false, Some(m)) = (ok, &message) {
            out.extend(self.error(m.clone()));
        }
        self.errors.clear();
        self.said.clear();
        self.running.clear();
        // `-p` waits for its subagents: one that hasn't reported by now was cut off.
        for lane in std::mem::take(&mut self.unreported) {
            out.push(Event::SubagentEnded {
                id: lane,
                end: LaneEnd::Stopped,
            });
        }
        out.push(Event::Usage {
            context_pct: None,
            cost_usd: None,
        });
        out.push(Event::TurnDone { ok, message });
        out
    }
}

impl Translator for AgyTranslator {
    /// agy takes no request before the first message.
    fn hello(&mut self) -> Vec<String> {
        Vec::new()
    }

    fn decode(&mut self, line: &str) -> Vec<Event> {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            // agy's words outside its events (a refused mode may come this way too).
            return self.refusal(line);
        };
        match v["event"].as_str() {
            Some("init") => {
                let conversation = s(&v["conversation_id"]).unwrap_or_default();
                let mut out = vec![Event::Started {
                    conversation: conversation.clone(),
                    model: None,
                }];
                out.extend(self.follow_main(&conversation));
                out
            }
            Some("step_update") if v["step_update"].is_object() => {
                let mut out = self.step(&v["step_update"]);
                out.extend(self.note_step(&v["step_update"]));
                out
            }
            Some("result") if v["result"].is_object() => self.result(&v["result"]),
            _ => Vec::new(),
        }
    }

    /// A line of a subagent's transcript (M11ar): its words, its tool calls, their results, and
    /// its report to this conversation (which ends it).
    fn decode_followed(&mut self, lane: &str, line: &str) -> Vec<Event> {
        if lane == MAIN_FOLLOW {
            return self.main_line(line);
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            return Vec::new();
        };
        let at = &v["step_index"];
        let mut out = Vec::new();
        match v["type"].as_str() {
            Some("PLANNER_RESPONSE") => {
                if let Some(text) = s(&v["content"]).filter(|t| !t.trim().is_empty()) {
                    out.push(Event::MessageDone {
                        message: format!("{lane}-{at}"),
                        text: text.trim_end().to_string(),
                        parent: Some(lane.to_string()),
                    });
                }
                for (n, call) in v["tool_calls"].as_array().into_iter().flatten().enumerate() {
                    let name = s(&call["name"]).unwrap_or_default();
                    let args: serde_json::Map<String, Value> = call["args"]
                        .as_object()
                        .map(|m| m.iter().map(|(k, a)| (k.clone(), arg(a))).collect())
                        .unwrap_or_default();
                    let args = Value::Object(args);
                    let id = format!("{lane}-{at}-{n}");
                    self.calls
                        .entry(lane.to_string())
                        .or_default()
                        .push(id.clone());
                    // A lane's calls carry the agent's own words (`toolSummary`).
                    let said = s(&args["toolSummary"]);
                    let (planned, call) = activity::call_started(&name, &args, said);
                    self.activities.insert(id.clone(), call);
                    out.push(Event::ToolStarted {
                        id: id.clone(),
                        summary: tool_summary(&name, &args),
                        detail: args["CommandLine"]
                            .as_str()
                            .map(|c| ToolDetail::Command(c.to_string())),
                        parent: Some(lane.to_string()),
                        writes: Vec::new(),
                        texts: Vec::new(),
                        name: name.clone(),
                    });
                    out.push(Event::Activity {
                        id: id.clone(),
                        activity: planned,
                    });
                    let to_us = self
                        .conversation
                        .as_deref()
                        .is_some_and(|c| args["Recipient"].as_str() == Some(c));
                    if name == "send_message" && to_us {
                        self.unreported.remove(lane);
                        out.push(Event::SubagentEnded {
                            id: lane.to_string(),
                            end: LaneEnd::Done,
                        });
                    }
                }
            }
            // A tool's result: it finishes the calls the step before made.
            Some("GENERIC") => {
                let raw = s(&v["content"]).unwrap_or_default();
                // A command's header says how it exited (the agent activity chore).
                let (printed, exit) = command_output(&raw);
                let ok = exit.is_none_or(|c| c == 0);
                let output: String = raw
                    .lines()
                    .filter(|l| !l.starts_with("Created At:") && !l.starts_with("Completed At:"))
                    .collect::<Vec<_>>()
                    .join("\n");
                let ids = self.calls.remove(lane).unwrap_or_default();
                // The exit header is one command's: the step's first command call's alone.
                let own = ids
                    .iter()
                    .position(|id| self.activities.get(id).is_some_and(|c| c.command()))
                    .filter(|_| exit.is_some());
                for (n, id) in ids.into_iter().enumerate() {
                    let (ok, exit) = match own {
                        Some(at) if at != n => (true, None),
                        _ => (ok, exit),
                    };
                    let done = self
                        .activities
                        .remove(&id)
                        .map(|call| activity::call_finished(call, ok, exit, &printed, None));
                    out.push(Event::ToolFinished {
                        id: id.clone(),
                        ok,
                        summary: short(output.trim(), 60),
                        output: (!output.trim().is_empty()).then(|| output.clone()),
                    });
                    out.extend(done.map(|activity| Event::Activity { id, activity }));
                }
            }
            _ => {}
        }
        out
    }

    /// agy warns on stderr (a refused mode).
    fn decode_stderr(&mut self, line: &str) -> Vec<Event> {
        self.refusal(line)
    }

    /// Each turn is one `{"event":"user"}` line (no `role`: agy rejects it). agy asks fuxx
    /// nothing (its prompts are not routed), so there is nothing to answer; and the recordings
    /// show no way to stop a turn, so `Interrupt` writes nothing (the tab's Force stop ends the
    /// process).
    fn encode(&mut self, action: &Action) -> Vec<String> {
        match action {
            // agy can't stop one subagent from outside (its lanes never offer it).
            Action::StopSubagent { .. } => Vec::new(),
            // agy gives fuxx no way to stop a background shell (M11bj: its daemons have no ■).
            Action::StopShell { .. } => Vec::new(),
            // Its images reach it as paths in `text` (`sends_images` is false).
            Action::Send { text, .. } => self.user_message(text),
            // The closing bar's "Ask Main about it" (a finished lane): an ordinary turn that
            // names the subagent (agy has no history fuxx reads back, so no tag to parse).
            Action::About {
                label, text, live, ..
            } => {
                let state = if *live {
                    "which is still working"
                } else {
                    "which has finished"
                };
                let label = label.replace('"', "'").replace('\n', " ");
                let content = format!("About your subagent \"{label}\", {state}:\n\n{text}");
                self.user_message(&content)
            }
            Action::Allow { .. }
            | Action::AlwaysAllow { .. }
            | Action::AllowInto { .. }
            | Action::Deny { .. }
            // Print mode answers its own `ask_question` (skipped) and has no channel for
            // yours: its cards are answered by an ordinary message (`questions_by_message`).
            | Action::Answer { .. }
            | Action::Interrupt
            // Its usage is its probe's (`usage_probe`).
            | Action::ReadLimits
            // A restart starts it fresh (`Fresh::Restart`); it has no compaction of its own.
            | Action::NewConversation
            | Action::Compact
            | Action::SetModel { .. }
            | Action::SetEffort { .. }
            | Action::SetMode { .. }
            // Headless agy can't rewind (batch 3, chore 2: `branching` says so), nor take back
            // a message it was given (wave 3: `cancels_queued` says so).
            | Action::RewindFiles { .. }
            | Action::CancelQueued { .. }
            // Main can't pass a message on (`relays_to_subagents` is false): fuxx never asks.
            | Action::Relay { .. } => Vec::new(),
        }
    }
}
