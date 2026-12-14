//! The translator's door (`Translator for ClaudeTranslator`): decoding a line, encoding fuxx's actions,
//! and the lines it writes (a message's content, a user line, a control response).

use super::*;

/// A message's `content`: the text as it is, or with images a block each, then the text block
/// (none when there is no text: the API refuses an empty one).
pub(super) fn content(text: &str, images: &[Picture]) -> Value {
    if images.is_empty() {
        return json!(text);
    }
    // A pasted image's marker just before it: "[Image #1]" in the text means this picture.
    let mut blocks: Vec<Value> = images
        .iter()
        .flat_map(|p| {
            let label = p
                .label
                .as_deref()
                .map(|l| json!({"type": "text", "text": l}));
            label.into_iter().chain([json!({"type": "image",
            "source": {"type": "base64", "media_type": p.media_type, "data": &*p.data}})])
        })
        .collect();
    if !text.is_empty() {
        blocks.push(json!({"type": "text", "text": text}));
    }
    Value::Array(blocks)
}

/// A message of yours as Claude reads it on stdin; `id`: fuxx's id for it (batch 3, chore 2:
/// the echo and the transcript carry it).
pub(super) fn user_line(text: &str, images: &[Picture], id: Option<&str>) -> String {
    let mut line = json!({"type": "user",
        "message": {"role": "user", "content": content(text, images)}});
    if let Some(id) = id {
        line["uuid"] = json!(id);
    }
    line.to_string()
}

pub(super) fn control_response(request_id: &str, response: Value) -> String {
    json!({"type": "control_response",
        "response": {"subtype": "success", "request_id": request_id, "response": response}})
    .to_string()
}

impl Translator for ClaudeTranslator {
    fn carried(&self) -> Option<Carry> {
        Some(Carry::new(self.task_list.clone()))
    }

    fn carry_on(&mut self, carry: Carry) {
        if let Some(tasks) = carry.take::<tasks::Tasks>() {
            self.task_list = tasks;
        }
    }

    fn hello(&mut self) -> Vec<String> {
        vec![initialize_line()]
    }

    fn decode(&mut self, line: &str) -> Vec<Event> {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            return Vec::new();
        };
        match v["type"].as_str() {
            Some("system") => self.system(&v),
            Some("control_response") if is_init_answer(&v) => {
                vec![Event::Catalog(catalog_of(&v["response"]["response"]))]
            }
            // A refused stop of one subagent (M11ar) or a shell (chore 16): said, not swallowed.
            Some("control_response")
                if v["response"]["request_id"]
                    .as_str()
                    .is_some_and(|r| r.starts_with("fuxx-stop-")) =>
            {
                let what = match v["response"]["request_id"].as_str() {
                    Some(r) if r.starts_with(shells::STOP_PREFIX) => "shell",
                    _ => "subagent",
                };
                match v["response"]["subtype"].as_str() {
                    Some("error") => vec![Event::Notice(format!(
                        "Couldn't stop the {what}: {}",
                        s(&v["response"]["error"]).unwrap_or_else(|| "no reason given".into())
                    ))],
                    _ => Vec::new(),
                }
            }
            Some("control_response")
                if v["response"]["request_id"]
                    .as_str()
                    .is_some_and(|r| self.rewinds.contains_key(r)) =>
            {
                self.rewound(&v)
            }
            // The answer to a cancel fuxx asked: `{cancelled, message_uuid?}`; an error (an
            // older Claude) is not cancelled.
            Some("control_response")
                if v["response"]["request_id"]
                    .as_str()
                    .is_some_and(|r| self.cancels.contains_key(r)) =>
            {
                let response = &v["response"];
                let rid = response["request_id"].as_str().unwrap_or_default();
                let Some(id) = self.cancels.remove(rid) else {
                    return Vec::new();
                };
                let cancelled =
                    response["subtype"] == "success" && response["response"]["cancelled"] == true;
                vec![Event::QueuedCancelled { id, cancelled }]
            }
            Some("control_response") => self.answered(&v),
            Some("stream_event") => self.stream_event(&v),
            Some("assistant") => self.assistant(&v),
            // An echo of a message of yours (`--replay-user-messages`): it was read.
            Some("user")
                if v["isReplay"] == true && said_text(&v["message"]["content"]).is_some() =>
            {
                if self.own_echo(&v) {
                    return Vec::new();
                }
                vec![Event::Taken { id: s(&v["uuid"]) }]
            }
            Some("user") => self.user(&v),
            Some("result") => self.result(&v),
            Some("rate_limit_event") => rate_limit(&v),
            // `/clear`: then a new `system/init` under a new session id (Claude Code 2.1.330).
            Some("conversation_reset") => vec![Event::Cleared],
            // A guess at your next message, about a second after a turn's `result` (with
            // `--prompt-suggestions true`; Claude Code 2.1.330). Not every turn has one.
            Some("prompt_suggestion") => v["suggestion"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| vec![Event::Suggestion(s.to_string())])
                .unwrap_or_default(),
            Some("control_request") if v["request"]["subtype"] == "can_use_tool" => {
                self.permission(&v)
            }
            Some("control_cancel_request") => self.withdrawn(&v),
            _ => Vec::new(),
        }
    }

    fn encode(&mut self, action: &Action) -> Vec<String> {
        match action {
            // One subagent alone (M11ar), by its task id.
            Action::StopSubagent { lane } => match self.tasks.get(lane) {
                Some(task) => vec![stop_task(&format!("fuxx-stop-{task}"), task)],
                None => Vec::new(),
            },
            // A background shell (chore 16): the same `stop_task`, by its task id.
            Action::StopShell { id } => vec![stop_task(&shells::stop_request(id), id)],
            // Its `@path`s are read from the text (M11ay): `files` add nothing.
            Action::Send {
                text, images, id, ..
            } => vec![user_line(text, images, id.as_deref())],
            // M11ay: its own commands, as typed (`/clear` answers `conversation_reset` → `Event::Cleared`).
            Action::NewConversation => vec![self.own_line("/clear")],
            Action::Compact => vec![self.own_line("/compact")],
            // The lanes chore: a message to Main, framed; the lane's agent id is its task's.
            Action::Relay {
                lane,
                label,
                text,
                id,
            } => {
                let wire = relay_frame(label, self.tasks.get(lane).map(String::as_str), text);
                vec![user_line(&wire, &[], id.as_deref())]
            }
            Action::About {
                lane,
                label,
                text,
                id,
                live,
            } => {
                let agent = self.tasks.get(lane).map(String::as_str);
                let wire = about_frame(label, agent, text, *live);
                vec![user_line(&wire, &[], id.as_deref())]
            }
            Action::RewindFiles { message, dry_run } => self.rewind_files(message, *dry_run),
            Action::CancelQueued { id } => self.cancel_queued(id),
            // Its usage is its probe's (`usage_probe`).
            Action::ReadLimits => Vec::new(),
            Action::Interrupt => vec![control_request(
                "fuxx-stop",
                json!({"subtype": "interrupt"}),
            )],
            Action::Allow { id } => self.allow(id, false),
            Action::AlwaysAllow { id } => self.allow(id, true),
            Action::AllowInto { id, mode } => self.allow_into(id, mode),
            Action::SetModel { model } => {
                let id = self.set_id();
                let request = json!({"subtype": "set_model", "model": model});
                vec![self.ask(id, request, Asked::Model(model.clone()))]
            }
            Action::SetMode { mode } => {
                let id = self.set_id();
                let request = json!({"subtype": "set_permission_mode", "mode": mode});
                vec![self.ask(id, request, Asked::Mode(mode.clone()))]
            }
            Action::SetEffort { effort } => self.set_effort(effort),
            Action::Answer { id, answers } => match self.asks.remove(id) {
                Some((rid, input)) => vec![control_response(
                    &rid,
                    json!({"behavior": "allow", "updatedInput": answered_input(input, answers)}),
                )],
                None => Vec::new(),
            },
            // Skipping a question (batch 3, chore 8).
            Action::Deny { id, reason } if self.asks.contains_key(id) => {
                self.skip_question(id, reason.as_deref())
            }
            Action::Deny { id, reason } => self.deny(id, reason.as_deref()),
        }
    }
}

impl ClaudeTranslator {
    /// Put the files back as they were before `message` (batch 3, chore 2), or ask whether it can
    /// (`dry_run`); the answer is matched to it by its request id.
    fn rewind_files(&mut self, message: &str, dry_run: bool) -> Vec<String> {
        self.sets += 1;
        let rid = format!("fuxx-rewind-{}", self.sets);
        let mut request = json!({"subtype": "rewind_files", "user_message_id": message});
        if dry_run {
            request["dry_run"] = json!(true);
        }
        self.rewinds
            .insert(rid.clone(), (message.to_string(), dry_run));
        vec![control_request(&rid, request)]
    }

    /// Take back a queued message not read yet; the answer is matched to it by its request id.
    fn cancel_queued(&mut self, id: &str) -> Vec<String> {
        self.sets += 1;
        let rid = format!("fuxx-cancel-{}", self.sets);
        self.cancels.insert(rid.clone(), id.to_string());
        vec![control_request(
            &rid,
            json!({"subtype": "cancel_async_message", "message_uuid": id}),
        )]
    }

    /// Yes to a permission, `always` with the rules Claude suggested for it.
    fn allow(&mut self, id: &str, always: bool) -> Vec<String> {
        let Some((input, suggestions, _)) = self.pending.remove(id) else {
            return Vec::new();
        };
        let mut response = json!({"behavior": "allow", "updatedInput": input});
        if always {
            response["updatedPermissions"] = suggestions;
        }
        vec![control_response(id, response)]
    }

    /// Chore 26: the allow carries the session's new mode, as Claude Code's own plan approval
    /// does (`updatedPermissions`, destination session).
    fn allow_into(&mut self, id: &str, mode: &str) -> Vec<String> {
        let Some((input, _, _)) = self.pending.remove(id) else {
            return Vec::new();
        };
        vec![control_response(
            id,
            json!({"behavior": "allow", "updatedInput": input,
                "updatedPermissions": [{"type": "setMode", "mode": mode,
                    "destination": "session"}]}),
        )]
    }

    /// The SDK's `applyFlagSettings`; its answer has no body, so `get_settings`, asked right after
    /// it, reads the effort back (Task 0).
    fn set_effort(&mut self, effort: &str) -> Vec<String> {
        let (apply_id, read_id) = (self.set_id(), self.set_id());
        let apply = self.ask(
            apply_id,
            json!({"subtype": "apply_flag_settings", "settings": {"effortLevel": effort}}),
            Asked::Effort {
                read_back: read_id.clone(),
            },
        );
        let read = self.ask(
            read_id,
            json!({"subtype": "get_settings"}),
            Asked::ReadEffort(effort.to_string()),
        );
        vec![apply, read]
    }

    /// A question skipped (batch 3, chore 8): its tool denied, with your reason or the usual one.
    fn skip_question(&mut self, id: &str, reason: Option<&str>) -> Vec<String> {
        let Some((rid, _)) = self.asks.remove(id) else {
            return Vec::new();
        };
        let message = reason.unwrap_or(SKIPPED);
        vec![control_response(
            &rid,
            json!({"behavior": "deny", "message": message}),
        )]
    }

    /// No to a permission: its call remembered as denied (its row says so).
    fn deny(&mut self, id: &str, reason: Option<&str>) -> Vec<String> {
        let Some((_, _, call)) = self.pending.remove(id) else {
            return Vec::new();
        };
        self.denied.extend(call);
        let message = activity::deny_message(reason);
        vec![control_response(
            id,
            json!({"behavior": "deny", "message": message}),
        )]
    }
}

/// A control request line: `request` under the id its answer will carry.
pub(super) fn control_request(id: &str, request: Value) -> String {
    json!({"type": "control_request", "request_id": id, "request": request}).to_string()
}

/// Stop task `task` (a subagent or a background shell) under request id `id`.
fn stop_task(id: &str, task: &str) -> String {
    control_request(id, json!({"subtype": "stop_task", "task_id": task}))
}
