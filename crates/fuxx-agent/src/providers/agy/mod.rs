//! Antigravity's (`agy`) `--output-format stream-json` / `--input-format stream-json` wire format
//! (recorded fixtures: `fixtures/agy-*.jsonl`, agy 1.5.7) to fuxx events and back.

use super::*;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet, VecDeque};
use std::ffi::OsStr;
use std::path::Path;

use fuxx_calls::tools::{SERVER, Step, step};

mod activity;
mod shells;
mod steps;
mod translate;

use translate::AgyTranslator;
#[cfg(test)]
use translate::{command_output, followed_path};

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

/// The step a call of one of fuxx's own tools is: `agy acp` runs every tool server's tool as one of its own,
/// `MCP Tool ask_tab`, the server and the arguments inside its input (1.6.4).
pub(crate) fn own_step(title: &str, input: &dyn Fn() -> Value) -> Option<Step> {
    let tool = title.strip_prefix("MCP Tool ")?;
    let input = input();
    (input["ServerName"] == SERVER).then(|| step(tool, &input["Arguments"]))?
}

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
/// read your own: the scrubbed home stands in (`here_home`), and no folder of yours named by
/// `ANTIGRAVITY_GEMINI_DIR`.
fn here_gemini_dir() -> Option<PathBuf> {
    let env = (!SCRUBBED_HOME)
        .then(|| std::env::var_os("ANTIGRAVITY_GEMINI_DIR"))
        .flatten();
    gemini_dir(env.as_deref(), here_home().as_deref().map(Path::as_os_str))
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

#[cfg(test)]
mod tests;
