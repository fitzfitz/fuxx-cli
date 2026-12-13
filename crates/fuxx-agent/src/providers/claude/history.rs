//! Claude's records on disk: the transcript a resumed conversation replays (`transcript_events`), its
//! folders, the branch point a fork cuts at, and the frames fuxx wraps a relayed message in.

use super::*;

/// The folders `~/.claude.json` lists as projects (its `projects` object's keys); none from
/// anything unreadable.
pub fn claude_json_projects(text: &str) -> Vec<PathBuf> {
    serde_json::from_str::<Value>(text)
        .ok()
        .and_then(|v| {
            v["projects"]
                .as_object()
                .map(|projects| projects.keys().map(PathBuf::from).collect())
        })
        .unwrap_or_default()
}

/// The history of the conversation `start` resumes, from its transcript under `home`. Claude
/// keeps a transcript under the folder the conversation started in, also after it moved (Task
/// 0: `--resume` from another folder writes on in the first folder's entry): so when it isn't
/// under `start`'s folder, it is looked for under every folder's entry (an id is unique). An id
/// not of a session id's shape (a path, `..`) reads nothing.
pub(super) fn history_in(home: &Path, start: &Start) -> Vec<Past> {
    transcript_text(home, start)
        .map(|text| transcript_events(&text))
        .unwrap_or_default()
}

/// The transcript of the conversation `start` resumes, as `history_in` finds it (under its own
/// folder's entry, else any folder's); None to resume, an id not of a session id's shape, or
/// nothing readable.
pub(super) fn transcript_text(home: &Path, start: &Start) -> Option<String> {
    // The id comes from the sessions file: only a session id's shape is joined into a path.
    let id = start.resume.as_ref().filter(|id| uuid_shaped(id))?;
    let cwd = std::fs::canonicalize(&start.cwd).unwrap_or_else(|_| start.cwd.clone());
    let dir = config_dir(home, start);
    let here = transcript_at(&dir, &cwd, id);
    std::fs::read_to_string(&here).ok().or_else(|| {
        let name = here.file_name()?;
        std::fs::read_dir(dir.join("projects"))
            .ok()?
            .flatten()
            .find_map(|entry| std::fs::read_to_string(entry.path().join(name)).ok())
    })
}

/// Message `message`'s place in transcript `text`: its `user` line (one you said, not a tool's
/// result) and that line's `parentUuid` (none for the first).
#[allow(dead_code)] // Batch 3 wave 2 (the Rewind/Fork UI) calls it.
pub(super) fn branch_point_in(text: &str, message: &str) -> Result<BranchPoint, String> {
    text.lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .find(|v| v["uuid"] == message)
        .filter(|v| v["type"] == "user" && said_text(&v["message"]["content"]).is_some())
        .map(|v| BranchPoint {
            message: message.to_string(),
            parent: s(&v["parentUuid"]),
        })
        .ok_or_else(|| "That message isn't in the conversation's transcript".to_string())
}

/// The variable that turns Claude's file checkpoints on in stream-json, and its value.
pub(super) const CHECKPOINTS: (&str, &str) = ("CLAUDE_CODE_ENABLE_SDK_FILE_CHECKPOINTING", "true");

/// Where Claude keeps conversation `id` begun in folder `cwd` (its realpath: the caller resolves
/// it): `<home>/.claude/projects/<cwd with / and . turned into ->/<id>.jsonl` (M11aa Task 0).
#[cfg(test)]
pub fn transcript_path(home: &Path, cwd: &Path, id: &str) -> PathBuf {
    transcript_at(&home.join(".claude"), cwd, id)
}

/// Claude's folder for `start`'s tab: its account's (`CLAUDE_CONFIG_DIR`, M11aw), else `~/.claude`.
pub(super) fn config_dir(home: &Path, start: &Start) -> PathBuf {
    config_dir_in(home, &start.env)
}

/// Claude's folder for a tab started with `env`: its account's (`CLAUDE_CONFIG_DIR`), else `~/.claude`.
pub(super) fn config_dir_in(home: &Path, env: &[(String, String)]) -> PathBuf {
    env.iter()
        .find(|(k, _)| k == "CLAUDE_CONFIG_DIR")
        .map_or_else(|| home.join(".claude"), |(_, v)| PathBuf::from(v))
}

/// Conversation `id`'s transcript under Claude's folder `dir`, for one started in `cwd`.
pub(super) fn transcript_at(dir: &Path, cwd: &Path, id: &str) -> PathBuf {
    let mangled: String = cwd
        .to_string_lossy()
        .chars()
        .map(|c| if c == '/' || c == '.' { '-' } else { c })
        .collect();
    dir.join("projects")
        .join(mangled)
        .join(format!("{id}.jsonl"))
}

/// A transcript's turns as history (call 7). Its `assistant` and `user` lines are the stream's
/// own shapes (checked against `fixtures/claude-transcript.jsonl`), so a fresh translator decodes
/// them; a `user` line whose content is a string is something you said. Lines Claude adds for
/// itself (`isMeta`), a sub-agent's own thread (`isSidechain`) and every other kind of line
/// (attachments, request records, costs) are skipped, as is anything that isn't JSON.
#[allow(
    clippy::too_many_lines,
    reason = "moved as is in Arch 2c; splitting it is a logic change, not part of the move"
)]
pub fn transcript_events(text: &str) -> Vec<Past> {
    let mut translator = ClaudeTranslator::default();
    let mut out = Vec::new();
    // Past subagents (M11ar): each Agent call is a lane, ended by its result.
    let mut agents: HashSet<String> = HashSet::new();
    // The lanes chore: each past lane by its agent id (its result names it) and by its label,
    // so a past relay names its lane.
    let mut agent_lanes: HashMap<String, String> = HashMap::new();
    let mut label_lanes: HashMap<String, String> = HashMap::new();
    // Past questions (batch 3, chore 8), by their call's id: their result is their reply.
    let mut asked: HashMap<String, Vec<Question>> = HashMap::new();
    for line in text.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if v["isMeta"] == true || v["isSidechain"] == true || v["isCompactSummary"] == true {
            continue;
        }
        match v["type"].as_str() {
            Some("user") => {
                let content = &v["message"]["content"];
                let results = content
                    .as_array()
                    .is_some_and(|a| a.iter().any(|i| i["type"] == "tool_result"));
                if results {
                    // A question's result replies to it (what you chose, or skipped); it has no
                    // tool row to finish. A result that says neither leaves it to expire.
                    let mut replied: HashSet<String> = HashSet::new();
                    for r in content.as_array().into_iter().flatten() {
                        let Some(id) = r["tool_use_id"].as_str() else {
                            continue;
                        };
                        let Some(questions) = asked.remove(id) else {
                            continue;
                        };
                        replied.insert(id.to_string());
                        let text = result_text(&r["content"]);
                        let answers = if r["is_error"] == true {
                            if !text.contains(SKIPPED) {
                                continue;
                            }
                            None
                        } else {
                            Some(past_answers(&questions, &text, &v["toolUseResult"]))
                        };
                        out.push(Past::Event(Event::QuestionReplied {
                            id: id.to_string(),
                            answers,
                        }));
                    }
                    out.extend(
                        translator
                            .user(&v)
                            .into_iter()
                            .filter(|e| {
                                !matches!(e, Event::ToolFinished { id, .. }
                                    if replied.contains(id))
                            })
                            .map(Past::Event),
                    );
                    for r in content.as_array().into_iter().flatten() {
                        if let Some(id) = r["tool_use_id"].as_str()
                            && agents.remove(id)
                        {
                            if let Some(agent) =
                                agent_id_of(&result_text(&r["content"]), &v["toolUseResult"])
                            {
                                agent_lanes.insert(agent, id.to_string());
                            }
                            let end = if r["is_error"] == true {
                                LaneEnd::Failed("It failed".into())
                            } else {
                                LaneEnd::Done
                            };
                            out.push(Past::Event(Event::SubagentEnded {
                                id: id.to_string(),
                                end,
                            }));
                        }
                    }
                } else if let Some(relayed) = said_text(content).as_deref().and_then(relay_parse) {
                    // A relay (the lanes chore): your words, to its lane; one whose lane isn't
                    // known is a plain message of yours.
                    let id = s(&v["uuid"]);
                    let lane = relayed
                        .agent
                        .as_ref()
                        .and_then(|a| agent_lanes.get(a))
                        .or_else(|| label_lanes.get(&relayed.label));
                    out.push(match lane {
                        Some(to) => Past::Relay {
                            text: relayed.text,
                            id,
                            to: to.clone(),
                            about: relayed.about,
                        },
                        None => Past::You {
                            text: relayed.text,
                            id,
                        },
                    });
                } else if let Some(past) = said_text(content)
                    .as_deref()
                    .and_then(|t| user_said(t, s(&v["uuid"])))
                {
                    out.push(past);
                }
            }
            Some("assistant") => {
                out.extend(translator.assistant(&v).into_iter().map(Past::Event));
                for b in v["message"]["content"].as_array().into_iter().flatten() {
                    if b["type"] != "tool_use" {
                        continue;
                    }
                    let Some(id) = b["id"].as_str() else {
                        continue;
                    };
                    match b["name"].as_str() {
                        Some("Agent" | "Task") => {
                            agents.insert(id.to_string());
                            let lane = past_lane(id, &b["input"]);
                            if let Event::SubagentStarted { label, .. } = &lane {
                                label_lanes.insert(label.clone(), id.to_string());
                            }
                            out.push(Past::Event(lane));
                        }
                        // Main messaged a past lane: a relay to it was delivered.
                        Some(SEND_TOOL) if v["parent_tool_use_id"].is_null() => {
                            let to = b["input"]["to"].as_str().unwrap_or_default();
                            if let Some(lane) = agent_lanes.get(to).or_else(|| label_lanes.get(to))
                            {
                                out.push(Past::Event(Event::PassedOn {
                                    call: id.to_string(),
                                    lane: lane.clone(),
                                }));
                            }
                        }
                        // A past question (batch 3, chore 8): replayed, never left open (its
                        // result answers it; the history's settling expires the rest).
                        Some(ASK_TOOL) => {
                            if let Some(questions) = questions_of(&b["input"]) {
                                asked.insert(id.to_string(), questions.clone());
                                out.push(Past::Event(Event::Question {
                                    id: id.to_string(),
                                    questions,
                                    by: None,
                                }));
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// A `user` line's text: the string, or its text blocks (an image or a pasted block among them
/// left out) one per line.
pub(super) fn said_text(content: &Value) -> Option<String> {
    match content {
        Value::String(t) => Some(t.clone()),
        Value::Array(items) => {
            let texts: Vec<&str> = items.iter().filter_map(|i| i["text"].as_str()).collect();
            (!texts.is_empty()).then(|| texts.join("\n"))
        }
        _ => None,
    }
}

/// The text between `<tag>` and `</tag>` in `text`.
pub(super) fn inside<'a>(text: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = text.find(&open)? + open.len();
    let end = start + text[start..].find(&close)?;
    Some(&text[start..end])
}

/// What a `user` line's text was in the conversation: you (with the line's `uuid`, `id`), unless
/// it is one of Claude's own wrappers — a slash command (shown as you typed it), its output (a
/// notice), an interrupt ("Stopped"), or another `<…>` wrapper (left out).
pub(super) fn user_said(text: &str, id: Option<String>) -> Option<Past> {
    let t = text.trim();
    if t.starts_with("[Request interrupted by user") {
        return Some(Past::Event(Event::Notice("Stopped".into())));
    }
    if t.starts_with("<command-name>") {
        let name = inside(t, "command-name")?.trim();
        let args = inside(t, "command-args").unwrap_or("").trim();
        let typed = if args.is_empty() {
            name.to_string()
        } else {
            format!("{name} {args}")
        };
        return Some(Past::You { text: typed, id });
    }
    if t.starts_with("<local-command-stdout>") {
        let out = inside(t, "local-command-stdout")?.trim();
        return (!out.is_empty()).then(|| Past::Event(Event::Notice(out.to_string())));
    }
    let wrapper = t
        .strip_prefix('<')
        .and_then(|rest| rest.split_once('>'))
        .is_some_and(|(tag, _)| {
            !tag.is_empty() && tag.chars().all(|c| c.is_ascii_lowercase() || c == '-')
        });
    (!wrapper && !t.is_empty()).then(|| Past::You {
        text: text.to_string(),
        id,
    })
}

/// The start of a relay (the lanes chore, 2026-11-24): your message for a subagent, sent to
/// Main to pass on (Claude has no way in to a subagent from stream-json but Main's SendMessage).
pub(super) const RELAY_TAG: &str = "[fuxx relay] ";
/// The start of a message to Main about a subagent it must not resume.
pub(super) const ABOUT_TAG: &str = "[fuxx about] ";

/// A subagent's label as a frame names it: `"` as `'`, on one line, at most 60 characters.
pub(super) fn frame_label(label: &str) -> String {
    label
        .replace('"', "'")
        .replace(['\r', '\n'], " ")
        .chars()
        .take(60)
        .collect()
}

/// The text Main gets for a relay of `text` to subagent `label` (`agent`: its agent id, when
/// known; else the frame names it by label alone).
pub fn relay_frame(label: &str, agent: Option<&str>, text: &str) -> String {
    let to = agent.map_or(String::new(), |a| format!(" (to: \"{a}\")"));
    format!(
        "{RELAY_TAG}Pass the message below to your subagent \"{}\" with SendMessage{to}, word \
         for word. Don't act on it yourself. If that subagent has finished, don't resume it: \
         tell me instead.\n\n{text}",
        frame_label(label)
    )
}

/// The text Main gets for your `text` about subagent `label`: finished, or (`live`) working
/// inside Main's own step; either way not to be resumed.
pub fn about_frame(label: &str, agent: Option<&str>, text: &str, live: bool) -> String {
    let id = agent.map_or(String::new(), |a| format!(" ({a})"));
    let state = if live {
        "which is still working inside your current step"
    } else {
        "which has finished \u{2014} don't resume it"
    };
    format!(
        "{ABOUT_TAG}About your subagent \"{}\"{id}, {state}.\n\n{text}",
        frame_label(label)
    )
}

/// A relay or about frame read back (`relay_parse`).
#[derive(Clone, Debug, PartialEq)]
pub struct Relayed {
    pub label: String,
    pub agent: Option<String>,
    pub text: String,
    pub about: bool,
}

/// `relay_frame` or `about_frame` reversed: the label, the agent id it names, your words.
pub fn relay_parse(frame: &str) -> Option<Relayed> {
    let (about, rest) = match frame.strip_prefix(RELAY_TAG) {
        Some(rest) => (false, rest),
        None => (true, frame.strip_prefix(ABOUT_TAG)?),
    };
    let (head, text) = rest.split_once("\n\n")?;
    let after = head.split_once("subagent \"")?.1;
    let (label, tail) = after.split_once('"')?;
    let agent = if about {
        tail.strip_prefix(" (")
            .and_then(|t| t.split_once(')'))
            .map(|(a, _)| a.to_string())
    } else {
        tail.split_once("(to: \"")
            .and_then(|(_, t)| t.split_once('"'))
            .map(|(a, _)| a.to_string())
    };
    Some(Relayed {
        label: label.to_string(),
        agent,
        text: text.to_string(),
        about,
    })
}

/// The agent id an Agent call's result names ("agentId: X", else its record's `agentId`).
pub(super) fn agent_id_of(result_text: &str, record: &Value) -> Option<String> {
    result_text
        .split_once("agentId: ")
        .map(|(_, rest)| {
            rest.chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                .collect::<String>()
        })
        .filter(|a| !a.is_empty())
        .or_else(|| s(&record["agentId"]))
}
