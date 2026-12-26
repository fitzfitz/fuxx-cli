//! opencode's usage (the compaction chore, 2026-12-05): it has no limits of its own (it runs on the provider you
//! pick), so View Usage shows what `opencode stats --days 7` prints — the last 7 days' cost, tokens and sessions.
//! Owns: the probe and the reader of its boxed table (recorded: `fixtures/opencode-stats.txt`); and how a session goes
//! (M11az): its sessions live in its database, so only `opencode session delete <id>` removes one (1.19.6).

use super::{DeleteWay, ModelChoice, Probe, SessionWays, UsageGroup, UsageLimit};
use crate::model_news::ModelKey;
use fuxx_calls::tools::{SERVER, Step, step};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// No files of its own to show or remove: all in `opencode.db`.
pub(crate) static SESSIONS: SessionWays = SessionWays {
    files: no_files,
    delete: own_delete,
};

fn no_files(_home: &Path, _project: &Path, _id: &str) -> Vec<PathBuf> {
    Vec::new()
}

/// `opencode session delete <id>`, for an id of its own shape (`ses_` and letters and digits) only.
fn own_delete(id: &str) -> DeleteWay {
    let own = id
        .strip_prefix("ses_")
        .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric()));
    if !own {
        return DeleteWay::None;
    }
    DeleteWay::Run(
        ["opencode", "session", "delete", id]
            .map(String::from)
            .to_vec(),
    )
}

/// Its ids say who serves a model (`anthropic/…`): logging in to a service lists all of its models at once.
pub(crate) fn model_key(model: &ModelChoice) -> Option<ModelKey> {
    Some(ModelKey {
        key: model.id.clone(),
        service: model.id.split_once('/').map(|(s, _)| s.to_string()),
    })
}

/// `opencode stats --days 7`: a short process outside any conversation.
pub fn usage_probe() -> Probe {
    Probe {
        argv: ["opencode", "stats", "--days", "7"]
            .map(String::from)
            .to_vec(),
        stdin: Vec::new(),
        until: None,
        env: Vec::new(),
    }
}

/// The value of row `label` of the table (`│Total Cost        $0.00 │`).
fn row<'a>(output: &'a str, label: &str) -> Option<&'a str> {
    output.lines().find_map(|line| {
        let inner = line
            .trim()
            .strip_prefix('\u{2502}')?
            .strip_suffix('\u{2502}')?;
        let value = inner.strip_prefix(label)?;
        // The label is the whole name (`Input`, not `Input Tokens`): spaces, then the value.
        value
            .starts_with("  ")
            .then(|| value.trim())
            .filter(|v| !v.is_empty())
    })
}

/// The last 7 days as one group: cost, tokens in and out, sessions — each only when read; nothing read is an error.
pub fn read_usage(output: &str) -> Result<Vec<UsageGroup>, String> {
    let mut limits = Vec::new();
    if let Some(cost) = row(output, "Total Cost") {
        limits.push(UsageLimit::Text(format!("Cost: {cost}")));
    }
    if let (Some(input), Some(out)) = (row(output, "Input"), row(output, "Output")) {
        limits.push(UsageLimit::Text(format!(
            "Tokens: {input} in \u{b7} {out} out"
        )));
    }
    if let Some(sessions) = row(output, "Sessions") {
        limits.push(UsageLimit::Text(format!("Sessions: {sessions}")));
    }
    if limits.is_empty() {
        return Err("Couldn't read opencode's stats".into());
    }
    Ok(vec![UsageGroup {
        name: "Last 7 days".into(),
        about: None,
        limits,
    }])
}

#[cfg(test)]
mod tests;

/// The step a call of one of fuxx's own tools is: opencode titles it `fuxx_tabs_ask_tab` (1.19.6).
pub(crate) fn own_step(title: &str, input: &dyn Fn() -> Value) -> Option<Step> {
    let tool = title.strip_prefix(SERVER)?.strip_prefix('_')?;
    step(tool, &input())
}
