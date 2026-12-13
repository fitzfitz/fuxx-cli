//! Antigravity's (`agy`) `--output-format stream-json` / `--input-format stream-json` wire format
//! (recorded fixtures: `fixtures/agy-*.jsonl`, agy 1.5.7) to fuxx events and back.

use super::*;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet, VecDeque};
use std::ffi::OsStr;
use std::path::Path;

mod activity;

/// An RFC 3339 time (`2026-11-22T14:59:00Z`, `…+07:00`, fractions allowed) as unix seconds.
pub fn rfc3339_unix(text: &str) -> Option<i64> {
    let (date, rest) = text.split_once(['T', 't'])?;
    let mut d = date.split('-');
    let (year, month, day): (i64, i64, i64) = (
        d.next()?.parse().ok()?,
        d.next()?.parse().ok()?,
        d.next()?.parse().ok()?,
    );
    if d.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    // The time ends at the zone: `Z`, or a sign and `HH:MM`.
    let zone_at = rest.find(['Z', 'z', '+', '-'])?;
    let (time, zone) = rest.split_at(zone_at);
    let offset = match zone {
        "Z" | "z" => 0,
        _ => {
            let sign = if zone.starts_with('-') { -1 } else { 1 };
            let (h, m) = zone[1..].split_once(':')?;
            sign * (h.parse::<i64>().ok()? * 3600 + m.parse::<i64>().ok()? * 60)
        }
    };
    // Fractions of a second are dropped.
    let mut t = time.split('.').next()?.split(':');
    let (h, m, s): (i64, i64, i64) = (
        t.next()?.parse().ok()?,
        t.next()?.parse().ok()?,
        t.next()?.parse().ok()?,
    );
    if t.next().is_some() || h > 23 || m > 59 || s > 60 {
        return None;
    }
    // Days since 1970-01-01 (the proleptic Gregorian calendar).
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + h * 3600 + m * 60 + s - offset)
}

const UNREADABLE_USAGE: &str = "Couldn't read usage";

/// A bucket as a limit: with no fraction left it is only its name (never a made-up number).
fn usage_bucket(b: &Value) -> UsageLimit {
    // M11ap: shown beside "N% used", so "… Remaining" would contradict it.
    let name = s(&b["name"]).unwrap_or_default();
    let name = name
        .strip_suffix(" Remaining")
        .map_or(name.clone(), String::from);
    match b["remaining_fraction"].as_f64() {
        Some(f) => UsageLimit::Read {
            name,
            left_pct: (f * 100.0).round().clamp(0.0, 100.0) as u8,
            resets: b["reset_time"]
                .as_str()
                .and_then(rfc3339_unix)
                .map(Reset::At),
        },
        None => UsageLimit::Text(name),
    }
}

/// The id agy's main transcript is followed by (`Event::Follow` with `main`): its questions
/// are only there (stdout shows an `ask_question` step as a bare `step_type: "unknown"`).
pub const MAIN_FOLLOW: &str = "agy-main";

/// The mode agy runs in when it refuses the one asked ("continuing in the default mode"
/// names none): Accept edits, the closest of the modes fuxx offers to agy's own default (its
/// `init` says `request-review`: it edits, and asks before anything riskier).
const DEFAULT_RUNNING: &str = "accept-edits";

/// Where agy keeps its data: `$ANTIGRAVITY_GEMINI_DIR` (`env`), else `~/.gemini`.
pub fn gemini_dir(env: Option<&OsStr>, home: Option<&OsStr>) -> Option<PathBuf> {
    match env.filter(|e| !e.is_empty()) {
        Some(dir) => Some(PathBuf::from(dir)),
        None => home
            .filter(|h| !h.is_empty())
            .map(|h| Path::new(h).join(".gemini")),
    }
}

/// Conversation `conversation`'s main transcript under agy's data folder: the same layout as a
/// subagent's `log_uri`.
pub fn transcript_path(gemini_dir: &Path, conversation: &str) -> PathBuf {
    gemini_dir
        .join("antigravity-cli/brain")
        .join(conversation)
        .join(".system_generated/logs/transcript.jsonl")
}

/// This process's agy data folder (agy inherits fuxx's environment). Tests and scenes never
/// read your own: a scrubbed home (`/Users/me`, as the fixtures' paths) stands in.
fn here_gemini_dir() -> Option<PathBuf> {
    if cfg!(any(test, feature = "ui-shots")) {
        return gemini_dir(None, Some(OsStr::new("/Users/me")));
    }
    gemini_dir(
        std::env::var_os("ANTIGRAVITY_GEMINI_DIR").as_deref(),
        fuxx_base::paths::home().as_deref().map(Path::as_os_str),
    )
}

/// agy refusing a mode for this account ("--mode auto is not available … continuing in the
/// default mode"): the mode asked, and the one it runs in instead (one of agy's modes it
/// names after "continuing in", else `DEFAULT_RUNNING`). None for any other line.
pub fn mode_refusal(line: &str) -> Option<(String, String)> {
    let known = |w: &str| INFO.modes.iter().any(|m| m.id == w);
    let at = line.find("--mode")?;
    let rest = &line[at + "--mode".len()..];
    if !rest.contains("not available") {
        return None;
    }
    let asked: String = rest
        .trim_start_matches([' ', '=', '"', '\''])
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    if !known(&asked) {
        return None;
    }
    let running = line
        .split_once("continuing in")
        .and_then(|(_, after)| {
            after
                .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
                .find(|w| known(w) && *w != asked)
        })
        .unwrap_or(DEFAULT_RUNNING);
    Some((asked, running.to_string()))
}

/// An `ask_question` call's questions: `args.questions` is JSON text (`arg`); an entry with no
/// question is left out, and an option is a string or a `{label, description}` object.
fn read_questions(args: &Value) -> Vec<Question> {
    let list = arg(&args["questions"]);
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|q| {
            let text = s(&q["question"]).filter(|t| !t.trim().is_empty())?;
            let options = q["options"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|o| match o {
                    Value::String(label) => Some(QOption {
                        label: label.clone(),
                        description: String::new(),
                        preview: None,
                    }),
                    Value::Object(_) => Some(QOption {
                        label: s(&o["label"]).filter(|l| !l.trim().is_empty())?,
                        description: s(&o["description"]).unwrap_or_default(),
                        preview: None,
                    }),
                    _ => None,
                })
                .collect();
            Some(Question {
                header: String::new(),
                text,
                options,
                multi: q["is_multi_select"].as_bool().unwrap_or(false),
            })
        })
        .collect()
}

/// A tool result's answer lines (`A1: Vitest`, `A2: User Skipped`): whether there are any,
/// and whether one says you skipped.
fn answer_lines(content: &str) -> (bool, bool) {
    let answers: Vec<&str> = content
        .lines()
        .filter_map(|l| {
            let rest = l.strip_prefix('A')?;
            let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
            (digits > 0)
                .then(|| rest[digits..].strip_prefix(": "))
                .flatten()
        })
        .collect();
    let skipped = answers.iter().any(|a| a.trim() == "User Skipped");
    (!answers.is_empty(), skipped)
}

/// One `ask_question` call read from the main transcript: its step, its card's id and its
/// questions.
struct Ask {
    step: i64,
    id: String,
    questions: Vec<Question>,
}

pub struct Agy;
pub static AGY: Agy = Agy;

static INFO: ProviderInfo = ProviderInfo {
    name: "agy",
    label: "Antigravity",
    badge: "AG",
    who: ("A", "agy"),
    badge_rgb: 0x2d4f8a,
    logo: Some(super::Logo::Antigravity),
    // The recordings show no way to stop a turn on stdin.
    interrupts: false,
    modes: &[
        ModeChoice {
            id: "accept-edits",
            label: "Accept edits",
            about: "Edits files without asking; asks before anything riskier",
        },
        ModeChoice {
            id: "auto",
            label: "Auto",
            about: "Runs without asking",
        },
        ModeChoice {
            id: "plan",
            label: "Plan",
            about: "Plans first and asks for approval before changing anything",
        },
    ],
    default_mode: Some("auto"),
};

/// Flags fuxx sets itself (or never passes), with whether each takes a value: an `extra_args`
/// entry naming one is dropped (with its value). agy's `-p` / `--print` / `--prompt` take the
/// prompt as their value (a bare `-p` swallows the next word, found in Task 0); `-c` is
/// `--continue`'s alias. `--dangerously-skip-permissions` is never passed: agy can't ask fuxx
/// before a tool, so its mode is the only guard.
const OWNED_FLAGS: &[(&str, bool)] = &[
    ("-p", true),
    ("--print", true),
    ("--prompt", true),
    ("--input-format", true),
    ("--output-format", true),
    ("--conversation", true),
    ("--continue", false),
    ("-c", false),
    ("--mode", true),
    ("--dangerously-skip-permissions", false),
];

/// The flag that names the conversation an `agy` works on.
const CONVERSATION_FLAGS: &[&str] = &["--conversation"];

impl Provider for Agy {
    fn info(&self) -> &'static ProviderInfo {
        &INFO
    }

    /// `agy -p= …` (an empty prompt: print mode, the turns from stdin), in `start.mode` if agy
    /// has it, else its default.
    fn argv(&self, start: &Start) -> Vec<String> {
        let mode = start
            .mode
            .as_deref()
            .filter(|m| INFO.modes.iter().any(|x| x.id == *m))
            .or(INFO.default_mode)
            .unwrap_or("auto");
        let mut a: Vec<String> = [
            "agy",
            "-p=",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--mode",
            mode,
        ]
        .map(String::from)
        .to_vec();
        if let Some(id) = &start.resume {
            a.extend(["--conversation".to_string(), id.clone()]);
        }
        // `--model <id as `agy models` lists it>` alone: an id with an effort plus a different
        // `--effort` is refused (Task 0), so a chosen model drops the preset's `--effort` too,
        // and `start.effort` (already in the id: `model_flags`) is not passed.
        let mut owned = OWNED_FLAGS.to_vec();
        if let Some(model) = &start.model {
            owned.extend([("--model", true), ("--effort", true)]);
            a.extend(["--model".to_string(), model.clone()]);
        }
        a.extend(pass_through(&start.extra_args, &owned));
        a
    }

    /// ✦ (M11aq): once, as text.
    fn message_probe(&self, prompt: &str) -> Option<Probe> {
        Some(Probe {
            argv: ["agy", "-p", prompt, "--output-format", "text"]
                .map(String::from)
                .to_vec(),
            stdin: Vec::new(),
            until: None,
            env: Vec::new(),
        })
    }

    /// `/usage` in print mode: about three seconds, no turn, no cost.
    fn usage_probe(&self) -> Option<Probe> {
        Some(Probe {
            argv: ["agy", "-p", "/usage", "--output-format", "json"]
                .map(String::from)
                .to_vec(),
            stdin: Vec::new(),
            until: None,
            env: Vec::new(),
        })
    }

    /// `command.data.groups[].buckets[]`: each bucket's `remaining_fraction` is the share left.
    fn read_usage(&self, output: &str) -> Result<Vec<UsageGroup>, String> {
        let v: Value = serde_json::from_str(output).map_err(|_| UNREADABLE_USAGE.to_string())?;
        let groups = v["command"]["data"]["groups"]
            .as_array()
            .ok_or_else(|| UNREADABLE_USAGE.to_string())?;
        Ok(groups
            .iter()
            .map(|g| UsageGroup {
                name: s(&g["name"]).unwrap_or_default(),
                about: s(&g["description"]),
                limits: g["buckets"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(usage_bucket)
                    .collect(),
            })
            .collect())
    }

    /// `agy models` (about a second), then `/help` in print mode (about three).
    fn catalog_probes(&self) -> Vec<Probe> {
        let probe = |argv: &[&str]| Probe {
            argv: argv.iter().map(|w| w.to_string()).collect(),
            stdin: Vec::new(),
            until: None,
            env: Vec::new(),
        };
        vec![
            probe(&["agy", "models"]),
            probe(&["agy", "-p", "/help", "--output-format", "json"]),
        ]
    }

    /// The models from `outputs[0]` (none is no catalog), the commands from `outputs[1]` (a
    /// failed `/help` leaves them out rather than the models).
    fn read_catalog(&self, outputs: &[String]) -> Result<Catalog, String> {
        let models = read_models(outputs.first().map_or("", String::as_str));
        let commands = outputs
            .get(1)
            .map(|o| read_commands(o))
            .transpose()
            .map(Option::unwrap_or_default);
        if models.is_empty() {
            return Err(commands
                .err()
                .unwrap_or_else(|| "agy lists no models".into()));
        }
        Ok(Catalog {
            models,
            commands: commands.unwrap_or_default(),
            ..Catalog::default()
        })
    }

    /// The effort's own id, alone (`--effort` is never passed: Task 0); a model with no such
    /// effort goes by its own id.
    fn model_flags(&self, model: &ModelChoice, effort: Option<&str>) -> (String, Option<String>) {
        let id = effort
            .and_then(|l| model.efforts.iter().find(|e| e.level == l))
            .and_then(|e| e.model_id.clone())
            .unwrap_or_else(|| model.id.clone());
        (id, None)
    }

    /// Every change restarts agy on the same `--conversation` with the new flags (Task 0: it
    /// carries on, and `--model` / `--mode` take); it has no live request on stdin.
    fn applies(&self, _change: ChangeKind) -> Applies {
        Applies::Restart
    }

    /// Headless agy can't rewind or fork (its TUI's `/rewind` only; batch 3, chore 2's research).
    fn edit_tip(&self) -> Option<&'static str> {
        Some(
            "Put this message back in the box (to rewind the chat, type /rewind in Open in \
             Classic View)",
        )
    }

    fn classic_argv(&self, conversation: &str) -> Vec<String> {
        ["agy", "--conversation", conversation]
            .map(String::from)
            .to_vec()
    }

    /// A native binary (`~/.local/bin/agy`): `ps` shows its arguments as given.
    fn program(&self) -> &'static str {
        "agy"
    }

    /// `--conversation <id>` or `--conversation=<id>`, the id a UUID (`uuid_shaped`), as agy's
    /// conversation ids are (`init.conversation_id`).
    fn conversation_in_args(&self, args: &str) -> Option<String> {
        conversation_after(args, CONVERSATION_FLAGS, uuid_shaped)
    }

    /// A conversation id is a UUID (`init.conversation_id`). (agy picks a new conversation's
    /// id itself: `fresh_conversation_id` stays None.)
    fn is_conversation_id(&self, id: &str) -> bool {
        uuid_shaped(id)
    }

    fn translator(&self) -> Box<dyn Translator> {
        Box::new(AgyTranslator {
            gemini_dir: here_gemini_dir(),
            ..AgyTranslator::default()
        })
    }

    /// Print mode skips `ask_question` ("User Skipped") and goes on: the question is read from
    /// the main transcript, and answered by a message (2026-11-24, tested: agy takes it).
    fn questions_by_message(&self) -> bool {
        true
    }

    fn question_note(&self) -> Option<&'static str> {
        Some(
            "agy's print mode skips questions, so it went on without one. Your picks go back as \
             a new message.",
        )
    }

    /// Given a conversation it doesn't have, agy warns `conversation "<id>" not found` on
    /// stderr, exits 0 if its input ends, and otherwise goes on in a new conversation with a
    /// new `init.conversation_id` (`fixtures/agy-bad-resume.jsonl`).
    fn unknown_conversation(&self, said: &str) -> bool {
        said.lines().any(|l| {
            let l = l.trim();
            l.contains("conversation \"") && l.ends_with("\" not found")
        })
    }
}

/// The effort levels agy builds into a model id, in the order a menu lists them.
const EFFORT_ORDER: &[&str] = &["low", "medium", "high", "xhigh", "max"];

/// `agy models`' stdout (`id<TAB>Name (Effort)` per line) as models: the lines of one name are
/// one model whose efforts carry their own ids. A trailing parenthesis that names no effort
/// stays in the name; a blank or malformed line is skipped.
fn read_models(text: &str) -> Vec<ModelChoice> {
    let mut models: Vec<ModelChoice> = Vec::new();
    for line in text.lines() {
        let Some((id, name)) = line.split_once('\t') else {
            continue;
        };
        let (id, name) = (id.trim(), name.trim());
        if id.is_empty() || name.is_empty() {
            continue;
        }
        let effort = name
            .strip_suffix(')')
            .and_then(|n| n.rsplit_once(" ("))
            .and_then(|(base, level)| {
                let level = level.to_lowercase();
                EFFORT_ORDER
                    .contains(&level.as_str())
                    .then(|| (base.trim().to_string(), level))
            });
        let (label, effort) = match effort {
            Some((base, level)) => (base, Some(level)),
            None => (name.to_string(), None),
        };
        let at = match models.iter().position(|m| m.label == label) {
            Some(at) => at,
            None => {
                // The id without its effort suffix names the model as a whole.
                let base = effort
                    .as_deref()
                    .and_then(|l| id.strip_suffix(&format!("-{l}")))
                    .unwrap_or(id);
                models.push(ModelChoice {
                    id: base.to_string(),
                    label,
                    resolves_to: None,
                    efforts: Vec::new(),
                });
                models.len() - 1
            }
        };
        if let Some(level) = effort {
            models[at].efforts.push(EffortChoice {
                level,
                model_id: Some(id.to_string()),
            });
        }
    }
    for m in &mut models {
        m.efforts.sort_by_key(|e| {
            EFFORT_ORDER
                .iter()
                .position(|l| *l == e.level)
                .unwrap_or(usize::MAX)
        });
    }
    models
}

/// `agy -p /help --output-format json`'s output as commands (`command.data.commands[]`).
fn read_commands(text: &str) -> Result<Vec<AgentCommand>, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("/help is not JSON: {e}"))?;
    let list = v["command"]["data"]["commands"]
        .as_array()
        .ok_or("/help lists no commands")?;
    Ok(list
        .iter()
        .filter_map(|c| {
            Some(AgentCommand {
                name: s(&c["name"])?,
                about: s(&c["description"]).unwrap_or_default(),
                kind: CommandKind::Command,
                aliases: c["aliases"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(s)
                    .collect(),
            })
        })
        .collect())
}

/// agy's events: `init` (the conversation id), `step_update` (one step of a turn, `ACTIVE`
/// while it runs and `DONE` at its end) and `result` (the turn's end).
#[derive(Default)]
struct AgyTranslator {
    /// Each reply's text so far, by its message id (`<conversation>:<step_index>`).
    said: HashMap<String, String>,
    /// The tool steps started and not finished.
    running: HashSet<String>,
    /// The agent activity chore: each tool call (a step's, or a lane's) between its start and
    /// its result.
    activities: HashMap<String, activity::Call>,
    /// The error rows of this turn (a `result` repeating one adds none).
    errors: Vec<String>,
    /// This conversation's id (a subagent reports to it).
    conversation: Option<String>,
    /// Subagents (M11ar) started and not yet reported, by lane id.
    unreported: HashSet<String>,
    /// Each lane's tool calls waiting for their result (a transcript's `GENERIC` line).
    calls: HashMap<String, Vec<String>>,
    /// agy's data folder (`gemini_dir`): where the main transcript is; None: not followed.
    gemini_dir: Option<PathBuf>,
    /// The conversation whose main transcript is followed (a new one, after `/clear`, gets
    /// its own `Follow`).
    followed: Option<String>,
    /// The step index of the first stdout `step_update` this process saw: the transcript's
    /// older steps (a resumed conversation's) never ask again.
    first_step: Option<i64>,
    /// The main transcript's `ask_question` calls waiting for their result, oldest first.
    asks: VecDeque<Ask>,
    /// Skipped asks read before the first step said where this run starts.
    held: Vec<Ask>,
    /// The question cards sent, so none shows twice.
    shown: HashSet<String>,
    /// A mode refusal was reported (it is said once).
    refused: bool,
}

/// The file a subagent's `log_uri` names, if it is a local `file://` one (percent-decoded).
pub fn followed_path(uri: &str) -> Option<PathBuf> {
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

/// A transcript's tool argument: agy writes each as JSON text (`"\"a.txt\""`); its value.
fn arg(v: &Value) -> Value {
    match v.as_str().map(serde_json::from_str::<Value>) {
        Some(Ok(decoded)) => decoded,
        _ => v.clone(),
    }
}

fn s(v: &Value) -> Option<String> {
    v.as_str().map(str::to_string)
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
fn command_output(output: &str) -> (String, Option<i32>) {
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
    fn step(&mut self, step: &Value) -> Vec<Event> {
        let done = step["state"] == "DONE";
        if let Some(c) = s(&step["conversation_id"]) {
            self.conversation = Some(c);
        }
        match step["step_type"].as_str() {
            Some("agent_response") => self.response(step, done),
            Some("subagent") => self.subagent(step, done),
            Some("tool") => self.tool(step, done),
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
            let error = s(&info["error"]).or_else(|| s(&step["error"]));
            let ok = error.is_none() && exit.is_none_or(|c| c == 0);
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
            // agy says no background shells (its `run_command` goes async on its own).
            Action::StopShell { .. } => Vec::new(),
            // Its images reach it as paths in `text` (`sends_images` is false).
            Action::Send { text, .. } => {
                vec![json!({"event": "user", "message": {"content": text}}).to_string()]
            }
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
                vec![json!({"event": "user", "message": {"content": content}}).to_string()]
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

#[cfg(test)]
#[path = "agy_tests.rs"]
mod tests;
