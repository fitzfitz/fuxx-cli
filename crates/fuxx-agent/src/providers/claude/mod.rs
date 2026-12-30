//! Claude Code's `--output-format stream-json` / `--input-format stream-json` wire format
//! (recorded fixtures: `fixtures/claude-*.jsonl`, Claude Code 2.1.323) to fuxx events and back.

use super::*;
use fuxx_acp::profiles::claude::TODO_TOOLS;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

mod activity;
pub(super) mod addresses;
mod history;
mod tools;
mod translate;
mod usage;
mod wire;

pub use history::*;
pub(crate) use tools::own_step;
use tools::*;
use translate::*;
pub(crate) use usage::forget as forget_learned;
use usage::*;
use wire::*;
#[cfg(test)]
mod fresh_tests;
mod helpers;
mod sessions;
mod shell_words;
mod shells;
mod tasks;
#[cfg(test)]
mod usage_tests;
mod worktree_lock;

pub struct Claude;
pub static CLAUDE: Claude = Claude;

static INFO: ProviderInfo = ProviderInfo {
    name: "claude",
    label: "Claude",
    badge: "CC",
    who: ("\u{2733}", "Claude"),
    badge_rgb: 0x7a4a2a,
    logo: Some(super::Logo::Claude),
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

/// The id the usage request carries, and its answer's `request_id`.
const USAGE_ID: &str = "fuxx-usage";

/// The `initialize` request line.
fn initialize_line() -> String {
    control_request(INIT_ID, json!({"subtype": "initialize", "hooks": null}))
}

/// Whether `line` is the answer to `initialize`.
fn is_initialize_answer(line: &str) -> bool {
    serde_json::from_str::<Value>(line).is_ok_and(|v| is_init_answer(&v))
}

fn is_init_answer(v: &Value) -> bool {
    answers(v, INIT_ID) && v["response"]["subtype"] == "success"
}

/// Whether `line` is the answer to the usage request (a refusal is one too: an older Claude Code doesn't know it).
fn is_usage_answer(line: &str) -> bool {
    serde_json::from_str::<Value>(line).is_ok_and(|v| answers(&v, USAGE_ID))
}

/// Whether `v` answers request `id`, either way.
fn answers(v: &Value, id: &str) -> bool {
    v["type"] == "control_response" && v["response"]["request_id"] == id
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
        // Beside a `--mcp-config` of yours: Claude reads every one it is given.
        if let Some(Tools::File(path)) = &start.tools {
            a.extend(["--mcp-config".to_string(), path.display().to_string()]);
        }
        a.extend(pass_through(&start.extra_args, &owned));
        a
    }

    /// It gives a silent call 30 minutes (Claude Code 2.1.358).
    fn tool_wait(&self) -> Option<Duration> {
        Some(Duration::from_secs(25 * 60))
    }

    /// `--mcp-config`'s file; `timeout` (milliseconds) is the server's own limit for a call.
    fn tools_file(&self, server: &ToolServer) -> Option<String> {
        let env: serde_json::Map<String, Value> = server
            .env
            .iter()
            .map(|(name, value)| (name.clone(), Value::from(value.as_str())))
            .collect();
        let entry = serde_json::json!({
            "type": "stdio",
            "command": server.command,
            "args": server.args,
            "env": env,
            "timeout": server.call_limit.as_millis() as u64,
        });
        Some(serde_json::json!({"mcpServers": {&server.name: entry}}).to_string())
    }

    /// The stream-json process without a conversation, asked `initialize`: it answers in about
    /// half a second and leaves no transcript (Task 0).
    fn catalog_probes(&self) -> Vec<Probe> {
        let start = Start {
            tools: None,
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

    fn own_helper(&self, group: &[&str]) -> Option<&'static str> {
        helpers::own_helper(group)
    }

    fn worktree_lock(&self, reason: &str) -> Option<WorktreeLock> {
        worktree_lock::read(reason)
    }

    /// Its background shells on the native path: the same reader as its stream's (M11bj).
    fn shell_signals(&self) -> Option<Box<dyn ShellSignals>> {
        Some(Box::new(shells::Shells::native()))
    }

    /// The Task tools, always (M11bj: headless Claude 2.1.346 has no task list without them).
    /// File checkpoints, always: stream-json keeps none unless this is set (Claude Code
    /// 2.1.330's binary; `CLAUDE_CODE_DISABLE_FILE_CHECKPOINTING` still vetoes it), and Rewind's
    /// file undo needs them (batch 3, chore 2). With suggestions on, the variable without which
    /// it sent one rarely in recordings (Claude Code 2.1.330).
    fn process_env(&self, suggestions: bool) -> Vec<(String, String)> {
        let mut env = vec![
            (CHECKPOINTS.0.into(), CHECKPOINTS.1.into()),
            (TODO_TOOLS.0.into(), TODO_TOOLS.1.into()),
        ];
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
    /// `get_usage` (Claude Code's own request, $0, no turn): the plan's usage as data. `/usage`'s sentences are not read:
    /// their words change between versions (2.1.358 put `37m of 5h` in them). `--no-session-persistence` keeps it from
    /// leaving a transcript behind; `skip_behaviors` leaves out what explains the usage (slow to work out, not shown).
    fn usage_probe(&self) -> Option<Probe> {
        Some(Probe {
            argv: [
                "claude",
                "-p",
                "--input-format",
                "stream-json",
                "--output-format",
                "stream-json",
                "--verbose",
                "--no-session-persistence",
            ]
            .map(String::from)
            .to_vec(),
            stdin: vec![control_request(
                USAGE_ID,
                json!({"subtype": "get_usage", "skip_behaviors": true}),
            )],
            until: Some(is_usage_answer),
            env: Vec::new(),
        })
    }

    /// The answer's `rate_limits.limits`, as one nameless group in Claude's order.
    fn read_usage(&self, output: &str) -> Result<Vec<UsageGroup>, String> {
        let answer = output
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .find(|v| answers(v, USAGE_ID));
        let rows = answer
            .as_ref()
            .and_then(|v| v["response"]["response"]["rate_limits"]["limits"].as_array())
            .ok_or_else(|| "Couldn't read usage".to_string())?;
        Ok(vec![UsageGroup {
            name: String::new(),
            about: None,
            limits: rows.iter().filter_map(usage_row).collect(),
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

    /// Its ids are aliases (`opus` stays while its name goes from "Opus 5" to "Opus 5.5"): the name is the model.
    fn model_key(&self, model: &ModelChoice) -> Option<crate::model_news::ModelKey> {
        (!self.stands_for_default(&model.id)).then(|| crate::model_news::ModelKey {
            key: model.label.clone(),
            service: None,
        })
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
    /// Its task list as the resumed session's transcript left it (M11bj).
    fn resume_state(&self, start: &Start) -> Option<Carry> {
        let text = transcript_text(&here_home()?, start)?;
        Some(history::resume_state_of(&text))
    }

    fn history(&self, start: &Start) -> Vec<Past> {
        match here_home() {
            Some(home) => history_in(&home, start),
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

#[cfg(test)]
mod tests;

#[cfg(test)]
mod branch_tests;
