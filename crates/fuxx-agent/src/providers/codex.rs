//! Where Codex keeps a session (M11az, Codex 0.174.0): its rollout `sessions/YYYY/MM/DD/rollout-<time>-<id>.jsonl`
//! (or under `archived_sessions/`), shown for its size and last use; deleted by Codex's own `thread/delete`, which
//! also clears its database rows. Its ids are UUIDv7s: the day folder comes from the id, so no other day is read.

use super::{DeleteWay, SessionWays};
use fuxx_calls::tools::{SERVER, Step, step};
use serde_json::Value;
use std::path::{Path, PathBuf};

pub(crate) static SESSIONS: SessionWays = SessionWays {
    files: rollouts,
    delete: thread,
};

fn thread(_id: &str) -> DeleteWay {
    DeleteWay::CodexThread
}

const DAY_MS: u64 = 24 * 60 * 60 * 1000;

/// Session `id`'s rollout files under Codex's folder `home`: in its day's folder (and the days either side, for your
/// time zone) and in `archived_sessions/`.
fn rollouts(home: &Path, _project: &Path, id: &str) -> Vec<PathBuf> {
    if !super::uuid_shaped(id) {
        return Vec::new();
    }
    let mut dirs = vec![home.join("archived_sessions")];
    if let Some(day) = v7_day(id) {
        dirs.extend((day - 1..=day + 1).map(|d| {
            let (y, m, dd) = fuxx_base::dates::civil_date(d);
            home.join(format!("sessions/{y:04}/{m:02}/{dd:02}"))
        }));
    }
    let tail = format!("-{id}.jsonl");
    dirs.iter()
        .filter_map(|dir| std::fs::read_dir(dir).ok())
        .flat_map(|files| files.flatten().map(|f| f.path()))
        .filter(|path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            name.starts_with("rollout-") && name.ends_with(&tail)
        })
        .collect()
}

/// The day (from 1970-01-01, UTC) a UUIDv7 `id` began: its first 48 bits are Unix milliseconds.
fn v7_day(id: &str) -> Option<i64> {
    if id.as_bytes().get(14) != Some(&b'7') {
        return None;
    }
    let ms = u64::from_str_radix(&format!("{}{}", &id[..8], &id[9..13]), 16).ok()?;
    i64::try_from(ms / DAY_MS).ok()
}

/// The step a call of one of fuxx's own tools is: `fuxx_codex` titles it `fuxx_tabs ask_tab`.
pub(crate) fn own_step(title: &str, input: &dyn Fn() -> Value) -> Option<Step> {
    let tool = title.strip_prefix(SERVER)?.strip_prefix(' ')?;
    step(tool, &input())
}

/// The name of the helper `group` is (a process and all under it, their command lines), when it is nothing else: the
/// program Codex starts with its first command to run its code in, in a process group of its own (seen 2026-12-28).
pub(crate) fn own_helper(group: &[&str]) -> Option<&'static str> {
    let host = |line: &&str| {
        let program = line.split_whitespace().next().unwrap_or_default();
        program.rsplit('/').next() == Some("codex-code-mode-host")
    };
    (!group.is_empty() && group.iter().all(host)).then_some("Code runner")
}

#[cfg(test)]
#[path = "codex_tests.rs"]
mod tests;
