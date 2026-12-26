//! The three tools an agent tab gets, as its agent sees them, and the socket request each one is. Their words sit in
//! every agent tab's context on every turn, so they are kept short. Must not: talk to the socket (`tab_tools` does).

use fuxx_wire::scripting::Request;
use serde_json::{Value, json};

/// The tool server's name: its tools read `fuxx_tabs` to an agent, apart from a `fuxx mcp` you added yourself.
pub const SERVER: &str = "fuxx_tabs";
pub const NAMES: [&str; 3] = ["list_tabs", "ask_tab", "read_tab"];

pub const INSTRUCTIONS: &str = "Other agent tabs open in fuxx, beside this one. A user's `@tab:<name>` names one. \
Prefer read_tab when its chat already has what you need; it costs that tab nothing.";

/// The tools, as `tools/list` gives them.
pub fn list() -> Value {
    let tab = json!({ "type": "string", "description": "Its name from list_tabs." });
    json!([
        {
            "name": NAMES[0],
            "description": "List the other agent tabs open in fuxx: name, agent, status, folder, title.",
            "inputSchema": { "type": "object", "properties": {} },
            "annotations": { "readOnlyHint": true },
        },
        {
            "name": NAMES[1],
            "description": "Send a message to another agent tab and wait for its answer. Its agent knows its own chat, \
    not yours, and works under its own permissions. It may take minutes.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "tab": tab,
                    "message": { "type": "string", "description": "What to ask, with the context it needs." },
                },
                "required": ["tab", "message"],
            },
            "annotations": { "readOnlyHint": false },
        },
        {
            "name": NAMES[2],
            "description": "Read another agent tab's chat without asking its agent: the last 3 turns by default.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "tab": tab,
                    "turns": { "type": "integer", "minimum": 1, "description": "How many of its last turns." },
                    "all": { "type": "boolean", "description": "The whole chat." },
                },
                "required": ["tab"],
            },
            "annotations": { "readOnlyHint": true },
        },
    ])
}

/// What a step of each tool is called, in `NAMES`' order.
const STEPS: [&str; 3] = ["List tabs", "Ask tab", "Read tab"];

/// A call of one of the tools as a chat's row shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// "Ask tab".
    pub name: &'static str,
    /// The tab it names; empty when it names none, or its arguments aren't written yet.
    pub about: String,
}

impl Step {
    /// What the row says after its name: the tab, else the name again (a row never says it twice).
    pub fn line(&self) -> &str {
        match self.about.is_empty() {
            true => self.name,
            false => &self.about,
        }
    }

    /// The whole step in words: "Ask tab codex-1".
    pub fn words(&self) -> String {
        step_words(self.name, self.line())
    }
}

/// A step's words from its row's two parts.
pub fn step_words(name: &str, line: &str) -> String {
    match line == name {
        true => name.to_string(),
        false => format!("{name} {line}"),
    }
}

/// Whether a row called `name` is one of these steps.
pub fn is_step(name: &str) -> bool {
    STEPS.contains(&name)
}

/// The step a call of `tool` is; None for a tool that isn't one of these.
pub fn step(tool: &str, args: &Value) -> Option<Step> {
    let at = NAMES.iter().position(|n| *n == tool)?;
    let tab = args["tab"].as_str().unwrap_or("").trim();
    Some(Step {
        name: STEPS[at],
        about: tab.strip_prefix("@tab:").unwrap_or(tab).to_string(),
    })
}

/// The request tool `name` is, or what is wrong with its arguments.
pub fn request(name: &str, args: &Value) -> Result<Request, String> {
    let text = |key: &str| args[key].as_str().filter(|s| !s.trim().is_empty());
    let tab = || text("tab").ok_or_else(|| format!("{name} needs `tab`, a name from list_tabs"));
    let (method, params) = match name {
        "list_tabs" => ("tab.list", json!({})),
        "ask_tab" => {
            let tab = tab()?;
            let message = text("message").ok_or("ask_tab needs a `message`")?;
            ("tab.ask", json!({ "tab": tab, "message": message }))
        }
        "read_tab" => {
            let mut params = json!({ "tab": tab()? });
            if args["all"] == true {
                params["all"] = json!(true);
            } else if let Some(turns) = args.get("turns").filter(|t| !t.is_null()) {
                let turns = turns
                    .as_u64()
                    .filter(|n| (1..=u64::from(u32::MAX)).contains(n));
                params["turns"] = json!(turns.ok_or("`turns` must be a whole number from 1")?);
            }
            ("tab.read", params)
        }
        other => return Err(format!("unknown tool: {other}")),
    };
    Ok(Request {
        id: None,
        method: method.into(),
        params,
    })
}

/// fuxx's result for tool `name`, as text.
pub fn reply(name: &str, result: &Value) -> String {
    if name != NAMES[0] {
        return result["text"].as_str().unwrap_or_default().to_string();
    }
    let lines: Vec<String> = result["tabs"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|tab| {
            ["handle", "agent", "status", "folder", "title"]
                .iter()
                .filter_map(|key| tab[*key].as_str())
                .collect::<Vec<_>>()
                .join("  ")
        })
        .collect();
    if lines.is_empty() {
        "No other agent tab is open.".into()
    } else {
        lines.join("\n")
    }
}

#[cfg(test)]
#[path = "tools_tests.rs"]
mod tests;
