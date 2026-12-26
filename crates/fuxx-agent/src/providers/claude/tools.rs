//! What Claude's tool calls say: their one-line summaries, details, files written and texts, its
//! subagents' labels, the questions it asks and the answers given, todos and permission suggestions.

use super::*;
use fuxx_calls::tools::{SERVER, Step, step};

/// Claude's own subagent types: a description names one of these better than its type does.
pub(super) const BUILT_IN_AGENTS: [&str; 3] = ["general-purpose", "Explore", "Plan"];

/// A subagent's label: its custom type, else what it was asked to do.
pub(super) fn lane_label(kind: &str, description: &str) -> String {
    if kind.is_empty() || BUILT_IN_AGENTS.contains(&kind) {
        description.to_string()
    } else {
        kind.to_string()
    }
}

/// A past Agent call (a resumed conversation's) as a lane, by the live rule.
pub(super) fn past_lane(id: &str, input: &Value) -> Event {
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
pub(super) enum Asked {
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

pub(super) fn s(v: &Value) -> Option<String> {
    v.as_str().map(str::to_string)
}

/// The step a call of one of fuxx's own tools is: `mcp__fuxx_tabs__ask_tab` from Claude Code itself,
/// `fuxx_tabs: ask_tab` as `claude-agent-acp` titles it.
pub(crate) fn own_step(title: &str, input: &dyn Fn() -> Value) -> Option<Step> {
    let tool = match title.strip_prefix("mcp__") {
        Some(rest) => rest.strip_prefix(SERVER)?.strip_prefix("__")?,
        None => title.strip_prefix(SERVER)?.strip_prefix(": ")?,
    };
    step(tool, &input())
}

/// A tool as a row or a card names it.
pub(super) fn tool_name(name: &str, input: &Value) -> String {
    own_step(name, &|| input.clone()).map_or_else(|| name.to_string(), |s| s.name.to_string())
}

/// A tool call's one-line target: the file name, else the command's first line, else the
/// pattern, else the tool's name.
pub(super) fn tool_summary(name: &str, input: &Value) -> String {
    if let Some(step) = own_step(name, &|| input.clone()) {
        return step.line().to_string();
    }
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
pub(super) fn diff_body(old: &str, new: &str) -> String {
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

pub(super) fn tool_detail(name: &str, input: &Value) -> Option<ToolDetail> {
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
pub(super) fn tool_writes(name: &str, input: &Value) -> Vec<String> {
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
pub(super) fn tool_texts(name: &str, input: &Value) -> Vec<EditText> {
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
pub(super) const ASK_TOOL: &str = "AskUserQuestion";
/// Main's tool for messaging a subagent (resuming a finished one).
pub(super) const SEND_TOOL: &str = "SendMessage";
/// What a skipped question tells Claude.
pub(super) const SKIPPED: &str = "The user skipped these questions.";

/// AskUserQuestion's `questions`, when fuxx can read them: each with its words and options,
/// each option with a label. A missing header, description, preview or `multiSelect` is fine
/// (no recording yet: the shape is the binary's). None: shown as the generic card instead.
pub(super) fn questions_of(input: &Value) -> Option<Vec<Question>> {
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
pub(super) fn listed_label(label: &str) -> String {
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
pub(super) fn past_answers(questions: &[Question], text: &str, record: &Value) -> Vec<QAnswer> {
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
pub(super) fn answers_in_text<'q>(
    questions: &'q [Question],
    text: &str,
) -> HashMap<&'q str, String> {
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
pub(super) fn answer_of(q: &Question, said: &str) -> QAnswer {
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
pub(super) fn answered_input(mut input: Value, answers: &[QAnswer]) -> Value {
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

pub(super) fn todos(input: &Value) -> Vec<TodoItem> {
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
pub(super) fn result_text(content: &Value) -> String {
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
pub(super) const PLAN_TOOL: &str = "ExitPlanMode";

/// `~/x` with your home folder for `~` (Claude names plan files so; `here_home`).
pub(super) fn expand_home(path: &str) -> std::path::PathBuf {
    match (path.strip_prefix("~/"), here_home()) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => std::path::PathBuf::from(path),
    }
}

/// The "always" button's whole label for a permission suggestion: Write and Edit offer a mode
/// for the whole session (Ruling 10), Bash a rule for that command.
pub(super) fn describe_suggestion(sug: &Value) -> String {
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
