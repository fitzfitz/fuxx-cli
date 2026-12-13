//! M10b: the `ssh` command line for an SSH workspace. Pure: no process, no filesystem.
//!
//! The host always travels as one argv element after `--`, never through a shell. Connection
//! reuse and keepalive are added only when the user's own ssh config leaves them unset, judged
//! from the output of `ssh -G HOST` (parsed by `parse_effective`).

use std::path::Path;

use serde::{Deserialize, Serialize};

/// Where a session connects: a host as ssh understands it (`user@host`, or an alias from
/// `~/.ssh/config`), and whether the remote side runs inside tmux.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SshTarget {
    pub host: String,
    #[serde(default)]
    pub tmux: bool,
    /// The session's own tmux session name (after `fuxx-`), made once when it opens, so each
    /// pane has its own and a reconnect or restore comes back to it. Never kept for recent
    /// hosts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tmux_name: Option<String>,
}

/// Trim `host` and refuse anything ssh could read as an option or that has no business in a
/// host: empty, a leading `-`, whitespace or control characters inside. Shell characters are
/// fine, since no shell ever sees the host.
pub fn validate_host(host: &str) -> Result<String, String> {
    let host = host.trim();
    if host.is_empty() {
        return Err("the host is empty".to_string());
    }
    if host.starts_with('-') {
        return Err("a host cannot start with '-'".to_string());
    }
    if host.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("a host cannot contain spaces or control characters".to_string());
    }
    Ok(host.to_string())
}

/// The few settings from `ssh -G` that decide what we add to the command line.
#[derive(Default, Clone, Debug, PartialEq)]
pub struct Effective {
    pub user: Option<String>,
    pub hostname: Option<String>,
    /// The user's config already turns on connection sharing.
    pub has_control_master: bool,
    /// The user's config already sets a keepalive interval.
    pub has_keepalive: bool,
}

/// Read `ssh -G` output: lowercase `key value` lines. A missing key counts as unset.
pub fn parse_effective(ssh_g_output: &str) -> Effective {
    let mut e = Effective::default();
    for line in ssh_g_output.lines() {
        let Some((key, value)) = line.trim().split_once(char::is_whitespace) else {
            continue;
        };
        let value = value.trim();
        match key {
            "user" => e.user = Some(value.to_string()),
            "hostname" => e.hostname = Some(value.to_string()),
            "controlmaster" => e.has_control_master = !matches!(value, "false" | "no"),
            "serveraliveinterval" => e.has_keepalive = value != "0",
            _ => {}
        }
    }
    e
}

/// Hosts that are git remotes, not machines to open a terminal on. They stay out of the picker.
pub fn is_git_host(e: &Effective) -> bool {
    const GIT_HOSTNAMES: [&str; 5] = [
        "github.com",
        "gitlab.com",
        "bitbucket.org",
        "ssh.dev.azure.com",
        "vs-ssh.visualstudio.com",
    ];
    e.user.as_deref() == Some("git")
        || e.hostname
            .as_deref()
            .is_some_and(|h| GIT_HOSTNAMES.iter().any(|g| g.eq_ignore_ascii_case(h)))
}

/// A tmux-safe session name: only `[A-Za-z0-9_-]`, at most 32 characters, `session` if empty.
pub fn tmux_session_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .take(32)
        .collect();
    if cleaned.is_empty() {
        "session".to_string()
    } else {
        cleaned
    }
}

/// The full argv to run as the pane's program. Connection sharing needs a `control_dir` and a
/// config that doesn't already share; keepalive needs a config without an interval.
pub fn ssh_argv(
    t: &SshTarget,
    name: &str,
    e: &Effective,
    control_dir: Option<&Path>,
) -> Vec<String> {
    let mut argv = vec!["ssh".to_string(), "-t".to_string()];
    let mut option = |text: String| {
        argv.push("-o".to_string());
        argv.push(text);
    };
    if let Some(dir) = control_dir.filter(|_| !e.has_control_master) {
        option("ControlMaster=auto".to_string());
        option(format!("ControlPath={}/%C", dir.display()));
        option("ControlPersist=10m".to_string());
    }
    if !e.has_keepalive {
        option("ServerAliveInterval=20".to_string());
        option("ServerAliveCountMax=2".to_string());
    }
    argv.push("--".to_string());
    argv.push(t.host.clone());
    if t.tmux {
        argv.extend(
            ["tmux", "new", "-A", "-s"]
                .map(String::from)
                .into_iter()
                .chain([format!("fuxx-{}", tmux_session_name(name))]),
        );
    }
    argv
}

#[cfg(test)]
#[path = "ssh_target_tests.rs"]
mod tests;
