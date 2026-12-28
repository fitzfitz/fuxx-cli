//! What Claude's messages about its background commands say (M11bl, out of `shells`): which task is a command's, the
//! output file a result names, how an end reads. Must not: keep state (`shells` does).

use serde_json::Value;
use std::path::PathBuf;

use crate::providers::ShellEnd;

/// The words before the output file in a background Bash's tool_result (Claude Code 2.1.331:
/// "Command running in background with ID: b1. Output is being written to: <path>. You will be
/// notified when it completes. …").
const OUTPUT_SAYS: &str = "Output is being written to: ";

/// Whether task `v` (a start, or an entry of the list) is a command's, and one to show.
pub(super) fn is_command(v: &Value) -> bool {
    v["task_type"] == "local_bash" && v["ambient"] != true
}

/// The output file a background Bash's result names.
pub(super) fn output_named(text: &str) -> Option<PathBuf> {
    let rest = &text[text.find(OUTPUT_SAYS)? + OUTPUT_SAYS.len()..];
    let end = rest
        .find(".output")
        .map(|i| i + ".output".len())
        .or_else(|| rest.find(". "))
        .unwrap_or(rest.len());
    let path = rest[..end].trim();
    (!path.is_empty()).then(|| PathBuf::from(path))
}

/// How a notification says it ended: `completed` with a non-zero exit in its summary
/// ("… completed (exit code 1)") failed.
pub(super) fn end_of(v: &Value) -> ShellEnd {
    match v["status"].as_str() {
        Some("failed") => ShellEnd::Failed,
        Some("killed") | Some("stopped") => ShellEnd::Stopped,
        _ => match exit_code(v["summary"].as_str().unwrap_or_default()) {
            Some(code) if code != 0 => ShellEnd::Failed,
            _ => ShellEnd::Done,
        },
    }
}

fn exit_code(summary: &str) -> Option<i64> {
    let rest = &summary[summary.rfind("(exit code ")? + "(exit code ".len()..];
    rest[..rest.find(')')?].trim().parse().ok()
}
