//! Claude Code's `--output-format stream-json` / `--input-format stream-json` wire format
//! (recorded fixtures: `fixtures/claude-*.jsonl`, Claude Code 2.1.323) to fuxx events and back.

use super::*;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

mod activity;
#[cfg(test)]
mod fresh_tests;
mod sessions;
mod shells;

pub struct Claude;
pub static CLAUDE: Claude = Claude;

static INFO: ProviderInfo = ProviderInfo {
    name: "claude",
    label: "Claude",
    badge: "CC",
    who: ("\u{2733}", "Claude"),
    badge_rgb: 0x7a4a2a,
    logo: Some(crate::logos::Logo::Claude),
    interrupts: true,
    modes: &[
        ModeChoice {
            id: "default",
            label: "Ask before edits",
            about: "Asks before it edits files or runs commands",
        },
        ModeChoice {
            id: "acceptEdits",
            label: "Accept edits",
            about: "Edits files without asking; asks before running commands",
        },
        ModeChoice {
            id: "plan",
            label: "Plan",
            about: "Plans first and asks for approval before changing anything",
        },
        ModeChoice {
            id: "auto",
            label: "Auto",
            about: "Decides for itself which actions need asking",
        },
    ],
    default_mode: Some("auto"),
};

/// The id the start-up `initialize` request carries, and its answer's `request_id`.
const INIT_ID: &str = "fuxx-init";

/// The `initialize` request line.
fn initialize_line() -> String {
    json!({"type": "control_request", "request_id": INIT_ID,
        "request": {"subtype": "initialize", "hooks": null}})
    .to_string()
}

/// Whether `line` is the answer to `initialize`.
fn is_initialize_answer(line: &str) -> bool {
    serde_json::from_str::<Value>(line).is_ok_and(|v| is_init_answer(&v))
}

fn is_init_answer(v: &Value) -> bool {
    v["type"] == "control_response"
        && v["response"]["request_id"] == INIT_ID
        && v["response"]["subtype"] == "success"
}

/// The aliases `--model` takes, as a menu of last resort: the order the design lists them.
const FALLBACK_ALIASES: &[(&str, &str)] = &[
    ("opus", "Opus"),
    ("sonnet", "Sonnet"),
    ("haiku", "Haiku"),
    ("fable", "Fable"),
];

/// The effort levels Claude Code 2.1.326 lists for its current model aliases (`initialize`).
const FALLBACK_EFFORTS: &[&str] = &["low", "medium", "high", "xhigh", "max"];

/// The catalog an `initialize` answer's `response` holds. `models` missing or empty: the
/// aliases stand in (`fallback_models`). `commands` come first, then the `agents`.
fn catalog_of(response: &Value) -> Catalog {
    let mut models: Vec<ModelChoice> = response["models"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| {
            let id = s(&m["value"])?;
            Some(ModelChoice {
                label: s(&m["displayName"]).unwrap_or_else(|| id.clone()),
                resolves_to: s(&m["resolvedModel"]),
                efforts: m["supportedEffortLevels"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|l| {
                        Some(EffortChoice {
                            level: s(l)?,
                            model_id: None,
                        })
                    })
                    .collect(),
                id,
            })
        })
        .collect();
    let fallback_models = models.is_empty();
    if fallback_models {
        models = CLAUDE.fallback_models();
    }
    let named = |list: &Value, kind: CommandKind| -> Vec<AgentCommand> {
        list.as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| {
                Some(AgentCommand {
                    name: s(&c["name"])?,
                    about: s(&c["description"]).unwrap_or_default(),
                    kind,
                    aliases: c["aliases"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(s)
                        .collect(),
                })
            })
            .collect()
    };
    let mut commands = named(&response["commands"], CommandKind::Command);
    commands.extend(named(&response["agents"], CommandKind::Agent));
    Catalog {
        models,
        fallback_models,
        commands,
        mode: s(&response["current_permission_mode"]),
    }
}

/// Flags fuxx sets itself, with whether each takes a value: an `extra_args` entry naming one
/// is dropped (with its value).
const OWNED_FLAGS: &[(&str, bool)] = &[
    ("-p", false),
    ("--print", false),
    ("--input-format", true),
    ("--output-format", true),
    ("--permission-prompt-tool", true),
    ("--permission-prompts", true),
    ("--resume", true),
    ("-r", true),
    ("--session-id", true),
    ("--continue", false),
    ("-c", false),
    // Branching (batch 3, chore 2): fuxx's own when it rewinds or forks.
    ("--fork-session", false),
    ("--resume-session-at", true),
    ("--resume-drops-turn", true),
    ("--rewind-files", true),
];

/// The flags that name the conversation a `claude` works on.
const CONVERSATION_FLAGS: &[&str] = &["--resume", "-r", "--session-id"];

impl Provider for Claude {
    fn info(&self) -> &'static ProviderInfo {
        &INFO
    }

    fn argv(&self, start: &Start) -> Vec<String> {
        let mut a: Vec<String> = [
            "claude",
            "-p",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose",
            "--include-partial-messages",
            // Each message echoed when Claude reads it (`Event::Taken`): a note sent mid-turn
            // is read in that turn, with no `result` of its own (your report, 2026-11-22).
            "--replay-user-messages",
            "--permission-prompt-tool",
            "stdio",
        ]
        .map(String::from)
        .to_vec();
        match (&start.branch, &start.resume, &start.new_id) {
            // Rewind and Fork (batch 3, chore 2): the old conversation resumed up to the entry
            // before the cut message, as a new session under fuxx's id (`--fork-session`): the
            // old transcript is never touched (Claude Code 2.1.330's `--help`).
            (Some(Branch { from, at: Some(at) }), _, new_id) => {
                a.extend(["--resume".to_string(), from.clone()]);
                a.extend(["--resume-session-at".to_string(), at.clone()]);
                a.push("--fork-session".to_string());
                if let Some(id) = new_id {
                    a.extend(["--session-id".to_string(), id.clone()]);
                }
            }
            // The first message cut: nothing to keep, a fresh conversation.
            (Some(Branch { at: None, .. }), _, Some(id)) => {
                a.extend(["--session-id".to_string(), id.clone()])
            }
            (Some(Branch { at: None, .. }), _, None) => {}
            (None, Some(id), _) => a.extend(["--resume".to_string(), id.clone()]),
            // A new conversation under the id fuxx chose: init reports that same id (checked
            // with Claude Code 2.1.326; an id already used is refused).
            (None, None, Some(id)) => a.extend(["--session-id".to_string(), id.clone()]),
            (None, None, None) => {}
        }
        // What was chosen replaces the same flag in the preset; what wasn't, passes through.
        let mut owned = OWNED_FLAGS.to_vec();
        for (flag, value) in [
            ("--model", &start.model),
            ("--effort", &start.effort),
            ("--permission-mode", &start.mode),
        ] {
            if let Some(value) = value {
                owned.push((flag, true));
                a.extend([flag.to_string(), value.clone()]);
            }
        }
        // The temp-files chore: the `$TMPDIR` line, after your own appended prompt if you gave one.
        owned.push(("--append-system-prompt", true));
        let appended = match flag_value(&start.extra_args, "--append-system-prompt") {
            Some(yours) => format!("{yours}\n\n{}", fuxx_base::temp_files::INSTRUCTION),
            None => fuxx_base::temp_files::INSTRUCTION.to_string(),
        };
        a.extend(["--append-system-prompt".to_string(), appended]);
        a.extend(pass_through(&start.extra_args, &owned));
        a
    }

    /// The stream-json process without a conversation, asked `initialize`: it answers in about
    /// half a second and leaves no transcript (Task 0).
    fn catalog_probes(&self) -> Vec<Probe> {
        let start = Start {
            env: Vec::new(),
            cwd: PathBuf::from("."),
            resume: None,
            new_id: None,
            mode: None,
            model: None,
            effort: None,
            extra_args: Vec::new(),
            branch: None,
        };
        vec![Probe {
            argv: self.argv(&start),
            stdin: vec![initialize_line()],
            until: Some(is_initialize_answer),
            env: Vec::new(),
        }]
    }

    /// The tab's own process answers `initialize` (its `hello`): `Event::Catalog`.
    fn catalog_on_start(&self) -> bool {
        true
    }

    fn read_catalog(&self, outputs: &[String]) -> Result<Catalog, String> {
        outputs
            .iter()
            .flat_map(|o| o.lines())
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .find(is_init_answer)
            .map(|v| catalog_of(&v["response"]["response"]))
            .ok_or_else(|| "no answer to initialize".to_string())
    }

    /// Claude guesses your next message after a turn when asked by this flag...
    fn suggestion_flags(&self) -> Vec<String> {
        vec!["--prompt-suggestions".into(), "true".into()]
    }

    /// File checkpoints, always: stream-json keeps none unless this is set (Claude Code
    /// 2.1.330's binary; `CLAUDE_CODE_DISABLE_FILE_CHECKPOINTING` still vetoes it), and Rewind's
    /// file undo needs them (batch 3, chore 2). With suggestions on, the variable without which
    /// it sent one rarely in recordings (Claude Code 2.1.330).
    fn process_env(&self, suggestions: bool) -> Vec<(String, String)> {
        let mut env = vec![(CHECKPOINTS.0.into(), CHECKPOINTS.1.into())];
        if suggestions {
            env.push(("CLAUDE_CODE_ENABLE_PROMPT_SUGGESTION".into(), "1".into()));
        }
        env
    }

    /// Rewind and Fork through `--resume-session-at` and `--fork-session`, files through its
    /// checkpoints (batch 3, chore 2).
    fn branching(&self) -> Branching {
        Branching {
            rewind: true,
            fork: true,
            files: true,
        }
    }

    /// A message not read yet goes back with `cancel_async_message` (Claude Code 2.1.330's
    /// print mode; batch 3, wave 3).
    /// Main passes your message on with SendMessage (the lanes chore, 2026-11-24).
    fn relays_to_subagents(&self) -> bool {
        true
    }

    /// `general-purpose` is Claude's catch-all subagent type (the subagent row chore).
    fn generic_lane_kind(&self, kind: &str) -> bool {
        kind.trim().is_empty() || kind == "general-purpose"
    }

    fn cancels_queued(&self) -> bool {
        true
    }

    /// The `uuid` of a stream-json `user` line is fuxx's to choose: the echo and the transcript
    /// carry it (batch 3, chore 2).
    fn fresh_message_id(&self) -> Option<String> {
        new_uuid()
    }

    /// The message's `parentUuid` in its transcript (any chain entry: `--resume-session-at`
    /// keeps up to and including it).
    fn branch_point(
        &self,
        home: &Path,
        start: &Start,
        message: &str,
    ) -> Result<BranchPoint, String> {
        let text = transcript_text(home, start)
            .ok_or_else(|| "Couldn't read the conversation's transcript".to_string())?;
        branch_point_in(&text, message)
    }

    /// `claude -p --resume S --rewind-files <message>`: puts the files back and exits, no
    /// prompt needed (its `--help`); with checkpoints on, as the tab's process ran.
    fn rewind_files_probe(&self, start: &Start, message: &str) -> Option<Probe> {
        let id = start.resume.as_ref().filter(|id| uuid_shaped(id))?;
        if !uuid_shaped(message) {
            return None;
        }
        Some(Probe {
            argv: ["claude", "-p", "--resume", id, "--rewind-files", message]
                .map(String::from)
                .to_vec(),
            stdin: Vec::new(),
            until: None,
            env: [self.process_env(false), start.env.clone()].concat(),
        })
    }

    /// ✦ (M11aq): once, as text, on the quick model, not kept as a session.
    fn message_probe(&self, prompt: &str) -> Option<Probe> {
        Some(Probe {
            argv: [
                "claude",
                "-p",
                prompt,
                "--output-format",
                "text",
                "--model",
                "haiku",
                "--no-session-persistence",
                // No built-in tools: it only writes the message, never runs anything.
                "--tools",
                "",
            ]
            .map(String::from)
            .to_vec(),
            stdin: Vec::new(),
            until: None,
            env: Vec::new(),
        })
    }

    /// Its own `/clear` (M11ay).
    fn fresh(&self) -> Fresh {
        Fresh::InPlace
    }
    fn compacts(&self) -> bool {
        true
    }
    /// `/usage` in print mode ($0, no turn); `--no-session-persistence` keeps it from leaving a
    /// transcript behind (Task 0).
    fn usage_probe(&self) -> Option<Probe> {
        Some(Probe {
            argv: [
                "claude",
                "-p",
                "/usage",
                "--output-format",
                "json",
                "--no-session-persistence",
            ]
            .map(String::from)
            .to_vec(),
            stdin: Vec::new(),
            until: None,
            env: Vec::new(),
        })
    }

    /// The result's text lines (`Current session: 13% used · resets Nov 17 at 8:10pm (UTC)`),
    /// as one nameless group. A line that is no `name: value` (the header, "What's contributing
    /// to your usage?" and what explains it) is no limit and is dropped; a limit line it can't
    /// read stays as text.
    fn read_usage(&self, output: &str) -> Result<Vec<UsageGroup>, String> {
        let text = serde_json::from_str::<Value>(output)
            .ok()
            .filter(|v| !v["is_error"].as_bool().unwrap_or(false))
            .and_then(|v| s(&v["result"]))
            .ok_or_else(|| "Couldn't read usage".to_string())?;
        Ok(vec![UsageGroup {
            name: String::new(),
            about: None,
            limits: text
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(usage_line)
                .filter(|l| match l {
                    UsageLimit::Text(text) => text.contains(": "),
                    UsageLimit::Read { .. } => true,
                })
                .collect(),
        }])
    }

    fn fallback_models(&self) -> Vec<ModelChoice> {
        FALLBACK_ALIASES
            .iter()
            .map(|(id, label)| ModelChoice {
                id: id.to_string(),
                label: label.to_string(),
                resolves_to: None,
                // Haiku takes no effort (Claude Code lists none for it).
                efforts: if *id == "haiku" {
                    Vec::new()
                } else {
                    FALLBACK_EFFORTS
                        .iter()
                        .map(|l| EffortChoice {
                            level: l.to_string(),
                            model_id: None,
                        })
                        .collect()
                },
            })
            .collect()
    }

    /// Model, effort and mode switch live on the running process (`set_model`,
    /// `apply_flag_settings`, `set_permission_mode`: Task 0, before the first message and
    /// mid-conversation); a folder is a restart (`--resume` from the new folder).
    /// `set_permission_mode` takes at once, also while a turn runs (`claude-mode-mid-turn.jsonl`;
    /// the Agent SDK: "takes effect immediately for all subsequent tool requests").
    fn mode_mid_turn(&self) -> bool {
        true
    }

    /// A plan approved into Auto (`claude-plan-auto.jsonl`).
    fn plan_into_mode(&self) -> Option<&'static str> {
        Some("auto")
    }

    fn applies(&self, change: ChangeKind) -> Applies {
        match change {
            ChangeKind::Model | ChangeKind::Effort | ChangeKind::Mode => Applies::Live,
            ChangeKind::Folder => Applies::Restart,
        }
    }

    /// A session id is a UUID.
    fn is_conversation_id(&self, id: &str) -> bool {
        uuid_shaped(id)
    }

    /// Claude takes `--session-id <uuid>` for a new conversation, so fuxx picks one.
    fn fresh_conversation_id(&self) -> Option<String> {
        new_uuid()
    }

    fn classic_argv(&self, conversation: &str) -> Vec<String> {
        ["claude", "--resume", conversation]
            .map(String::from)
            .to_vec()
    }

    fn program(&self) -> &'static str {
        "claude"
    }

    /// `--resume <id>`, `-r <id>` or `--session-id <id>` (or `=<id>`), the id a session id
    /// (a UUID: `uuid_shaped`); any other word after one of those (a word of a prompt `ps`
    /// joined in, the `--resume` picker's search) names nothing, and the search goes on.
    /// An npm install's `claude` (node) sets `process.title = "claude"`, which writes over its
    /// arguments: `ps` then shows `claude` alone, and this says None.
    fn conversation_in_args(&self, args: &str) -> Option<String> {
        conversation_after(args, CONVERSATION_FLAGS, uuid_shaped)
    }

    /// `claude-opus-5-5` → `opus`: the family, the word after the `claude-` prefix.
    fn model_label(&self, model: &str) -> String {
        match model.strip_prefix("claude-") {
            Some(rest) => rest.split('-').next().unwrap_or(rest).to_string(),
            None => model.to_string(),
        }
    }

    /// `initialize`'s `default` entry ("Default (recommended)") stands for whichever model
    /// Claude picks; an alias such as `opus` names the same model by its own name.
    fn stands_for_default(&self, id: &str) -> bool {
        id == "default"
    }

    fn translator(&self) -> Box<dyn Translator> {
        Box::new(ClaudeTranslator::default())
    }

    /// Image content blocks in a user message (Task 0: `claude-image.jsonl`).
    fn sends_images(&self) -> bool {
        true
    }

    /// The API's per-image limit, 5 MB, is on the base64 it is sent as (Anthropic's vision
    /// docs), so a file of 3.75 MB is the most it takes (R8).
    fn image_limit(&self) -> ImageLimit {
        ImageLimit::Encoded(5 * 1024 * 1024)
    }

    /// "No conversation found with session ID: …" (on stderr and in the `result`'s errors).
    fn unknown_conversation(&self, said: &str) -> bool {
        said.contains("No conversation found")
    }

    /// `--resume` doesn't replay on stdout (Task 0): the turns come from Claude's transcript of
    /// the conversation. None to resume, no home, or a missing or unreadable file: none.
    fn history(&self, start: &Start) -> Vec<Past> {
        match std::env::var_os("HOME") {
            Some(home) => history_in(Path::new(&home), start),
            None => Vec::new(),
        }
    }

    fn session_home(&self, env: &[(String, String)], home: &Path) -> Option<PathBuf> {
        Some(config_dir_in(home, env))
    }

    fn session_files(&self, home: &Path, project: &Path, id: &str) -> Vec<PathBuf> {
        sessions::files(home, project, id)
    }

    fn delete_way(&self, _id: &str) -> DeleteWay {
        DeleteWay::Files
    }

    /// The `projects` keys of `~/.claude.json` (only read; missing or unreadable: none).
    fn known_folders(&self, home: &Path) -> Vec<PathBuf> {
        std::fs::read_to_string(home.join(".claude.json"))
            .map(|text| claude_json_projects(&text))
            .unwrap_or_default()
    }
}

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
fn history_in(home: &Path, start: &Start) -> Vec<Past> {
    transcript_text(home, start)
        .map(|text| transcript_events(&text))
        .unwrap_or_default()
}

/// The transcript of the conversation `start` resumes, as `history_in` finds it (under its own
/// folder's entry, else any folder's); None to resume, an id not of a session id's shape, or
/// nothing readable.
fn transcript_text(home: &Path, start: &Start) -> Option<String> {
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
fn branch_point_in(text: &str, message: &str) -> Result<BranchPoint, String> {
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
const CHECKPOINTS: (&str, &str) = ("CLAUDE_CODE_ENABLE_SDK_FILE_CHECKPOINTING", "true");

/// Where Claude keeps conversation `id` begun in folder `cwd` (its realpath: the caller resolves
/// it): `<home>/.claude/projects/<cwd with / and . turned into ->/<id>.jsonl` (M11aa Task 0).
#[cfg(test)]
pub fn transcript_path(home: &Path, cwd: &Path, id: &str) -> PathBuf {
    transcript_at(&home.join(".claude"), cwd, id)
}

/// Claude's folder for `start`'s tab: its account's (`CLAUDE_CONFIG_DIR`, M11aw), else `~/.claude`.
fn config_dir(home: &Path, start: &Start) -> PathBuf {
    config_dir_in(home, &start.env)
}

/// Claude's folder for a tab started with `env`: its account's (`CLAUDE_CONFIG_DIR`), else `~/.claude`.
fn config_dir_in(home: &Path, env: &[(String, String)]) -> PathBuf {
    env.iter()
        .find(|(k, _)| k == "CLAUDE_CONFIG_DIR")
        .map_or_else(|| home.join(".claude"), |(_, v)| PathBuf::from(v))
}

/// Conversation `id`'s transcript under Claude's folder `dir`, for one started in `cwd`.
fn transcript_at(dir: &Path, cwd: &Path, id: &str) -> PathBuf {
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
fn said_text(content: &Value) -> Option<String> {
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
fn inside<'a>(text: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = text.find(&open)? + open.len();
    let end = start + text[start..].find(&close)?;
    Some(&text[start..end])
}

/// What a `user` line's text was in the conversation: you (with the line's `uuid`, `id`), unless
/// it is one of Claude's own wrappers — a slash command (shown as you typed it), its output (a
/// notice), an interrupt ("Stopped"), or another `<…>` wrapper (left out).
fn user_said(text: &str, id: Option<String>) -> Option<Past> {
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
const RELAY_TAG: &str = "[fuxx relay] ";
/// The start of a message to Main about a subagent it must not resume.
const ABOUT_TAG: &str = "[fuxx about] ";

/// A subagent's label as a frame names it: `"` as `'`, on one line, at most 60 characters.
fn frame_label(label: &str) -> String {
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
fn agent_id_of(result_text: &str, record: &Value) -> Option<String> {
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

#[derive(Default)]
struct ClaudeTranslator {
    /// Open permission requests by request id: the tool input, the suggestions to send back,
    /// and the tool call's id (a denied call is "not run": the agent activity chore).
    pending: HashMap<String, (Value, Value, Option<String>)>,
    /// The agent activity chore: each tool call between its start and its result.
    calls: HashMap<String, activity::Call>,
    /// The tool calls whose permission was denied.
    denied: HashSet<String>,
    /// The model named by `system/init`, whose `modelUsage` entry sizes the context.
    model: Option<String>,
    /// The context window the last finished turn reported (for when no model is named).
    window: Option<u64>,
    /// The live changes asked and not answered yet, by request id (`fuxx-set-<n>`).
    asked: HashMap<String, Asked>,
    /// The last `fuxx-set-<n>` written.
    sets: u32,
    /// File rewinds asked and not answered yet (batch 3, chore 2), by request id
    /// (`fuxx-rewind-<n>`): the message and whether it was a dry run.
    rewinds: HashMap<String, (String, bool)>,
    /// Open questions (batch 3, chore 8: AskUserQuestion), by their tool call's id (the
    /// `Event::Question`'s): the request to answer and the tool's input, sent back with the
    /// answers.
    asks: HashMap<String, (String, Value)>,
    /// `cancel_async_message` requests asked and not yet answered: request id → message id.
    cancels: HashMap<String, String>,
    /// Subagents (M11ar): Claude's task id → the lane (its Agent call's id), and back.
    lanes: HashMap<String, String>,
    tasks: HashMap<String, String>,
    /// The foreground subagents still going (a background one may outlive the turn).
    foreground: HashSet<String>,
    /// The lanes chore: a resuming call's id (Main's SendMessage, or a wake's) → the lane it
    /// resumed, for steps that name it as their parent.
    aliases: HashMap<String, String>,
    /// Main's SendMessage calls by id: what each said (a resume's `said`).
    sends: HashMap<String, String>,
    /// Each lane by the names SendMessage may give it (`to`: its agent id is its task id, in
    /// `lanes`; else its name).
    names: HashMap<String, String>,
    /// Background shells (chore 16).
    shells: shells::Shells,
    /// The last compaction line's number (`compact-<n>`; M11ay), and the one running now.
    compactions: u32,
    compacting: Option<String>,
    /// `/clear` and `/compact` fuxx wrote itself (their id, their words): their echo is no message of yours.
    own: Vec<(Option<String>, &'static str)>,
}

/// Claude's own subagent types: a description names one of these better than its type does.
const BUILT_IN_AGENTS: [&str; 3] = ["general-purpose", "Explore", "Plan"];

/// A subagent's label: its custom type, else what it was asked to do.
fn lane_label(kind: &str, description: &str) -> String {
    if kind.is_empty() || BUILT_IN_AGENTS.contains(&kind) {
        description.to_string()
    } else {
        kind.to_string()
    }
}

/// A past Agent call (a resumed conversation's) as a lane, by the live rule.
fn past_lane(id: &str, input: &Value) -> Event {
    let kind = input["subagent_type"].as_str().unwrap_or("");
    let description = input["description"].as_str().unwrap_or("");
    Event::SubagentStarted {
        id: id.to_string(),
        parent: None,
        label: lane_label(kind, description),
        kind: kind.to_string(),
        task: input["prompt"].as_str().unwrap_or(description).to_string(),
        model: None,
        controls: LaneControls::default(),
    }
}

/// A live change asked of Claude (Task 0's requests), and what was asked for.
enum Asked {
    /// `set_model`: answered with the resolved id.
    Model(String),
    /// `set_permission_mode`: answered with the mode.
    Mode(String),
    /// `apply_flag_settings` with `effortLevel`: answered with no body; `read_back` is the
    /// `get_settings` asked after it.
    Effort { read_back: String },
    /// That `get_settings`: `applied.effort` is the effort now in use.
    ReadEffort(String),
}

fn s(v: &Value) -> Option<String> {
    v.as_str().map(str::to_string)
}

/// A tool call's one-line target: the file name, else the command's first line, else the
/// pattern, else the tool's name.
fn tool_summary(name: &str, input: &Value) -> String {
    if let Some(p) = input["file_path"].as_str() {
        return Path::new(p)
            .file_name()
            .map_or_else(|| p.to_string(), |f| f.to_string_lossy().into_owned());
    }
    if let Some(c) = input["command"].as_str() {
        return first_line(c).to_string();
    }
    if let Some(p) = input["pattern"].as_str() {
        return p.to_string();
    }
    name.to_string()
}

/// One hunk replacing `old` with `new`, with the header `diff_view::parse_diff` reads (the
/// numbers are counts from 1: an edit's own place in the file isn't known).
fn diff_body(old: &str, new: &str) -> String {
    let mut out = format!(
        "@@ -1,{} +1,{} @@\n",
        old.lines().count(),
        new.lines().count()
    );
    for (sign, text) in [('-', old), ('+', new)] {
        for line in text.lines() {
            out.push(sign);
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

fn tool_detail(name: &str, input: &Value) -> Option<ToolDetail> {
    let path = s(&input["file_path"]).unwrap_or_default();
    match name {
        "Edit" => Some(ToolDetail::Diff {
            unified: diff_body(
                input["old_string"].as_str().unwrap_or(""),
                input["new_string"].as_str().unwrap_or(""),
            ),
            path,
        }),
        "Write" => Some(ToolDetail::Diff {
            unified: diff_body("", input["content"].as_str().unwrap_or("")),
            path,
        }),
        "Bash" => s(&input["command"]).map(ToolDetail::Command),
        _ => None,
    }
}

/// The files a tool call writes: the path of an `Edit`, `Write` or `MultiEdit` (`file_path`) or
/// a `NotebookEdit` (`notebook_path`); none for any other tool, or while the input is empty.
fn tool_writes(name: &str, input: &Value) -> Vec<String> {
    let field = match name {
        "Edit" | "Write" | "MultiEdit" => "file_path",
        "NotebookEdit" => "notebook_path",
        _ => return Vec::new(),
    };
    s(&input[field]).into_iter().collect()
}

/// The new text each edit puts in its file, for the rest of fuxx to find the edit's lines
/// (M11ag). `replace_all` changes nothing: the first match is where the note goes. A call that
/// writes a file and has no text to find a note by (a `NotebookEdit`; an `Edit` or `MultiEdit`
/// with no `new_string`) says so with `NoNote`: no texts at all would read as an agent that
/// gives none.
fn tool_texts(name: &str, input: &Value) -> Vec<EditText> {
    let one = |v: &Value| match v["new_string"].as_str() {
        Some("") => Some(EditText::Removed),
        Some(t) => Some(EditText::Inserted(t.to_string())),
        None => None,
    };
    let texts: Vec<EditText> = match name {
        "Edit" => one(input).into_iter().collect(),
        "MultiEdit" => input["edits"]
            .as_array()
            .map(|a| a.iter().filter_map(one).collect())
            .unwrap_or_default(),
        "Write" => return vec![EditText::WholeFile],
        "NotebookEdit" => Vec::new(),
        _ => return Vec::new(),
    };
    if texts.is_empty() {
        vec![EditText::NoNote]
    } else {
        texts
    }
}

/// Claude's tool that asks you to choose (batch 3, chore 8).
const ASK_TOOL: &str = "AskUserQuestion";
/// Main's tool for messaging a subagent (resuming a finished one).
const SEND_TOOL: &str = "SendMessage";
/// What a skipped question tells Claude.
const SKIPPED: &str = "The user skipped these questions.";

/// AskUserQuestion's `questions`, when fuxx can read them: each with its words and options,
/// each option with a label. A missing header, description, preview or `multiSelect` is fine
/// (no recording yet: the shape is the binary's). None: shown as the generic card instead.
fn questions_of(input: &Value) -> Option<Vec<Question>> {
    let list = input["questions"].as_array().filter(|l| !l.is_empty())?;
    list.iter()
        .map(|q| {
            let text = q["question"].as_str().filter(|t| !t.trim().is_empty())?;
            let options = q["options"]
                .as_array()?
                .iter()
                .map(|o| {
                    Some(QOption {
                        label: s(&o["label"])?,
                        description: s(&o["description"]).unwrap_or_default(),
                        preview: s(&o["preview"]).filter(|p| !p.is_empty()),
                    })
                })
                .collect::<Option<Vec<QOption>>>()?;
            Some(Question {
                header: s(&q["header"]).unwrap_or_default(),
                text: text.to_string(),
                options,
                multi: q["multiSelect"].as_bool().unwrap_or(false),
            })
        })
        .collect()
}

/// A picked label as Claude reads a multi-select answer: as it is, unless it holds ", " or a
/// double quote (it would split, or read as a quoted label): then JSON-quoted (Claude's own rule).
fn listed_label(label: &str) -> String {
    if label.contains(", ") || label.contains('"') {
        Value::String(label.to_string()).to_string()
    } else {
        label.to_string()
    }
}

/// Your answers to past `questions` (one per question, in order) as their result says them:
/// the result's own record (`toolUseResult.answers`, keyed by each question's words) when it is
/// there, else its text (`User has answered your questions: "Q"="A", …`). Each answer is split
/// on ", " against its question's labels (a label with ", " or a quote comes JSON-quoted, as
/// `listed_label` sends it); what matches no label is your own words. A question with no answer
/// is left empty.
fn past_answers(questions: &[Question], text: &str, record: &Value) -> Vec<QAnswer> {
    let said: HashMap<&str, String> = match record["answers"].as_object() {
        Some(map) => questions
            .iter()
            .filter_map(|q| {
                let a = match &map.get(&q.text)? {
                    Value::String(a) => a.clone(),
                    Value::Array(list) => list
                        .iter()
                        .filter_map(Value::as_str)
                        .map(listed_label)
                        .collect::<Vec<_>>()
                        .join(", "),
                    _ => return None,
                };
                Some((q.text.as_str(), a))
            })
            .collect(),
        None => answers_in_text(questions, text),
    };
    questions
        .iter()
        .map(|q| match said.get(q.text.as_str()) {
            Some(a) => answer_of(q, a),
            None => QAnswer::default(),
        })
        .collect()
}

/// The answers in a result's text, by question: each `"Q"="` found, its answer running to the
/// next question's (less the `", ` between them), the last to the last quote.
fn answers_in_text<'q>(questions: &'q [Question], text: &str) -> HashMap<&'q str, String> {
    let mut at: Vec<(usize, usize, &str)> = questions
        .iter()
        .filter_map(|q| {
            let key = format!("\"{}\"=\"", q.text);
            let start = text.find(&key)?;
            Some((start, start + key.len(), q.text.as_str()))
        })
        .collect();
    at.sort_unstable();
    let mut out = HashMap::new();
    for (k, &(_, from, q)) in at.iter().enumerate() {
        let rest = match at.get(k + 1) {
            Some(&(next, _, _)) => text[from..next]
                .strip_suffix(", ")
                .unwrap_or(&text[from..next]),
            None => &text[from..],
        };
        let Some(end) = rest.rfind('"') else {
            continue;
        };
        out.insert(q, rest[..end].to_string());
    }
    out
}

/// One answer's words read back against question `q`'s labels: a single-select's whole answer
/// is a label or your words; a multi-select's parts are taken from the start while they are
/// labels, the rest is your words.
fn answer_of(q: &Question, said: &str) -> QAnswer {
    let said = said.trim();
    if said.is_empty() {
        return QAnswer::default();
    }
    if !q.multi {
        return match q.options.iter().find(|o| o.label == said) {
            Some(o) => QAnswer {
                labels: vec![o.label.clone()],
                other: None,
            },
            None => QAnswer {
                labels: Vec::new(),
                other: Some(said.to_string()),
            },
        };
    }
    // The longest label first, so "Unit tests, e2e" never reads as "Unit".
    let mut options: Vec<&QOption> = q.options.iter().collect();
    options.sort_by_key(|o| std::cmp::Reverse(listed_label(&o.label).len()));
    let mut labels = Vec::new();
    let mut rest = said;
    'parts: while !rest.is_empty() {
        for o in &options {
            let shown = listed_label(&o.label);
            if let Some(after) = rest.strip_prefix(shown.as_str())
                && (after.is_empty() || after.starts_with(", "))
            {
                if !labels.contains(&o.label) {
                    labels.push(o.label.clone());
                }
                rest = after.strip_prefix(", ").unwrap_or(after);
                continue 'parts;
            }
        }
        break;
    }
    // In the options' order, as the card keeps them.
    labels.sort_by_key(|l| q.options.iter().position(|o| &o.label == l));
    QAnswer {
        labels,
        other: (!rest.trim().is_empty()).then(|| rest.trim().to_string()),
    }
}

/// AskUserQuestion's `input` with your `answers` (one per question, in order): `answers` keyed
/// by each question's exact words (a multi-select's picks and your own words joined by ", "),
/// and `annotations` with the preview of a single-select's pick. An unanswered question is left
/// out.
fn answered_input(mut input: Value, answers: &[QAnswer]) -> Value {
    let mut said = serde_json::Map::new();
    let mut notes = serde_json::Map::new();
    let questions = input["questions"].as_array().cloned().unwrap_or_default();
    for (q, answer) in questions.iter().zip(answers) {
        let Some(text) = q["question"].as_str() else {
            continue;
        };
        let other = answer
            .other
            .as_deref()
            .map(str::trim)
            .filter(|o| !o.is_empty());
        let value = if q["multiSelect"] == true {
            let mut parts: Vec<String> = answer.labels.iter().map(|l| listed_label(l)).collect();
            parts.extend(other.map(String::from));
            parts.join(", ")
        } else {
            match other {
                Some(o) => o.to_string(),
                None => answer.labels.first().cloned().unwrap_or_default(),
            }
        };
        if value.is_empty() {
            continue;
        }
        if q["multiSelect"] != true
            && other.is_none()
            && let Some(preview) = q["options"].as_array().and_then(|os| {
                os.iter()
                    .find(|o| o["label"].as_str() == Some(value.as_str()))
                    .and_then(|o| o["preview"].as_str())
            })
        {
            notes.insert(text.to_string(), json!({"preview": preview}));
        }
        said.insert(text.to_string(), Value::String(value));
    }
    input["answers"] = Value::Object(said);
    if !notes.is_empty() {
        input["annotations"] = Value::Object(notes);
    }
    input
}

fn todos(input: &Value) -> Vec<TodoItem> {
    input["todos"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|t| TodoItem {
                    text: s(&t["content"]).unwrap_or_default(),
                    state: match t["status"].as_str() {
                        Some("completed") => TodoState::Done,
                        Some("in_progress") => TodoState::Active,
                        _ => TodoState::Pending,
                    },
                })
                .collect()
        })
        .unwrap_or_default()
}

/// A tool result's text: the string, or the `text` items of an array joined by newlines.
fn result_text(content: &Value) -> String {
    match content {
        Value::String(t) => t.clone(),
        Value::Array(items) => items
            .iter()
            .filter_map(|i| i["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

/// The tool Claude asks to leave plan mode with (its input: `plan`, `planFilePath`).
const PLAN_TOOL: &str = "ExitPlanMode";

/// `~/x` with your home folder for `~` (Claude names plan files so).
fn expand_home(path: &str) -> std::path::PathBuf {
    match (path.strip_prefix("~/"), fuxx_base::paths::home()) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => std::path::PathBuf::from(path),
    }
}

/// The "always" button's whole label for a permission suggestion: Write and Edit offer a mode
/// for the whole session (Ruling 10), Bash a rule for that command.
fn describe_suggestion(sug: &Value) -> String {
    match sug["type"].as_str() {
        Some("setMode") => match sug["mode"].as_str() {
            Some("acceptEdits") => "Allow all edits this session".to_string(),
            Some(m) => format!("Switch to {m} mode this session"),
            None => "Always allow".to_string(),
        },
        Some("addRules") => {
            let rules: Vec<String> = sug["rules"]
                .as_array()
                .map(|r| {
                    r.iter()
                        .map(|r| {
                            let tool = r["toolName"].as_str().unwrap_or("");
                            match r["ruleContent"].as_str() {
                                // Chore 25: a Bash rule reads as the command it allows, a
                                // prefix rule's ":*" as " *" ("git commit *").
                                Some(c) if tool == "Bash" => match c.strip_suffix(":*") {
                                    Some(prefix) => format!("{prefix} *"),
                                    None => c.to_string(),
                                },
                                Some(c) => format!("{tool}({c})"),
                                None => tool.to_string(),
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();
            if rules.is_empty() {
                "Always allow".to_string()
            } else {
                format!("Always allow {}", rules.join(", "))
            }
        }
        Some(_) | None => "Always allow".to_string(),
    }
}

/// Context windows learned from finished turns, by model, for every tab: a tab's first turn on a
/// model another tab already ran is live from its first call.
static WINDOWS: std::sync::LazyLock<std::sync::Mutex<HashMap<String, u64>>> =
    std::sync::LazyLock::new(Default::default);

/// The context window a `result` event reports: the session model's (`model`, from init), else
/// the largest one reported.
fn result_window(result: &Value, model: Option<&str>) -> Option<u64> {
    let usage = result["modelUsage"].as_object()?;
    model
        .and_then(|m| usage.get(m))
        .and_then(|m| m["contextWindow"].as_u64())
        .or_else(|| {
            usage
                .values()
                .filter_map(|m| m["contextWindow"].as_u64())
                .max()
        })
        .filter(|w| *w > 0)
}

/// The tokens a model call read: its input, cached and newly cached.
fn tokens_in(usage: &Value) -> u64 {
    [
        "input_tokens",
        "cache_read_input_tokens",
        "cache_creation_input_tokens",
    ]
    .iter()
    .map(|k| usage[*k].as_u64().unwrap_or(0))
    .sum()
}

/// `used` as a whole percent of `window`, at most 100.
fn share(used: u64, window: u64) -> u8 {
    (used * 100 / window).min(100) as u8
}

/// The share of the context window the last model call used, from a `result` event.
fn context_pct(result: &Value, model: Option<&str>) -> Option<u8> {
    let window = result_window(result, model)?;
    let last = result["usage"]["iterations"].as_array()?.last()?;
    Some(share(tokens_in(last), window))
}

/// `name: N% used · resets Nov 17 at 8:09pm (UTC)` as a limit with the percent left
/// (the `· resets …` part may be missing); any other line stays text.
fn usage_line(line: &str) -> UsageLimit {
    let read = || {
        let (name, rest) = line.split_once(": ")?;
        let (used, rest) = rest.split_once("% used")?;
        let used: u8 = used.trim().parse().ok().filter(|u| *u <= 100)?;
        let resets = match rest.trim().strip_prefix("· resets ") {
            Some(when) => Some(Reset::Words(strip_zone(when.trim()).to_string())),
            None if rest.trim().is_empty() => None,
            None => return None,
        };
        Some(UsageLimit::Read {
            name: name.to_string(),
            left_pct: 100 - used,
            resets,
        })
    };
    read().unwrap_or_else(|| UsageLimit::Text(line.to_string()))
}

/// `Nov 17 at 8:09pm (UTC)` without its trailing zone.
fn strip_zone(when: &str) -> &str {
    match when.rsplit_once(" (") {
        Some((time, zone)) if zone.ends_with(')') => time,
        _ => when,
    }
}

/// A `rate_limit_event`'s limit as `/usage` names it (any other type keeps its raw name).
fn limit_name(kind: &str) -> String {
    match kind {
        "five_hour" => "Current session",
        "seven_day" => "Current week (all models)",
        other => other,
    }
    .to_string()
}

fn rate_limit(v: &Value) -> Vec<Event> {
    let info = &v["rate_limit_info"];
    let Some(kind) = info["rateLimitType"].as_str() else {
        return Vec::new();
    };
    let Some(mut first) = window_limit(kind, info) else {
        return Vec::new();
    };
    // An ordinary ("allowed") line says its own window's use only in `unifiedWindows` (the
    // review's finding 1): take it, and its reset, from there.
    if let Some(own) = info["unifiedWindows"]
        .get(kind)
        .and_then(|w| window_limit(kind, w))
    {
        first.used_pct = first.used_pct.or(own.used_pct);
        first.resets_at = first.resets_at.or(own.resets_at);
    }
    // M11ap: the other windows the line carries (`unifiedWindows`), each with its own status,
    // use and reset: Claude's usage, live while it works.
    let others = info["unifiedWindows"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(name, _)| name.as_str() != kind)
        .filter_map(|(name, w)| window_limit(name, w));
    std::iter::once(first)
        .chain(others)
        .map(Event::RateLimit)
        .collect()
}

/// One rate-limit window (`five_hour`, `seven_day`, …): its status, reset and use.
fn window_limit(kind: &str, w: &Value) -> Option<RateLimit> {
    let state = match w["status"].as_str() {
        Some("allowed") => LimitState::Fine,
        Some("allowed_warning") => LimitState::Close,
        Some("rejected") => LimitState::Reached,
        _ => return None,
    };
    Some(RateLimit {
        limit: limit_name(kind),
        state,
        resets_at: w["resetsAt"].as_i64(),
        used_pct: w["utilization"]
            .as_f64()
            .map(|u| (u * 100.0).round().clamp(0.0, 100.0) as u8),
    })
}

/// A message's `content`: the text as it is, or with images a block each, then the text block
/// (none when there is no text: the API refuses an empty one).
fn content(text: &str, images: &[Picture]) -> Value {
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
fn user_line(text: &str, images: &[Picture], id: Option<&str>) -> String {
    let mut line = json!({"type": "user",
        "message": {"role": "user", "content": content(text, images)}});
    if let Some(id) = id {
        line["uuid"] = json!(id);
    }
    line.to_string()
}

fn control_response(request_id: &str, response: Value) -> String {
    json!({"type": "control_response",
        "response": {"subtype": "success", "request_id": request_id, "response": response}})
    .to_string()
}

impl ClaudeTranslator {
    /// `/clear` or `/compact` written by fuxx, under an id of its own (kept to know its echo).
    fn own_line(&mut self, text: &'static str) -> String {
        let id = new_uuid();
        self.own.push((id.clone(), text));
        user_line(text, &[], id.as_deref())
    }

    /// Whether replayed line `v` echoes one of fuxx's own (by its id or its words): then it is forgotten.
    fn own_echo(&mut self, v: &Value) -> bool {
        let id = s(&v["uuid"]);
        let words = said_text(&v["message"]["content"]);
        let at = self.own.iter().position(|(own, text)| {
            (id.is_some() && *own == id) || words.as_deref() == Some(*text)
        });
        at.map(|i| self.own.remove(i)).is_some()
    }

    /// The next request id for a live change.
    fn set_id(&mut self) -> String {
        self.sets += 1;
        format!("fuxx-set-{}", self.sets)
    }

    /// A live change's request under `id`, kept as `asked` until its answer.
    fn ask(&mut self, id: String, request: Value, asked: Asked) -> String {
        let line =
            json!({"type": "control_request", "request_id": id, "request": request}).to_string();
        self.asked.insert(id, asked);
        line
    }

    /// The answer to a live change fuxx asked (any other control response is not one).
    fn answered(&mut self, v: &Value) -> Vec<Event> {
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
    fn rewound(&mut self, v: &Value) -> Vec<Event> {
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
    fn known_window(&self) -> Option<u64> {
        match &self.model {
            Some(m) => WINDOWS.lock().ok()?.get(m).copied(),
            None => self.window,
        }
    }

    /// A step's parent: the tool call it names, or the lane that call resumed (the lanes chore).
    fn parent_of(&self, v: &Value) -> Option<String> {
        s(&v["parent_tool_use_id"]).map(|p| self.aliases.get(&p).cloned().unwrap_or(p))
    }

    /// The lane SendMessage's `to` names: its agent id (the task's), else its name.
    fn lane_named(&self, to: &str) -> Option<String> {
        self.lanes.get(to).or_else(|| self.names.get(to)).cloned()
    }

    fn assistant(&mut self, v: &Value) -> Vec<Event> {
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
                        out.push(Event::Todo(todos(input)));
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
                        let (planned, call) = activity::call_started(&name, input);
                        self.calls.insert(id.clone(), call);
                        out.push(Event::ToolStarted {
                            id: id.clone(),
                            summary: tool_summary(&name, input),
                            detail: tool_detail(&name, input),
                            writes: tool_writes(&name, input),
                            texts: tool_texts(&name, input),
                            parent: parent.clone(),
                            name,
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

    fn user(&mut self, v: &Value) -> Vec<Event> {
        let Some(items) = v["message"]["content"].as_array() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for i in items.iter().filter(|i| i["type"] == "tool_result") {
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
            out.push(Event::ToolFinished {
                id: id.clone(),
                ok,
                summary: short(&text, 60),
                output: (!text.is_empty()).then_some(text),
            });
            out.extend(shell);
            if let Some(activity) = done {
                out.push(Event::Activity { id, activity });
            }
        }
        out
    }

    /// The compaction line from a status (M11ay Task 0, Claude Code 2.1.337): `compacting` starts it, a
    /// `compact_result` ends it (`success`: done; else failed with the result).
    fn compaction(&mut self, v: &Value) -> Option<Event> {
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

    fn system(&mut self, v: &Value) -> Vec<Event> {
        match v["subtype"].as_str() {
            Some("init") => {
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
            Some("task_started") if v["task_type"] == "local_agent" => {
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
            Some("task_progress") => match s(&v["task_id"]).and_then(|t| self.lanes.get(&t)) {
                Some(lane) => vec![Event::SubagentProgress {
                    id: lane.clone(),
                    tokens: v["usage"]["total_tokens"].as_u64(),
                    tools: v["usage"]["tool_uses"].as_u64().map(|n| n as u32),
                    last_tool: s(&v["last_tool_name"]),
                }],
                None => Vec::new(),
            },
            // Chore 16: a background shell, held until its call's result names its file.
            Some("task_started") if self.shells.started(v) => Vec::new(),
            Some("task_notification") => match s(&v["task_id"]).and_then(|t| self.lanes.get(&t)) {
                Some(lane) => {
                    self.foreground.remove(lane);
                    let end = match v["status"].as_str() {
                        Some("failed") => {
                            LaneEnd::Failed(s(&v["summary"]).unwrap_or_else(|| "It failed".into()))
                        }
                        Some("killed") | Some("stopped") => LaneEnd::Stopped,
                        _ => LaneEnd::Done,
                    };
                    vec![Event::SubagentEnded {
                        id: lane.clone(),
                        end,
                    }]
                }
                None => self.shells.ended(v),
            },
            Some("permission_denied") => s(&v["message"])
                .or_else(|| s(&v["tool_name"]).map(|t| format!("{t} was denied")))
                .map(Event::Notice)
                .into_iter()
                .collect(),
            Some("hook_response") => match v["exit_code"].as_i64() {
                Some(code) if code != 0 => {
                    let name = v["hook_name"].as_str().unwrap_or("hook");
                    let why = [&v["stderr"], &v["output"]]
                        .iter()
                        .filter_map(|f| f.as_str())
                        .find(|t| !t.trim().is_empty())
                        .map(|t| short(t, 120))
                        .unwrap_or_else(|| format!("exit {code}"));
                    vec![Event::Notice(format!("{name}: {why}"))]
                }
                _ => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    fn stream_event(&self, v: &Value) -> Vec<Event> {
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

    fn result(&mut self, v: &Value) -> Vec<Event> {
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
            if let (Some(model), Ok(mut known)) = (&self.model, WINDOWS.lock()) {
                known.insert(model.clone(), window);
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
    fn withdrawn(&mut self, v: &Value) -> Vec<Event> {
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

    fn permission(&mut self, v: &Value) -> Vec<Event> {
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
        let what = command
            .or_else(|| s(&req["description"]))
            .unwrap_or_else(|| tool_summary(name, &input));
        let event = Event::Permission {
            id: id.clone(),
            tool: s(&req["display_name"]).unwrap_or_else(|| name.to_string()),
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

impl Translator for ClaudeTranslator {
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
                Some(task) => vec![
                    json!({"type": "control_request", "request_id": format!("fuxx-stop-{task}"),
                    "request": {"subtype": "stop_task", "task_id": task}})
                    .to_string(),
                ],
                None => Vec::new(),
            },
            // A background shell (chore 16): the same `stop_task`, by its task id.
            Action::StopShell { id } => vec![
                json!({"type": "control_request", "request_id": shells::stop_request(id),
                "request": {"subtype": "stop_task", "task_id": id}})
                .to_string(),
            ],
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
            Action::RewindFiles { message, dry_run } => {
                self.sets += 1;
                let rid = format!("fuxx-rewind-{}", self.sets);
                let mut request = json!({"subtype": "rewind_files", "user_message_id": message});
                if *dry_run {
                    request["dry_run"] = json!(true);
                }
                self.rewinds
                    .insert(rid.clone(), (message.clone(), *dry_run));
                vec![
                    json!({"type": "control_request", "request_id": rid, "request": request})
                        .to_string(),
                ]
            }
            Action::CancelQueued { id } => {
                self.sets += 1;
                let rid = format!("fuxx-cancel-{}", self.sets);
                self.cancels.insert(rid.clone(), id.clone());
                vec![
                    json!({"type": "control_request", "request_id": rid,
                    "request": {"subtype": "cancel_async_message", "message_uuid": id}})
                    .to_string(),
                ]
            }
            // Its usage is its probe's (`usage_probe`).
            Action::ReadLimits => Vec::new(),
            Action::Interrupt => vec![
                json!({"type": "control_request", "request_id": "fuxx-stop",
                "request": {"subtype": "interrupt"}})
                .to_string(),
            ],
            Action::Allow { id } | Action::AlwaysAllow { id } => {
                let Some((input, suggestions, _)) = self.pending.remove(id) else {
                    return Vec::new();
                };
                let mut response = json!({"behavior": "allow", "updatedInput": input});
                if matches!(action, Action::AlwaysAllow { .. }) {
                    response["updatedPermissions"] = suggestions;
                }
                vec![control_response(id, response)]
            }
            // Chore 26: the allow carries the session's new mode, as Claude Code's own plan
            // approval does (`updatedPermissions`, destination session).
            Action::AllowInto { id, mode } => {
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
            // The SDK's `applyFlagSettings`; its answer has no body, so `get_settings`, asked
            // right after it, reads the effort back (Task 0).
            Action::SetEffort { effort } => {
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
                    Asked::ReadEffort(effort.clone()),
                );
                vec![apply, read]
            }
            Action::Answer { id, answers } => match self.asks.remove(id) {
                Some((rid, input)) => vec![control_response(
                    &rid,
                    json!({"behavior": "allow", "updatedInput": answered_input(input, answers)}),
                )],
                None => Vec::new(),
            },
            // Skipping a question (batch 3, chore 8).
            Action::Deny { id, reason } if self.asks.contains_key(id) => {
                let Some((rid, _)) = self.asks.remove(id) else {
                    return Vec::new();
                };
                let message = reason.as_deref().unwrap_or(SKIPPED);
                vec![control_response(
                    &rid,
                    json!({"behavior": "deny", "message": message}),
                )]
            }
            Action::Deny { id, reason } => {
                let Some((_, _, call)) = self.pending.remove(id) else {
                    return Vec::new();
                };
                self.denied.extend(call);
                let message = activity::deny_message(reason.as_deref());
                vec![control_response(
                    id,
                    json!({"behavior": "deny", "message": message}),
                )]
            }
        }
    }
}

#[cfg(test)]
#[path = "claude_tests.rs"]
mod tests;

/// Batch 3, chore 2 (Rewind and Fork, the provider core): message ids, the forked resume, the
/// branch point from the transcript, file checkpoints and their rewind (Claude Code 2.1.330's
/// `--help` and its binary's strings; no model called).
#[cfg(test)]
mod branch_tests {
    use super::*;
    use serde_json::{Value, json};

    fn start(resume: Option<&str>, new_id: Option<&str>, branch: Option<Branch>) -> Start {
        Start {
            env: Vec::new(),
            cwd: PathBuf::from("/tmp/fx"),
            resume: resume.map(String::from),
            new_id: new_id.map(String::from),
            mode: None,
            model: None,
            effort: None,
            extra_args: Vec::new(),
            branch,
        }
    }

    const S: &str = "6a1c234d-7469-40ef-b093-c74ad8006c28";
    const N: &str = "11111111-2222-4333-8444-555555555555";
    const P: &str = "c6775dd7-1a5a-4e4a-975c-aab3efe12bf8";
    const U: &str = "9ae3b190-4bf7-404f-ac4d-4678b6fd9c06";

    #[test]
    fn claude_can_rewind_fork_and_undo_files() {
        assert_eq!(
            CLAUDE.branching(),
            Branching {
                rewind: true,
                fork: true,
                files: true
            }
        );
        let id = CLAUDE.fresh_message_id().expect("Claude takes fuxx's ids");
        assert!(uuid_shaped(&id), "{id}");
    }

    #[test]
    fn a_send_carries_its_message_id_and_the_echo_names_it() {
        let mut t = CLAUDE.translator();
        let out = t.encode(&Action::Send {
            text: "hi".into(),
            images: Vec::new(),
            id: Some(U.into()),
            files: Vec::new(),
        });
        let v: Value = serde_json::from_str(&out[0]).unwrap();
        assert_eq!(
            v,
            json!({"type":"user","uuid":U,"message":{"role":"user","content":"hi"}})
        );
        // No id: the line as before.
        let out = t.encode(&Action::Send {
            text: "hi".into(),
            images: Vec::new(),
            id: None,
            files: Vec::new(),
        });
        let v: Value = serde_json::from_str(&out[0]).unwrap();
        assert!(v.get("uuid").is_none(), "{v}");
        let echo = json!({"type":"user","isReplay":true,"uuid":U,
            "message":{"role":"user","content":"hi"},"session_id":"s"})
        .to_string();
        assert_eq!(
            CLAUDE.translator().decode(&echo),
            [Event::Taken { id: Some(U.into()) }]
        );
    }

    #[test]
    fn history_keeps_each_messages_id() {
        let past = transcript_events(include_str!("fixtures/claude-transcript.jsonl"));
        let yours: Vec<(String, Option<String>)> = past
            .into_iter()
            .filter_map(|p| match p {
                Past::You { text, id } => Some((text, id)),
                Past::Relay { .. } | Past::Event(_) => None,
            })
            .collect();
        assert_eq!(yours[0], ("Say hello in one word".into(), Some(U.into())));
        assert_eq!(
            yours[1].1.as_deref(),
            Some("4d02f791-3abf-497c-b3fe-3503c2c8f4b2")
        );
    }

    /// Rewind and Fork both start a forked session (the old transcript untouched, so Undo
    /// Rewind can go back to it): resume S at the cut message's parent, under fuxx's new id.
    #[test]
    fn a_branch_resumes_at_its_point_and_forks_under_the_new_id() {
        let from = |at: Option<&str>| Branch {
            from: S.into(),
            at: at.map(String::from),
        };
        let argv = CLAUDE.argv(&start(Some(S), Some(N), Some(from(Some(P)))));
        let tail: Vec<&str> = argv.iter().map(String::as_str).collect();
        let at = |flag: &str| tail.iter().position(|a| *a == flag);
        let after = |flag: &str| at(flag).map(|i| tail[i + 1]);
        assert_eq!(after("--resume"), Some(S));
        assert_eq!(after("--resume-session-at"), Some(P));
        assert!(at("--fork-session").is_some(), "{tail:?}");
        assert_eq!(after("--session-id"), Some(N));
        assert_eq!(
            tail.iter().filter(|a| **a == "--resume").count(),
            1,
            "one resume: {tail:?}"
        );
        // The first message cut: nothing to keep, a fresh conversation under N.
        let argv = CLAUDE.argv(&start(Some(S), Some(N), Some(from(None))));
        assert!(
            !argv
                .iter()
                .any(|a| a == "--resume" || a == "--fork-session")
        );
        let i = argv.iter().position(|a| a == "--session-id").unwrap();
        assert_eq!(argv[i + 1], N);
        // A preset's own branch flags are fuxx's: dropped.
        let mut s = start(Some(S), None, None);
        s.extra_args = [
            "--fork-session",
            "--resume-session-at",
            "x",
            "--rewind-files",
            "y",
        ]
        .map(String::from)
        .to_vec();
        let argv = CLAUDE.argv(&s);
        for flag in ["--fork-session", "--resume-session-at", "--rewind-files"] {
            assert!(!argv.iter().any(|a| a == flag), "{flag}: {argv:?}");
        }
    }

    fn write_transcript(home: &Path, cwd: &Path, id: &str, text: &str) {
        let at = transcript_path(home, &std::fs::canonicalize(cwd).unwrap(), id);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, text).unwrap();
    }

    /// A tab on an added account (M11aw) reads its transcript from the account's folder, and its
    /// one-off rewind runs on that account, not on your own login.
    #[test]
    fn an_accounts_tab_reads_and_rewinds_on_its_account() {
        let home = fuxx_base::test_temp::dir("fuxx-claude-account-own");
        let account = fuxx_base::test_temp::dir("fuxx-claude-account-folder");
        for dir in [&home, &account] {
            let _ = std::fs::remove_dir_all(dir);
        }
        let cwd = home.join("code/my-app");
        std::fs::create_dir_all(&cwd).unwrap();
        let text = include_str!("fixtures/claude-transcript.jsonl");
        write_transcript(&account, &cwd, S, text);
        let dir = account.join(".claude").display().to_string();
        let mut s = start(Some(S), None, None);
        s.cwd = cwd;
        assert!(history_in(&home, &s).is_empty(), "your own login has none");
        s.env = vec![("CLAUDE_CONFIG_DIR".into(), dir.clone())];
        assert!(!history_in(&home, &s).is_empty());
        let probe = CLAUDE.rewind_files_probe(&s, U).unwrap();
        assert!(probe.env.contains(&("CLAUDE_CONFIG_DIR".into(), dir)));
        let _ = [home, account].map(std::fs::remove_dir_all);
    }

    /// The point to resume at is the cut message's `parentUuid` (any chain entry); the first
    /// message has none. Read off the UI thread, from the transcript `history` reads.
    #[test]
    fn the_branch_point_is_the_messages_parent_in_the_transcript() {
        let home = fuxx_base::test_temp::dir("fuxx-claude-branch-point");
        let _ = std::fs::remove_dir_all(&home);
        let cwd = home.join("code/my-app");
        std::fs::create_dir_all(&cwd).unwrap();
        let lines = [
            json!({"type":"user","uuid":"a","parentUuid":null,
                "message":{"role":"user","content":"first"}}),
            json!({"type":"assistant","uuid":"b","parentUuid":"a",
                "message":{"id":"m","role":"assistant","content":[{"type":"text","text":"ok"}]}}),
            json!({"type":"system","uuid":"c","parentUuid":"b","subtype":"x"}),
            json!({"type":"user","uuid":"d","parentUuid":"c",
                "message":{"role":"user","content":"second"}}),
        ]
        .map(|v| v.to_string())
        .join("\n");
        write_transcript(&home, &cwd, S, &lines);
        let mut s = start(Some(S), None, None);
        s.cwd = cwd.clone();
        assert_eq!(
            CLAUDE.branch_point(&home, &s, "d"),
            Ok(BranchPoint {
                message: "d".into(),
                parent: Some("c".into())
            })
        );
        assert_eq!(
            CLAUDE.branch_point(&home, &s, "a"),
            Ok(BranchPoint {
                message: "a".into(),
                parent: None
            })
        );
        // Not a message of yours, or not there at all: said.
        assert!(CLAUDE.branch_point(&home, &s, "b").is_err());
        assert!(CLAUDE.branch_point(&home, &s, "zz").is_err());
        // No conversation, or not a session id: nothing read.
        assert!(
            CLAUDE
                .branch_point(&home, &start(None, None, None), "d")
                .is_err()
        );
        let mut odd = s.clone();
        odd.resume = Some("../x".into());
        assert!(CLAUDE.branch_point(&home, &odd, "d").is_err());
        let _ = std::fs::remove_dir_all(&home);
    }

    /// Claude keeps file checkpoints in stream-json only with this set (its binary:
    /// `CLAUDE_CODE_ENABLE_SDK_FILE_CHECKPOINTING`, vetoed by `…_DISABLE_FILE_CHECKPOINTING`);
    /// the suggestion variable joins it while suggestions are on.
    #[test]
    fn claude_runs_with_file_checkpoints_on() {
        let on = (
            "CLAUDE_CODE_ENABLE_SDK_FILE_CHECKPOINTING".to_string(),
            "true".to_string(),
        );
        let suggest = (
            "CLAUDE_CODE_ENABLE_PROMPT_SUGGESTION".to_string(),
            "1".to_string(),
        );
        assert_eq!(CLAUDE.process_env(false), std::slice::from_ref(&on));
        assert_eq!(CLAUDE.process_env(true), [on, suggest]);
    }

    /// Batch 3, wave 3: × on a message Claude hasn't read asks it to drop it from its queue
    /// (`cancel_async_message`, Claude Code 2.1.330); its answer says whether it went.
    #[test]
    fn cancelling_a_queued_message_asks_claude_and_its_answer_decodes() {
        let mut t = CLAUDE.translator();
        let out = t.encode(&Action::CancelQueued { id: U.into() });
        let v: Value = serde_json::from_str(&out[0]).unwrap();
        assert_eq!(v["type"], "control_request");
        assert_eq!(
            v["request"],
            json!({"subtype":"cancel_async_message","message_uuid":U})
        );
        let rid = v["request_id"].as_str().unwrap().to_string();
        assert!(rid.starts_with("fuxx-cancel-"), "{rid}");
        let gone = json!({"type":"control_response","response":{"subtype":"success",
            "request_id":rid,"response":{"cancelled":true,"message_uuid":U}}})
        .to_string();
        assert_eq!(
            t.decode(&gone),
            [Event::QueuedCancelled {
                id: U.into(),
                cancelled: true
            }]
        );
        assert!(t.decode(&gone).is_empty(), "answered once");
        // Already taken in: not cancelled. A refusal (an older Claude) is not either.
        let out = t.encode(&Action::CancelQueued { id: U.into() });
        let rid = serde_json::from_str::<Value>(&out[0]).unwrap()["request_id"]
            .as_str()
            .unwrap()
            .to_string();
        let taken = json!({"type":"control_response","response":{"subtype":"success",
            "request_id":rid,"response":{"cancelled":false}}})
        .to_string();
        assert_eq!(
            t.decode(&taken),
            [Event::QueuedCancelled {
                id: U.into(),
                cancelled: false
            }]
        );
        let out = t.encode(&Action::CancelQueued { id: U.into() });
        let rid = serde_json::from_str::<Value>(&out[0]).unwrap()["request_id"]
            .as_str()
            .unwrap()
            .to_string();
        let refused = json!({"type":"control_response","response":{"subtype":"error",
            "request_id":rid,"error":"Unsupported control request subtype"}})
        .to_string();
        assert_eq!(
            t.decode(&refused),
            [Event::QueuedCancelled {
                id: U.into(),
                cancelled: false
            }]
        );
    }

    #[test]
    fn rewind_files_asks_claude_and_its_answer_decodes() {
        let mut t = CLAUDE.translator();
        let out = t.encode(&Action::RewindFiles {
            message: U.into(),
            dry_run: true,
        });
        let v: Value = serde_json::from_str(&out[0]).unwrap();
        assert_eq!(v["type"], "control_request");
        assert_eq!(
            v["request"],
            json!({"subtype":"rewind_files","user_message_id":U,"dry_run":true})
        );
        let rid = v["request_id"].as_str().unwrap().to_string();
        assert!(rid.starts_with("fuxx-rewind-"), "{rid}");
        let answer = json!({"type":"control_response","response":{"subtype":"success",
            "request_id":rid,"response":{"canRewind":true,"filesChanged":["src/a.rs","b.md"],
            "insertions":3,"deletions":1}}})
        .to_string();
        assert_eq!(
            t.decode(&answer),
            [Event::FilesRewound {
                message: U.into(),
                dry_run: true,
                outcome: FileRewind {
                    can_rewind: true,
                    error: None,
                    files: vec!["src/a.rs".into(), "b.md".into()],
                    insertions: Some(3),
                    deletions: Some(1),
                },
            }]
        );
        // Asked again for real: refused by Claude (an error answer).
        let out = t.encode(&Action::RewindFiles {
            message: U.into(),
            dry_run: false,
        });
        let v: Value = serde_json::from_str(&out[0]).unwrap();
        assert!(
            v["request"].get("dry_run").is_none(),
            "only a dry run says so"
        );
        let rid = v["request_id"].as_str().unwrap().to_string();
        let refused = json!({"type":"control_response","response":{"subtype":"error",
            "request_id":rid,"error":"No file checkpoint for this message"}})
        .to_string();
        let ev = t.decode(&refused);
        assert!(
            matches!(&ev[..], [Event::FilesRewound { dry_run: false, outcome, .. }]
                if !outcome.can_rewind
                    && outcome.error.as_deref() == Some("No file checkpoint for this message")),
            "{ev:?}"
        );
        // Answered once: a repeat is nobody's.
        assert!(t.decode(&refused).is_empty());
    }

    /// The process isn't running: a one-off `--rewind-files` on the conversation (it needs no
    /// prompt and exits), with checkpoints on.
    #[test]
    fn the_one_off_rewind_needs_no_prompt() {
        let probe = CLAUDE
            .rewind_files_probe(&start(Some(S), None, None), U)
            .expect("Claude can");
        assert_eq!(
            probe.argv,
            ["claude", "-p", "--resume", S, "--rewind-files", U]
        );
        assert!(probe.stdin.is_empty());
        assert_eq!(probe.env, CLAUDE.process_env(false));
        assert!(
            CLAUDE
                .rewind_files_probe(&start(None, None, None), U)
                .is_none()
        );
        assert!(
            CLAUDE
                .rewind_files_probe(&start(Some("../x"), None, None), U)
                .is_none()
        );
        assert!(
            CLAUDE
                .rewind_files_probe(&start(Some(S), None, None), "-rm")
                .is_none(),
            "only an id"
        );
    }
}
