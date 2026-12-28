//! An SSH session's rules (M10b): the program it runs, what the end of that program does to it, the
//! line a held one shows, and how long the automatic tries wait. Must not: know the window it is
//! shown in, or start a session itself.

use std::path::Path;
use std::time::Duration;

use crate::login_env::login_env;
use crate::ssh_target::{self, Effective, SshTarget};
use crate::{ssh_control, ssh_hosts};

/// At most this long each for `ssh -G` and the shared-connection check before an SSH session
/// opens.
const SSH_CHECK: Duration = Duration::from_secs(2);

/// An SSH connection that was up this long (printing from the first output on) starts the
/// automatic reconnect waits over, and its drop is news again.
const RETRIES_FORGOTTEN: Duration = Duration::from_secs(60);

/// An SSH session whose ssh fails (non-zero) sooner than this after it opened is held, so the
/// error can be read (e.g. tmux missing on the host).
const EARLY_EXIT: Duration = Duration::from_secs(10);

/// Written into the screen (only) before the reconnect line, so it isn't drawn in the remote
/// program's state: plain colours, out of a full-screen program's alternate screen, and the
/// whole screen as the scroll region (the cursor saved around it, since setting the region
/// moves it home).
const SCREEN_RESET: &str = "\x1b[0m\x1b[?1049l\x1b7\x1b[r\x1b8";

/// What a session's program ending does to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExitAction {
    /// It is taken away, as always.
    Close,
    /// An SSH session whose connection failed, or that failed early: the pane stays for a
    /// reconnect.
    Hold(Held),
}

/// Why an SSH session's pane is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    /// ssh exited 255: the connection failed or dropped.
    Dropped,
    /// ssh ended with this code soon after it opened (the remote side's error).
    Ended(u32),
}

/// For an SSH session (`lasted`: since it opened): `Hold` when ssh exited 255 ("connection
/// failed"), or failed with another code within `EARLY_EXIT` (its error stays readable). A
/// logout, a failure after a session that ran a while, or an unknown code closes it as any
/// session.
pub fn on_exit(ssh: Option<&SshTarget>, code: Option<u32>, lasted: Duration) -> ExitAction {
    match code {
        _ if ssh.is_none() => ExitAction::Close,
        Some(255) => ExitAction::Hold(Held::Dropped),
        Some(code) if code != 0 && lasted < EARLY_EXIT => ExitAction::Hold(Held::Ended(code)),
        _ => ExitAction::Close,
    }
}

/// The wait before automatic reconnect `attempt` (0-based, tmux sessions): 3 s, doubling
/// each time, at most 60 s.
pub fn reconnect_delay(attempt: u32) -> Duration {
    Duration::from_secs((3u64 << attempt.min(5)).min(60))
}

/// The line a held SSH session shows, on a line of its own; `next`: the seconds until the
/// automatic reconnect (tmux). Control characters in `host` are left out (one that passed
/// `validate_host` has none), so it can't drive the screen.
pub fn disconnect_banner(host: &str, next: Option<u64>) -> String {
    let host: String = host.chars().filter(|c| !c.is_control()).collect();
    let line = match next {
        Some(secs) => format!("Disconnected from {host} — reconnecting in {secs}s, or press Enter"),
        None => format!("Disconnected from {host} — press Enter to reconnect"),
    };
    format!("\r\n{line}\r\n")
}

/// The line a held pane shows: the reconnect line for a drop (`next` as there), or for an early
/// failure `ssh ended (exit N) — press Enter to reconnect` (never an automatic try).
pub fn held_line(host: &str, held: Held, next: Option<u64>) -> String {
    match held {
        Held::Dropped => disconnect_banner(host, next),
        Held::Ended(code) => {
            format!("\r\nssh ended (exit {code}) \u{2014} press Enter to reconnect\r\n")
        }
    }
}

/// What a held pane shows: the screen reset (`SCREEN_RESET`), then the reconnect line.
pub fn held_screen(host: &str, held: Held, next: Option<u64>) -> String {
    format!("{SCREEN_RESET}{}", held_line(host, held, next))
}

/// Whether a connection was really up, from how long ago it first printed (`None`: never):
/// for `RETRIES_FORGOTTEN`. A try stuck connecting prints only ssh's error, as it gives up.
pub fn was_up(up_for: Option<Duration>) -> bool {
    up_for.is_some_and(|d| d >= RETRIES_FORGOTTEN)
}

/// Whether a connection's drop is news (the usual done notification, per the M4 rules): the
/// first of a run. A reconnect that drops again before it was up (`was_up`) is the same drop
/// going on.
pub fn drop_is_news(reconnected: bool, was_up: bool) -> bool {
    !reconnected || was_up
}

/// The target a session opens with. With tmux it has its own tmux session name: a new one for
/// a new session (`fresh`), else the one it has (a reconnect or restore comes back to it),
/// made if it has none. Without tmux, none.
pub fn session_target(target: SshTarget, fresh: bool) -> SshTarget {
    let tmux_name = match target.tmux_name {
        _ if !target.tmux => None,
        Some(name) if !fresh => Some(name),
        _ => Some(new_tmux_name(&target.host)),
    };
    SshTarget {
        tmux_name,
        ..target
    }
}

/// `<host>-<6 random hex digits>`: tmux-safe, and at most 32 characters (the host part is
/// cut), as the name after `fuxx-` must be.
fn new_tmux_name(host: &str) -> String {
    use std::hash::BuildHasher;
    // Keyed from the OS's randomness, and new keys for every `RandomState`.
    let random = std::collections::hash_map::RandomState::new()
        .hash_one((fuxx_base::clock::now(), std::process::id()));
    let host: String = ssh_target::tmux_session_name(host)
        .chars()
        .take(25)
        .collect();
    format!("{host}-{:06x}", random & 0xff_ffff)
}

/// `ssh_argv` with the session's own tmux name (the host for one without).
pub fn argv_for(target: &SshTarget, effective: &Effective, control: Option<&Path>) -> Vec<String> {
    let name = target.tmux_name.as_deref().unwrap_or(&target.host);
    ssh_target::ssh_argv(target, name, effective, control)
}

/// The argv an SSH session runs: connection reuse and keepalive only where the host's
/// `ssh -G` shows them unset, and the shared connection checked first when fuxx's own is
/// used. With `recent`, the host is recorded in that recent-hosts file. The login shell's
/// environment is read first, the first time (`login_env`), for the session to start from.
/// Blocks (ssh runs), so off the UI thread.
pub fn ssh_program(target: &SshTarget, recent: Option<&Path>) -> Vec<String> {
    login_env();
    // Without ssh's answer nothing is known to be unset: ssh runs as your config has it.
    let effective = ssh_hosts::resolve(&target.host, SSH_CHECK).unwrap_or(Effective {
        has_control_master: true,
        has_keepalive: true,
        ..Effective::default()
    });
    let control = if effective.has_control_master {
        None
    } else {
        ssh_control::control_dir()
    };
    if let Some(dir) = &control {
        ssh_control::ensure_healthy(&target.host, dir, SSH_CHECK);
    }
    if let Some(path) = recent {
        let now = fuxx_base::clock::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        if let Err(err) = ssh_hosts::record_recent(path, target, now) {
            eprintln!("[fuxx] ssh: could not save {}: {err}", path.display());
        }
    }
    argv_for(target, &effective, control.as_deref())
}

/// Why the background service didn't create an SSH session (e.g. a version-1 service, which
/// can't run a program directly), for the sidebar notice; `None` if it did or didn't answer.
pub fn ssh_refusal(
    answer: &Result<std::io::Result<u64>, futures::channel::oneshot::Canceled>,
) -> Option<String> {
    match answer {
        Ok(Err(err)) => Some(err.to_string()),
        _ => None,
    }
}

#[cfg(test)]
#[path = "ssh_session_tests.rs"]
mod tests;
