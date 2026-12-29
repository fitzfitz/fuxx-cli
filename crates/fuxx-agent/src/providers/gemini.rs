//! Where Gemini CLI keeps a session (M11az, Gemini 0.72.0): `tmp/<project>/chats/session-<time>-<id first 8>.jsonl`,
//! whose first line holds the full id (`{"sessionId":…}`), with `chats/<id>/` and `tool-outputs/session-<id>/` beside.
//! Deleted by its files. Only an id's shape is joined into a path; the chat files are only read, never written.

use super::{DeleteWay, SessionWays};
use fuxx_calls::tools::{SERVER, Step, step};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};

pub(crate) static SESSIONS: SessionWays = SessionWays {
    files: chat_files,
    delete: by_files,
};

fn by_files(_id: &str) -> DeleteWay {
    DeleteWay::Files
}

/// Session `id`'s files under Gemini's folder `home`, in whichever project folder holds them.
fn chat_files(home: &Path, _project: &Path, id: &str) -> Vec<PathBuf> {
    if !super::uuid_shaped(id) {
        return Vec::new();
    }
    let tail = format!("-{}.jsonl", &id[..8]);
    let Ok(projects) = std::fs::read_dir(home.join("tmp")) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for project in projects.flatten() {
        let dir = project.path();
        let chats = dir.join("chats");
        if let Ok(files) = std::fs::read_dir(&chats) {
            out.extend(files.flatten().map(|f| f.path()).filter(|path| {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                name.starts_with("session-") && name.ends_with(&tail) && holds(path, id)
            }));
        }
        let beside = [
            chats.join(id),
            dir.join("tool-outputs").join(format!("session-{id}")),
        ];
        out.extend(
            beside
                .into_iter()
                .filter(|p| std::fs::symlink_metadata(p).is_ok()),
        );
    }
    out
}

/// Whether chat file `path`'s first line names session `id` (read at most 64 KB).
fn holds(path: &Path, id: &str) -> bool {
    let Ok(file) = std::fs::File::open(path) else {
        return false;
    };
    let mut first = String::new();
    if BufReader::new(file.take(64 * 1024))
        .read_line(&mut first)
        .is_err()
    {
        return false;
    }
    serde_json::from_str::<serde_json::Value>(&first)
        .is_ok_and(|head| head["sessionId"].as_str() == Some(id))
}

/// The step a call of one of fuxx's own tools is. Gemini sends no input, only a title (its 0.72 source):
/// `ask_tab(tab: codex-1, message: hi)`, or `list_tabs (fuxx_tabs MCP Server)` with no arguments. The first doesn't
/// say whose tool it is: one of the same name on a server of yours reads as fuxx's.
pub(crate) fn own_step(title: &str, _input: &dyn Fn() -> Value) -> Option<Step> {
    let (tool, args) = title.split_once('(')?;
    let own = args.strip_suffix(')')?;
    if tool.ends_with(' ') && own.strip_suffix(" MCP Server") != Some(SERVER) {
        return None;
    }
    let tool = tool.trim_end();
    if !fuxx_calls::tools::NAMES.contains(&tool) {
        return step(tool, &arguments(own));
    }
    // `tab` is a handle (no comma in it); a message before it may hold anything.
    let tab = own
        .strip_prefix("tab: ")
        .or_else(|| own.rsplit_once(", tab: ").map(|(_, rest)| rest))
        .map(|rest| rest.split_once(", ").map_or(rest, |(tab, _)| tab));
    step(tool, &json!({ "tab": tab }))
}

/// A title's `act: click, why: sign in, again` as arguments: a part that names none goes on with the one before it.
fn arguments(title: &str) -> Value {
    let mut args: Vec<(&str, String)> = Vec::new();
    for part in title.split(", ") {
        let named = part.split_once(": ").filter(|(name, _)| {
            !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c == '_')
        });
        match (named, args.last_mut()) {
            (Some((name, value)), _) => args.push((name, value.to_string())),
            (None, Some((_, before))) => *before = format!("{before}, {part}"),
            (None, None) => {}
        }
    }
    let value = |v: String| v.parse::<u64>().map_or_else(|_| json!(v), |n| json!(n));
    (args.into_iter())
        .map(|(name, v)| (name.to_string(), value(v)))
        .collect::<serde_json::Map<_, _>>()
        .into()
}
