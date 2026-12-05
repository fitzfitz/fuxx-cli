//! opencode's usage (the compaction chore, 2026-12-05): it has no limits of its own (it runs on the provider you
//! pick), so View Usage shows what `opencode stats --days 7` prints — the last 7 days' cost, tokens and sessions.
//! Owns: the probe and the reader of its boxed table (recorded: `fixtures/opencode-stats.txt`).

use super::{Probe, UsageGroup, UsageLimit};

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
