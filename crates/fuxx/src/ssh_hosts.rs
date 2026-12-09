//! M10b: the hosts the SSH picker offers: `Host` names from `~/.ssh/config` (following
//! `Include`), the recently used hosts, and `ssh -G` to see what a host really resolves to.

use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::ssh_target::{Effective, SshTarget};

/// `Include` files followed at most this many levels deep (the config itself is level 0).
const MAX_INCLUDE_DEPTH: usize = 8;

/// Recently used hosts kept.
const MAX_RECENT: usize = 10;

/// `Host` names from `config`, in file order, following `Include` (relative paths are under
/// `home/.ssh`, `~` is `home`, `*` globs the file name). Wildcard and negated names are skipped,
/// as is a trailing `# comment`, and duplicates dropped. A missing or unreadable file contributes nothing.
pub fn config_hosts(config: &Path, home: &Path) -> Vec<String> {
    let mut hosts = Vec::new();
    let mut stack = Vec::new();
    collect_hosts(config, home, 0, &mut stack, &mut hosts);
    hosts
}

fn collect_hosts(
    file: &Path,
    home: &Path,
    depth: usize,
    stack: &mut Vec<PathBuf>,
    hosts: &mut Vec<String>,
) {
    // Compare real paths, so a file reached through two spellings still counts as a cycle.
    let real = std::fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf());
    if stack.contains(&real) {
        return;
    }
    let Ok(text) = std::fs::read_to_string(file) else {
        return;
    };
    stack.push(real);
    for line in text.lines() {
        let line = line.trim();
        let Some((keyword, rest)) = line.split_once(|c: char| c.is_whitespace() || c == '=') else {
            continue;
        };
        let rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '=');
        match keyword.to_ascii_lowercase().as_str() {
            "host" => {
                // A word starting with `#` starts a trailing comment, as ssh reads it.
                for name in rest.split_whitespace().take_while(|w| !w.starts_with('#')) {
                    let name = name.trim_matches('"');
                    let skip =
                        name.is_empty() || name.starts_with('!') || name.contains(['*', '?']);
                    if !skip && !hosts.iter().any(|h| h == name) {
                        hosts.push(name.to_string());
                    }
                }
            }
            "include" if depth < MAX_INCLUDE_DEPTH => {
                for pattern in rest.split_whitespace() {
                    for path in include_paths(pattern.trim_matches('"'), home) {
                        collect_hosts(&path, home, depth + 1, stack, hosts);
                    }
                }
            }
            _ => {}
        }
    }
    stack.pop();
}

/// The files an `Include` pattern names: `~` is `home`, a relative path is under `home/.ssh`,
/// and `*` in the file name matches any run of characters (sorted, like ssh's glob).
fn include_paths(pattern: &str, home: &Path) -> Vec<PathBuf> {
    let full = if let Some(rest) = pattern.strip_prefix("~/") {
        home.join(rest)
    } else if Path::new(pattern).is_absolute() {
        PathBuf::from(pattern)
    } else {
        home.join(".ssh").join(pattern)
    };
    let Some(name) = full.file_name().map(|n| n.to_string_lossy().into_owned()) else {
        return Vec::new();
    };
    if !name.contains('*') {
        return vec![full];
    }
    let dir = full.parent().unwrap_or(Path::new("."));
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|e| glob_matches(&name, &e.file_name().to_string_lossy()))
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();
    found.sort();
    found
}

/// `*` matches any run of characters (including none); everything else matches itself.
fn glob_matches(pattern: &str, text: &str) -> bool {
    match pattern.split_once('*') {
        None => pattern == text,
        Some((head, tail)) => {
            let Some(rest) = text.strip_prefix(head) else {
                return false;
            };
            (0..=rest.len())
                .filter(|&i| rest.is_char_boundary(i))
                .any(|i| glob_matches(tail, &rest[i..]))
        }
    }
}

/// A host the user connected to, and when (seconds since the epoch).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Recent {
    pub target: SshTarget,
    pub used_at: u64,
}

/// The recent-hosts file (next to the sessions file).
pub fn recent_path(home: &Path) -> PathBuf {
    home.join("Library/Application Support/fuxx/ssh-recent.json")
}

/// The recent hosts, newest first. A missing or broken file reads as empty.
pub fn load_recent(path: &Path) -> Vec<Recent> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Put `target` first, replacing any earlier entry for the same host, keep the newest ten,
/// and write the file. A session's own tmux name isn't kept: it belongs to that session.
pub fn record_recent(path: &Path, target: &SshTarget, now: u64) -> io::Result<()> {
    let target = &SshTarget {
        tmux_name: None,
        ..target.clone()
    };
    let mut list = load_recent(path);
    list.retain(|r| r.target.host != target.host);
    list.insert(
        0,
        Recent {
            target: target.clone(),
            used_at: now,
        },
    );
    list.truncate(MAX_RECENT);
    let text = serde_json::to_string_pretty(&list).map_err(io::Error::other)?;
    fuxx_base::config::write_atomic(path, &(text + "\n"))
}

/// What the picker lists: recent hosts first, then the config hosts not already shown and not
/// git remotes. A host whose `ssh -G` failed (`None`) is still shown.
pub fn picker_rows(recent: &[Recent], config: &[(String, Option<Effective>)]) -> Vec<SshTarget> {
    let mut rows: Vec<SshTarget> = recent.iter().map(|r| r.target.clone()).collect();
    for (host, effective) in config {
        let hidden = effective
            .as_ref()
            .is_some_and(crate::ssh_target::is_git_host);
        if !hidden && !rows.iter().any(|t| &t.host == host) {
            rows.push(SshTarget {
                host: host.clone(),
                tmux: false,
                tmux_name: None,
            });
        }
    }
    rows
}

/// `resolve_with` using the `ssh` on the PATH.
pub fn resolve(host: &str, timeout: Duration) -> Option<Effective> {
    resolve_with(OsStr::new("ssh"), host, timeout)
}

/// Run `program -G -- host` and parse what it prints. `None` if it can't start, exits
/// non-zero, or is still running after `timeout` (it is killed then).
pub fn resolve_with(program: &OsStr, host: &str, timeout: Duration) -> Option<Effective> {
    let mut command = std::process::Command::new(program);
    command.args(["-G", "--", host]);
    let (status, text) = run_capped(&mut command, timeout)?;
    status
        .success()
        .then(|| crate::ssh_target::parse_effective(&text))
}

/// Run `command` with no stdin and its stderr dropped, and collect its stdout. `None` if it
/// can't start or is still running after `timeout` (it is killed and reaped then).
pub(crate) fn run_capped(
    command: &mut std::process::Command,
    timeout: Duration,
) -> Option<(std::process::ExitStatus, String)> {
    use std::io::Read;
    use std::process::Stdio;

    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = spawn_retrying(command)?;
    let mut stdout = child.stdout.take()?;
    // Read on a thread so a full pipe can't stall the child while we watch the clock.
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stdout.read_to_string(&mut text);
        let _ = tx.send(text);
    });
    let start = std::time::Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if start.elapsed() < timeout => {
                std::thread::sleep(Duration::from_millis(10));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };
    let text = rx.recv_timeout(Duration::from_secs(1)).ok()?;
    Some((status, text))
}

/// `command.spawn()`, tried again a few times on ETXTBSY ("text file busy"): a program file
/// still open for writing somewhere (e.g. just written by a thread that forked meanwhile) can't
/// be run for a moment.
fn spawn_retrying(command: &mut std::process::Command) -> Option<std::process::Child> {
    const ETXTBSY: i32 = 26;
    for _ in 0..5 {
        match command.spawn() {
            Err(err) if err.raw_os_error() == Some(ETXTBSY) => {
                std::thread::sleep(Duration::from_millis(20));
            }
            spawned => return spawned.ok(),
        }
    }
    command.spawn().ok()
}

#[cfg(test)]
#[path = "ssh_hosts_tests.rs"]
mod tests;
